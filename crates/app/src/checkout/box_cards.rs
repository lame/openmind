//! A saved card in the payment box. A bad script of the website can sign in as the visitor, so that
//! is not enough here: a code by email opens the cards, for one order and no other.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::payment_box::{
    CardCodeSent, CardInBox, OpenSavedCards, SavedCardsOpened, StartSavedCard,
};
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::Need;
use openmind_core::booking::{BookingState, HOLD};
use openmind_core::id::{Id, PaymentMethod};
use openmind_core::keys::{same, token, token_hash};
use openmind_core::order::{Fulfilment, OrderState};
use openmind_core::payment::PaymentState;
use openmind_core::sign_in::{
    CODE_LASTS, ChallengeFacts, CodeCheck, TRIES, Used, after, card_code, check_code,
};
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::orders::{OrderRow, SoldThrough};
use openmind_ports::repos::payment_box::{BoxCard, CardCodeRow};
use openmind_ports::repos::saved_cards::{Payer, SavedCardRow};

use super::bill_box::opening;
use super::in_box::{at_box, before, check_takes_cards, order_to_pay, place_of_box};
use super::settle::chosen_in_box;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Stop};
use crate::form::too_many;
use crate::places::kept;
use crate::sales::HOLDS;
use crate::saved_cards::usable;
use crate::sign_in::email::address_hash;

const MOST_FOR_ORDER: u32 = 3;
const MOST_IN_A_DAY: u32 = 10;
const DAY: SignedDuration = SignedDuration::from_hours(24);

/// What the buyer can pay this order with. Never a gift card: a bad script could have it sent to
/// itself.
pub fn cards_for(order: &OrderRow, repos: &dyn Repos) -> Result<Vec<SavedCardRow>, DbFault> {
    let lines = repos.orders().lines(&order.id)?;
    let is_gift_card = lines
        .iter()
        .any(|one| one.line.gives == Fulfilment::GiftCard);
    let Some(person) = order.buyer.clone().filter(|_| !is_gift_card) else {
        return Ok(Vec::new());
    };
    let payer = Payer {
        person,
        merchant: order.merchant.clone(),
    };
    usable(&payer, repos)
}

/// Whether the box brought what the newest code of this order gave.
pub fn is_opened(order: &OrderRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let Some(secret) = ask.at_box.and_then(|at_box| at_box.opened.as_ref()) else {
        return Ok(false);
    };
    let newest = repos.payment_box().newest_card_code(&order.id)?;
    let hash = newest.and_then(|row| row.opened_hash);
    Ok(hash.is_some_and(|hash| same(hash.as_bytes(), token_hash(secret.reveal()).as_bytes())))
}

pub fn choose(
    card: &Id<PaymentMethod>,
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BoxCard, Stop> {
    if !is_opened(order, repos, ask)? {
        return Err(ProblemCode::CodeOver.into());
    }
    let mut cards = cards_for(order, repos)?.into_iter();
    let card = cards.find(|one| one.id == *card);
    Ok(BoxCard::Saved(card.ok_or(ProblemCode::NotFound)?.id))
}

/// Begun ones count, so a code is never said to be good for no time at all.
pub fn minutes_until(end: Timestamp, now: Timestamp) -> u8 {
    let seconds = end.duration_since(now).as_secs().max(0);
    u8::try_from(seconds.saturating_add(59) / 60).unwrap_or(u8::MAX)
}

/// There is something to pay, or a bank waits for someone whose box forgot what it knew.
fn check_moment(order: &OrderRow, repos: &dyn Repos) -> Result<(), Stop> {
    let last = repos.card_payments().last_of(&order.id)?;
    let last = last.filter(|last| last.state.is_open());
    let is_free = last.is_none_or(|last| {
        chosen_in_box(&last).is_some() && last.state == PaymentState::NeedsClient
    });
    let is_open = order.state == OrderState::AwaitingPayment
        && is_free
        && !repos.payment_box().was_left(&order.id)?;
    is_open.then_some(()).ok_or(ProblemCode::WrongMoment.into())
}

/// Reading an email takes a while, so the place is kept for longer. However many orders are begun for
/// it, that ends twenty minutes after the place was first kept.
fn keep_place(order: &OrderRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    for row in repos.bookings().paid_with(&order.id)? {
        let last = after(after(row.created_at, HOLD), HOLD);
        let until = after(ask.now, HOLD).min(last);
        let is_kept = row.state == BookingState::Held
            && row
                .runs_out_at
                .is_some_and(|end| end > ask.now && end < until);
        if is_kept {
            let row = BookingRow {
                runs_out_at: Some(until),
                ..row
            };
            kept(repos.bookings().change(&row)?)?;
        }
    }
    Ok(())
}

impl Command for StartSavedCard {
    type Done = CardCodeSent;
    const FACTS: Facts = Facts {
        name: "start_saved_card",
        path: "/api/v1/checkout/box/saved-card/start",
        title: "Ask for the code of a saved card",
        description: "For our payment box only, with its ticket: sends the buyer a code by email, with which a card they keep here can pay this one order. A new code ends the one before.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CardCodeSent, Stop> {
        let order = order_to_pay(repos, ask)?;
        let place = place_of_box(&order.id, repos)?;
        check_moment(&order, repos)?;
        check_takes_cards(&order, repos)?;
        let buyer = order.buyer.clone().ok_or(ProblemCode::NotFound)?;
        let mailbox = repos.people().mailbox(&buyer)?;
        let mailbox = mailbox.ok_or(ProblemCode::NotFound)?;
        if cards_for(&order, repos)?.is_empty() {
            return Err(ProblemCode::NotFound.into());
        }
        let sent = repos.payment_box().card_codes_for(&order.id)?;
        if sent >= MOST_FOR_ORDER {
            // The codes of a bill are counted for as long as they are kept.
            let is_bill = order.through == SoldThrough::Billing;
            return Err(too_many(if is_bill { DAY } else { HOLDS }));
        }
        let today = before(ask.now, DAY);
        if repos.payment_box().card_codes_to(&buyer, today)? >= MOST_IN_A_DAY {
            return Err(too_many(DAY));
        }
        if sent == 0 {
            keep_place(&order, repos, ask)?;
        }
        // Past the end of the box, no code is of use.
        let lasts = after(ask.now, CODE_LASTS);
        let ends = opening(&order, repos)?.map_or(lasts, |open| open.ends_at.min(lasts));
        let row = CardCodeRow {
            id: ask.new_id()?,
            place,
            person: buyer,
            order: order.id,
            facts: ChallengeFacts {
                tries_left: TRIES,
                expires_at: ends,
                used: Used::No,
            },
            opened_hash: None,
        };
        let address = address_hash(&mailbox.email, ask);
        repos.payment_box().add_card_code(&row, &address, ask.now)?;
        send(&row, repos, ask)?;
        Ok(CardCodeSent {
            minutes: minutes_until(ends, ask.now),
        })
    }
}

fn send(row: &CardCodeRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let effect = NewEffect {
        id: ask.new_id()?,
        once_key: format!("card_code:{}", row.id),
        lane: format!("challenge:{}", row.id),
        effect: Effect::SendCardCode(row.id.clone()),
        merchant: None,
        run_after: ask.now,
        give_up_at: row.facts.expires_at,
    };
    repos.effects().add(&effect, ask.now)
}

impl Command for OpenSavedCards {
    type Done = SavedCardsOpened;
    const FACTS: Facts = Facts {
        name: "open_saved_cards",
        path: "/api/v1/checkout/box/saved-card/open",
        title: "Show the saved cards for a code",
        description: "For our payment box only, with its ticket and the emailed code: which cards the buyer keeps here, and a secret with which one of them can pay this order.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            code: Token(openmind_core::secret::Secret::new("12345678".to_owned())),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SavedCardsOpened, Stop> {
        at_box(ask)?;
        let order = order_to_pay(repos, ask)?;
        place_of_box(&order.id, repos)?;
        check_moment(&order, repos)?;
        let row = repos.payment_box().newest_card_code(&order.id)?;
        let row = row.ok_or(ProblemCode::CodeOver)?;
        let expected = card_code(&ask.secrets.root, &row.id);
        match check_code(&expected, self.code.0.reveal(), row.facts, ask.now) {
            CodeCheck::Over => return Err(ProblemCode::CodeOver.into()),
            CodeCheck::Wrong => {
                repos.site_sessions().spend_site_try(&row.id)?;
                return Err(Stop::RefusedAndNoted(ProblemCode::WrongCode.into()));
            }
            CodeCheck::Right => {}
        }
        let secret = token(ask.random());
        let hash = token_hash(secret.reveal());
        repos.payment_box().open_cards(&row.id, &hash, ask.now)?;
        let cards = cards_for(&order, repos)?.into_iter().map(|card| CardInBox {
            card_id: card.id,
            brand: card.brand,
            last4: card.last4,
            expires: card.expires,
        });
        Ok(SavedCardsOpened {
            secret: Token(secret),
            cards: cards.collect(),
        })
    }
}
