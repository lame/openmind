//! Gift cards: making one when it is paid, showing its code, and turning it into credit.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::gift_cards::{
    GetGiftCardCode, GiftCardCode, GiftCardInfo, GiftCardUsed, UseGiftCard, UseGiftCardForClient,
};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sign_in::Token;
use openmind_core::access::{Need, Scope};
use openmind_core::books::{RefundParts, SoldAs, SourceKind, breakage, gift_card_used};
use openmind_core::business::Business;
use openmind_core::credit::CreditReason;
use openmind_core::gift_card::{GiftCardState, GiftCode, code_from_elsewhere, state_on};
use openmind_core::id::{Id, OrderLine, Person, Studio};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::money::Cents;
use openmind_core::product::ProductTerms;
use openmind_core::secret::Secret;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::credit::CreditMoveRow;
use openmind_ports::repos::gift_cards::GiftCardRow;
use openmind_ports::repos::orders::{OrderLineRow, OrderRow, SoldLine, SoldThrough};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::books::{Happened, keeper, sums, write};
use crate::credit;
use crate::run::require;
use crate::sales::shelf::is_here;
use crate::sales::{seller, sells_at, source, till_of};

/// For each merchant in one run of the job.
const ENDED_AT_ONCE: u32 = 200;

/// Makes the card of a line that is paid.
pub fn make(
    line: &OrderLineRow,
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Some(ProductTerms::GiftCard(terms)) = repos.products().terms(&line.product)? else {
        return Err(DbFault::Corrupt { column: "kind" }.into());
    };
    let (merchant, _) = seller(&order.merchant, repos)?;
    let id = ask.new_id()?;
    let code = GiftCode::new(ask.random());
    let root = &ask.secrets.root;
    let sealed = root.seal(Purpose::GiftCard, id.as_str(), code.secret(), ask.random());
    let row = GiftCardRow {
        id,
        merchant: order.merchant.clone(),
        line: Some(line.id.clone()),
        code_hash: root.mark_text(Purpose::GiftCode, code.secret().reveal()),
        code_sealed: sealed.map_err(|_| DbFault::TooLarge)?,
        amount: line.total,
        last_day: terms.lasts.last_day(merchant.zone.day(ask.now)),
        state: GiftCardState::Active,
    };
    Ok(repos.gift_cards().add(&row, ask.now)?)
}

/// One whose money a bank took back, or that was paid back at Stripe, is worth nothing for as long as
/// that lasts.
fn state_in(card: &GiftCardRow, today: Date, repos: &dyn Repos) -> Result<GiftCardState, Stop> {
    let state = state_on(card.state, card.last_day, today);
    if state == GiftCardState::Active && repos.gift_cards().is_stopped(&card.id)? {
        return Ok(GiftCardState::Void);
    }
    Ok(state)
}

/// How a card stands now, by the clock of its merchant.
fn state_now(card: &GiftCardRow, repos: &dyn Repos, now: Timestamp) -> Result<GiftCardState, Stop> {
    let (merchant, _) = seller(&card.merchant, repos)?;
    state_in(card, merchant.zone.day(now), repos)
}

pub fn info(
    line: &Id<OrderLine>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<GiftCardInfo>, Stop> {
    let Some(card) = repos.gift_cards().of_line(line)? else {
        return Ok(None);
    };
    let state = state_now(&card, repos, now)?;
    Ok(Some(GiftCardInfo {
        // One that was paid back is void by itself.
        stopped: state == GiftCardState::Void && card.state == GiftCardState::Active,
        state,
        gift_card_id: card.id,
        last_day: card.last_day,
    }))
}

/// Pays a card back, which ends it. One that somebody turned into credit cannot be, and half a card
/// is none: so all that one payment can give back goes at once. What another payment paid follows.
pub fn take_back(
    line: &SoldLine,
    amount: Cents,
    of_payment: Cents,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<RefundParts, Stop> {
    let card = repos.gift_cards().of_line(&line.line.id)?;
    let card = card.ok_or(ProblemCode::NotFound)?;
    let state = state_now(&card, repos, ask.now)?;
    if !matches!(state, GiftCardState::Active | GiftCardState::Void) {
        return Err(ProblemCode::GiftCardOver.into());
    }
    let left = card.amount.minus(line.refunded);
    let whole = left.map_err(|_| DbFault::TooLarge)?.min(of_payment);
    if amount <= Cents::ZERO || amount != whole {
        return Err(Refusal::wrong("amount").into());
    }
    let void = GiftCardState::Void;
    repos
        .gift_cards()
        .set_state(&card.id, void, None, ask.now)?;
    Ok(RefundParts {
        sold: SoldAs::GiftCard,
        tax: Cents::ZERO,
        unearned: amount,
        earned: Cents::ZERO,
    })
}

/// The money of a refund did not arrive. If none of it is back, the card is good again.
pub fn is_good_again(line: &SoldLine, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let card = repos.gift_cards().of_line(&line.line.id)?;
    let is_void = |card: &GiftCardRow| card.state == GiftCardState::Void;
    let Some(card) = card
        .filter(is_void)
        .filter(|_| line.refunded == Cents::ZERO)
    else {
        return Ok(());
    };
    let active = GiftCardState::Active;
    repos
        .gift_cards()
        .set_state(&card.id, active, None, ask.now)
}

/// Ends the cards that nobody used in time, by the clock of each merchant. What was paid for them is
/// income. Says whether there may be more.
pub fn end_old(repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let mut is_more = false;
    for merchant in repos.books().merchants()? {
        if merchant.lines.follows(Business::Classes) {
            continue;
        }
        let today = merchant.zone.day(ask.now);
        let cards = repos
            .gift_cards()
            .over(&merchant.id, today, ENDED_AT_ONCE)?;
        for card in &cards {
            end(card, repos, ask)?;
        }
        is_more |= u32::try_from(cards.len()).is_ok_and(|ended| ended >= ENDED_AT_ONCE);
    }
    Ok(is_more)
}

fn end(card: &GiftCardRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let expired = GiftCardState::Expired;
    repos
        .gift_cards()
        .set_state(&card.id, expired, None, ask.now)?;
    let Some(books) = keeper(repos, &card.merchant)? else {
        return Ok(());
    };
    let what = Happened {
        merchant: &books,
        studio: None,
        at: ask.now,
        source: source(SourceKind::GiftCard, card.id.as_str()),
    };
    write(
        repos,
        ask,
        &what,
        sums(breakage(SoldAs::GiftCard, card.amount))?,
    )
}

/// The card with this code. At the desk of a studio also one that its old system sold.
fn typed_card(
    typed: &Token,
    studio: Option<&Id<Studio>>,
    repos: &dyn Repos,
    root: &RootKey,
) -> Result<Option<GiftCardRow>, Stop> {
    let typed = typed.0.reveal();
    if let Ok(code) = typed.parse::<GiftCode>() {
        let hash = root.mark_text(Purpose::GiftCode, code.secret().reveal());
        if let Some(card) = repos.gift_cards().by_code(&hash)? {
            return Ok(Some(card));
        }
    }
    let Some(studio) = studio else {
        return Ok(None);
    };
    let Some(rules) = repos.places().rules(studio)? else {
        return Ok(None);
    };
    let merchant = rules.merchant;
    let code = code_from_elsewhere(&merchant, typed);
    let hash = root.mark_text(Purpose::GiftCode, code.reveal());
    Ok(repos.gift_cards().by_code(&hash)?)
}

/// Only at the merchant of this studio, if one is given: another one owes nothing for the card.
fn turn_into_credit(
    typed: &Token,
    person: &Id<Person>,
    studio: Option<&Id<Studio>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<GiftCardUsed, Stop> {
    let unknown = || Stop::from(ProblemCode::UnknownGiftCard);
    let card = typed_card(typed, studio, repos, &ask.secrets.root)?.ok_or_else(unknown)?;
    let mut merchants = repos.books().merchants()?.into_iter();
    let merchant = merchants.find(|one| one.id == card.merchant);
    let merchant = merchant.ok_or_else(unknown)?;
    let books = merchant.keeps_books(Some(Business::Classes));
    let books = books.ok_or(ProblemCode::NotLive)?;
    if let Some(studio) = studio
        && till_of(studio, repos)?.0.id != card.merchant
    {
        return Err(unknown());
    }
    let today = merchant.zone.day(ask.now);
    if state_in(&card, today, repos)? != GiftCardState::Active {
        return Err(ProblemCode::GiftCardOver.into());
    }
    let used = GiftCardState::Used;
    repos
        .gift_cards()
        .set_state(&card.id, used, Some(person), ask.now)?;
    let what = Happened {
        merchant: &books,
        studio: None,
        at: ask.now,
        source: source(SourceKind::GiftCard, card.id.as_str()),
    };
    write(repos, ask, &what, sums(gift_card_used(card.amount))?)?;
    let row = CreditMoveRow {
        id: ask.new_id()?,
        merchant: card.merchant.clone(),
        person: person.clone(),
        amount: card.amount,
        reason: CreditReason::GiftCard,
        payment: None,
        note: None,
        by: ask.person().ok().cloned(),
        at: ask.now,
    };
    credit::add(&row, repos, ask)?;
    Ok(GiftCardUsed {
        merchant_id: card.merchant,
        amount: card.amount,
        currency: merchant.currency.to_string(),
    })
}

fn example_code() -> Token {
    Token(Secret::new("ABCD-EFGH-IJKL-MNOP".to_owned()))
}

impl Query for GetGiftCardCode {
    type Answer = GiftCardCode;
    const FACTS: Facts = Facts {
        name: "get_gift_card_code",
        path: "/api/v1/gift-cards/code",
        title: "The code of a gift card",
        description: "The code of a gift card, for whoever bought it, and for the desk if it was sold there. Whoever has the code can use the card.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            gift_card_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let Some(sale) = repos.gift_cards().sale_of(&self.gift_card_id)? else {
            return Ok(About::default());
        };
        let places = if sale.through == SoldThrough::Desk {
            vec![Scope::Studio(sale.studio)]
        } else {
            Vec::new()
        };
        Ok(About {
            owner: sale.buyer,
            places,
            ..About::default()
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<GiftCardCode, Stop> {
        let hidden = || Stop::from(ProblemCode::NotFound);
        let sale = repos.gift_cards().sale_of(&self.gift_card_id)?;
        let sale = sale.ok_or_else(hidden)?;
        // With a PIN alone it is the desk that asks, also about a card of their own.
        let is_buyer = !ask.actor.is_at_desk() && sale.buyer.as_ref() == Some(ask.person()?);
        if !is_buyer {
            // Of one bought on the web, only the buyer needs the code.
            if sale.through != SoldThrough::Desk {
                return Err(hidden());
            }
            require(ask.actor, &sells_at(&sale.studio)).map_err(|_| hidden())?;
        }
        let card = repos.gift_cards().get(&self.gift_card_id)?;
        let card = card.ok_or_else(hidden)?;
        let root = &ask.secrets.root;
        let code = root.open(Purpose::GiftCard, card.id.as_str(), &card.code_sealed);
        let column = "code_sealed";
        let code = code.map_err(|_| DbFault::Corrupt { column })?;
        let code: GiftCode = code
            .reveal()
            .parse()
            .map_err(|_| DbFault::Corrupt { column })?;
        Ok(GiftCardCode {
            code: Token(code.in_groups()),
        })
    }
}

impl Command for UseGiftCard {
    type Done = GiftCardUsed;
    const FACTS: Facts = Facts {
        name: "use_gift_card",
        path: "/api/v1/gift-cards/use",
        title: "Use a gift card",
        description: "Turns a gift card into credit of the person who asks. It happens once, with the whole amount. The credit pays for what the same merchant sells. On the web, it does not pay for memberships.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            code: example_code(),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<GiftCardUsed, Stop> {
        turn_into_credit(&self.code, ask.person()?, None, repos, ask)
    }
}

impl Command for UseGiftCardForClient {
    type Done = GiftCardUsed;
    const FACTS: Facts = Facts {
        name: "use_gift_card_for_client",
        path: "/api/v1/desk/gift-card/use",
        title: "Use a gift card for a client",
        description: "Turns a gift card into credit of a client who brought it to the desk. It happens once, with the whole amount.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            code: example_code(),
        }
    }

    fn needs(&self) -> Need {
        sells_at(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<GiftCardUsed, Stop> {
        if !is_here(&self.person_id, repos)? {
            return Err(Refusal::fields(&[("person_id", FieldCode::WrongForm)]).into());
        }
        let studio = Some(&self.studio_id);
        turn_into_credit(&self.code, &self.person_id, studio, repos, ask)
    }
}
