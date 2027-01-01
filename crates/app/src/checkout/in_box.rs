//! The payment box on a website of the studio. Any script there can read its ticket, so there is
//! nothing at Stripe that a browser could confirm: our own key does it, each time.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::checkout::BoxTicket;
use openmind_contract::payment_box::{
    BoxAnswer, BoxBuyer, BoxNow, BoxShown, GoOnInBox, PayInBox, PayWith, Repeats,
};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sign_in::Token;
use openmind_contract::typed::Held;
use openmind_core::access::Need;
use openmind_core::books::SoldAs;
use openmind_core::box_ticket::{read_ticket, ticket};
use openmind_core::contact::Email;
use openmind_core::id::{Id, Order, Person};
use openmind_core::membership::Rhythm;
use openmind_core::order::{Fulfilment, OrderEvent, OrderState};
use openmind_core::payment::{PaymentFailure, PaymentState};
use openmind_core::product::ProductTerms;
use openmind_core::secret::Secret;
use openmind_ports::database::DbFault;
use openmind_ports::payments::{PaymentSeen, WaitsFor};
use openmind_ports::repos::Repos;
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::orders::{OrderRow, SoldThrough};
use openmind_ports::repos::payment_box::{BoxCard, InBox};
use openmind_ports::repos::site_sessions::SitePlace;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::bill_box::{self, Opening, check_open, check_ticket, is_over, is_told, opening};
use super::box_cards::{cards_for, choose, is_opened};
use super::box_page::PAGE;
use super::follow::look_once;
use super::robots;
use super::settle::chosen_in_box;
use super::{With, begin, settle};
use crate::action::{Ask, AtBox, CalledFrom, Command, Facts, Query, Risk, Said, Stop};
use crate::card_accounts::account_of;
use crate::form::{Form, too_many};
use crate::sales::billing::price_bill;
use crate::sales::lists::info;
use crate::sales::shelf::price_later;
use crate::sales::{moves, seller};
use crate::sign_in::may_sign_in;

/// Cards that can be tried for one order.
const MOST_TRIES: u32 = 5;
pub const DAY: SignedDuration = SignedDuration::from_hours(24);
pub const HOUR: SignedDuration = SignedDuration::from_hours(1);
const MOST_IN_A_DAY: u32 = 10;
/// Many people can share one network.
const MOST_IN_AN_HOUR: u32 = 20;

/// What a website needs to show the box, while there is something left to pay in it.
pub fn ticket_for(
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<BoxTicket>, DbFault> {
    let Some(Opening { ends_at, .. }) = opening(order, repos)? else {
        return Ok(None);
    };
    let is_in_box = repos.payment_box().credit_in_box(&order.id)?.is_some();
    if !is_in_box || is_over(order, repos, ask)? {
        return Ok(None);
    }
    let ticket = ticket(&ask.secrets.root, &order.id, ends_at);
    let url = format!("{}{PAGE}#{}", ask.origin, ticket.reveal());
    Ok(Some(BoxTicket {
        url: Token(Secret::new(url)),
        ends_at,
    }))
}

pub fn at_box<'a>(ask: &Ask<'a>) -> Result<&'a AtBox, Stop> {
    Ok(ask.at_box.ok_or(ProblemCode::NeedsSignIn)?)
}

/// The order of the ticket, to pay it.
pub fn order_to_pay(repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderRow, Stop> {
    let order = order_until(ask.now, repos, ask)?;
    if let Some(buyer) = &order.buyer
        && !may_sign_in(buyer, repos)?
    {
        return Err(ProblemCode::WrongMoment.into());
    }
    check_open(&order, repos, ask)?;
    Ok(order)
}

/// To see what became of it. A card can be asked for the money in the last second, so the box
/// still answers for a day after the time to pay.
pub fn order(repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderRow, Stop> {
    order_until(before(ask.now, DAY), repos, ask)
}

fn order_until(now: Timestamp, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderRow, Stop> {
    let ticket = at_box(ask)?.ticket.reveal();
    let id = read_ticket(&ask.secrets.root, ticket, now).ok_or(ProblemCode::NeedsSignIn)?;
    check_ticket(&id, ticket, repos, ask)?;
    Ok(repos.orders().get(&id)?.ok_or(ProblemCode::NotFound)?)
}

/// The address where the order began, or where the bill was opened, if the studio still lets it sell.
pub fn place_of_box(order: &Id<Order>, repos: &dyn Repos) -> Result<SitePlace, Stop> {
    let (from, page) = if let Some(bill) = repos.payment_box().bill_box(order)? {
        (bill.place.site, bill.place.origin.as_str().to_owned())
    } else {
        let from = repos.sites().order_from(order)?;
        let from = from.ok_or(ProblemCode::NotFound)?;
        (from.site, from.origin)
    };
    let mut sites = repos.sites().list()?.into_iter();
    let site = sites.find(|site| site.id == from);
    let site = site.ok_or(ProblemCode::OriginNotListed)?;
    let mut origins = site.origins.into_iter();
    let origin = origins.find(|own| own.as_str() == page);
    let origin = origin.ok_or(ProblemCode::OriginNotListed)?;
    if !site.allows.payment {
        return Err(ProblemCode::TurnedOffHere.into());
    }
    Ok(SitePlace {
        site: site.id,
        origin,
    })
}

pub fn check_takes_cards(order: &OrderRow, repos: &dyn Repos) -> Result<(), Stop> {
    let (seller, _) = seller(&order.merchant, repos)?;
    let account = account_of(&seller.id, repos)?;
    let takes_cards = account.is_some_and(|account| account.state.takes_cards());
    Ok(takes_cards.then_some(()).ok_or(ProblemCode::NoCards)?)
}

/// Whether another card can be tried after this one. The order stays open for it.
pub fn takes_another(
    row: &CardPaymentRow,
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, DbFault> {
    let was_refused = match row.failure {
        Some(
            PaymentFailure::Declined
            | PaymentFailure::DeclinedForGood
            | PaymentFailure::NeedsPerson
            | PaymentFailure::NotTaken,
        ) => true,
        Some(
            PaymentFailure::GivenUp
            | PaymentFailure::SentBack
            | PaymentFailure::ReaderOff
            | PaymentFailure::ReaderBusy
            | PaymentFailure::NotKnown,
        )
        | None => false,
    };
    let is_open = opening(order, repos)?.is_some_and(|opening| {
        let tries = row.attempt.saturating_sub(opening.tries_before);
        opening.has(row) && was_refused && tries < MOST_TRIES && opening.ends_at > ask.now
    });
    Ok(is_open && !repos.payment_box().was_left(&order.id)?)
}

/// Gives up an order for which no payment is under way.
pub fn leave(id: &Id<Order>, repos: &dyn Repos) -> Result<(), Stop> {
    let order = repos.orders().get(id)?.ok_or(ProblemCode::NotFound)?;
    let is_open = order.state == OrderState::AwaitingPayment && order.through == SoldThrough::Web;
    if !is_open || repos.payment_box().credit_in_box(id)?.is_none() {
        return Ok(());
    }
    moves(&mut { order }, OrderEvent::GivenUp, repos)
}

pub fn before(at: Timestamp, time: SignedDuration) -> Timestamp {
    at.checked_sub(time).unwrap_or(at)
}

pub fn note_decline(row: &CardPaymentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let order = repos.orders().get(&row.order)?;
    let buyer = order.and_then(|order| order.buyer);
    let network = row.here.as_ref().and_then(|here| here.network.as_deref());
    match (buyer, network) {
        (Some(buyer), Some(network)) => {
            let repo = repos.payment_box();
            repo.note_decline(&row.id, &buyer, network, ask.now)
        }
        _ => Ok(()),
    }
}

/// Whoever tries out stolen cards needs many tries. The studio's own page has to do then.
fn check_declines(
    buyer: &Id<Person>,
    network: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let repo = repos.payment_box();
    if repo.declines_of(buyer, before(ask.now, DAY))? >= MOST_IN_A_DAY {
        return Err(too_many(DAY));
    }
    if repo.declines_from(network, before(ask.now, HOUR))? >= MOST_IN_AN_HOUR {
        return Err(too_many(HOUR));
    }
    Ok(())
}

/// Where the payment stands. Only while a bank asks for it is there a secret of Stripe.
fn now(
    order: &OrderRow,
    payment: Option<&CardPaymentRow>,
    (seen, is_opened): (Option<&PaymentSeen>, bool),
    is_over: bool,
) -> BoxNow {
    if order.paid_at.is_some() {
        return BoxNow::Paid;
    }
    match payment {
        Some(row) if row.failure == Some(PaymentFailure::SentBack) => BoxNow::SentBack,
        Some(row) if row.state.is_open() => {
            bank_check(row, seen, is_opened).unwrap_or(BoxNow::Working)
        }
        Some(row) if row.failure != Some(PaymentFailure::GivenUp) => BoxNow::Declined {
            try_again: !is_over,
        },
        Some(_) | None if is_over => BoxNow::Over,
        Some(_) | None => BoxNow::Ready,
    }
}

/// A script of the website can ask too, so what opens the check of a saved card is shown only to the
/// box that had the code.
fn bank_check(row: &CardPaymentRow, seen: Option<&PaymentSeen>, is_opened: bool) -> Option<BoxNow> {
    let seen = seen.filter(|seen| settle::is_of(seen, row))?;
    let is_asked = row.state == PaymentState::NeedsClient && seen.waits_for == Some(WaitsFor::Bank);
    let secret = seen.client_secret.clone().filter(|_| is_asked)?;
    let may_see = is_opened || chosen_in_box(row).is_none();
    Some(BoxNow::BankCheck {
        client_secret: may_see.then_some(Token(secret)),
    })
}

/// The networks that cards were typed in, and the declines. Called once a day.
pub fn forget_old(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    repos.payment_box().forget_networks(before(ask.now, DAY))
}

fn stands(order: &OrderRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BoxNow, DbFault> {
    let last = repos.card_payments().last_of(&order.id)?;
    let opening = opening(order, repos)?;
    let payment = last.as_ref().filter(|row| is_told(row, opening));
    let is_open = last.as_ref().is_some_and(|row| row.state.is_open());
    if is_open && payment.is_none() && order.paid_at.is_none() {
        return Ok(BoxNow::Working);
    }
    let goes_back = |row: &CardPaymentRow| row.failure == Some(PaymentFailure::SentBack);
    let has_money = order.paid_at.is_some() || payment.is_some_and(goes_back);
    if !is_open && !has_money && repos.payment_box().was_left(&order.id)? {
        return Ok(BoxNow::Over);
    }
    let seen = match ask.outside {
        Some(Said::Payment(seen)) => Some(&**seen),
        Some(_) | None => None,
    };
    let is_opened = is_opened(order, repos, ask)?;
    let is_over = is_over(order, repos, ask)?;
    Ok(now(order, payment, (seen, is_opened), is_over))
}

fn keeps_card(order: &Id<Order>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let lines = repos.orders().lines(order)?;
    let mut lines = lines.iter();
    Ok(lines.any(|one| one.line.gives == Fulfilment::Membership))
}

/// What a membership costs again, and when.
pub fn repeats(
    order: &OrderRow,
    repos: &dyn Repos,
    ask_at: Timestamp,
) -> Result<Option<Repeats>, DbFault> {
    if order.through == SoldThrough::Billing {
        return bill_box::repeats(order, repos, ask_at);
    }
    let lines = repos.orders().lines(&order.id)?;
    let mut lines = lines.iter().map(|one| &one.line);
    let Some(line) = lines.find(|line| line.gives == Fulfilment::Membership) else {
        return Ok(None);
    };
    let terms = repos.products().terms(&line.product)?;
    let mut merchants = repos.books().merchants()?.into_iter();
    let zone = merchants.find(|one| one.id == order.merchant);
    let (Some(ProductTerms::Membership(terms)), Some(merchant)) = (terms, zone) else {
        return Ok(None);
    };
    let today = merchant.zone.day(ask_at);
    let first = Rhythm::from_day(terms.every, today).period(today);
    let price = price_later(line, repos, order.created_at)?;
    let priced = price_bill(
        (&line.product, price, SoldAs::Memberships),
        &merchant,
        repos,
        ask_at,
    )?;
    Ok(Some(Repeats {
        price: priced.total,
        every: terms.every,
        next_on: first.until,
    }))
}

fn shorten(email: &str) -> String {
    let (name, host) = email.split_once('@').unwrap_or((email, ""));
    let first = name.chars().next().map(String::from);
    format!("{}…@{host}", first.unwrap_or_default())
}

fn buyer_of(order: &OrderRow, repos: &dyn Repos) -> Result<BoxBuyer, Stop> {
    let buyer = order.buyer.as_ref().ok_or(ProblemCode::NotFound)?;
    let name = repos.people().name(buyer)?.ok_or(ProblemCode::NotFound)?;
    let family = name.family.chars().next().map(|first| format!(" {first}."));
    let mailbox = repos.people().mailbox(buyer)?;
    Ok(BoxBuyer {
        name: format!("{}{}", name.given, family.unwrap_or_default()),
        email: mailbox.map_or_else(String::new, |mailbox| shorten(mailbox.email.as_str())),
    })
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShowBox {}

impl Query for ShowBox {
    type Answer = BoxShown;
    const FACTS: Facts = Facts {
        name: "show_payment_box",
        path: "/api/v1/checkout/box/show",
        title: "What the payment box shows",
        description: "For our payment box only, with its ticket: what is paid, for whose account, whether the card is kept, and where the payment stands.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BoxShown, Stop> {
        let order = order(repos, ask)?;
        let credit = repos.payment_box().credit_in_box(&order.id)?;
        let credit = credit.ok_or(ProblemCode::NotFound)?;
        let account = account_of(&order.merchant, repos)?;
        let mut studios = repos.places().studios()?.into_iter();
        let studio = studios.find(|one| one.id == order.studio);
        let by_card = order.total.minus(credit);
        Ok(BoxShown {
            studio: studio.ok_or(ProblemCode::NotFound)?.name,
            page: place_of_box(&order.id, repos)?.origin.as_str().to_owned(),
            by_card: by_card.map_err(|_| DbFault::TooLarge)?,
            buyer: buyer_of(&order, repos)?,
            keeps_card: keeps_card(&order.id, repos)?,
            repeats: repeats(&order, repos, ask.now)?,
            has_saved_card: !cards_for(&order, repos)?.is_empty(),
            is_try_out: repos.try_out().is_one()?,
            public_key: account.map(|account| account.public.as_str().to_owned()),
            ends_at: opening(&order, repos)?.map(|opening| opening.ends_at),
            is_bill: order.through == SoldThrough::Billing,
            robot_check: robots::needed(&order, repos, ask)?.map(|keys| keys.site),
            now: stands(&order, repos, ask)?,
            // The box says it shorter, and the website's own words are not for it.
            order: openmind_contract::sales::OrderInfo {
                buyer_name: None,
                site: None,
                ..info(order, repos, ask.now)?
            },
        })
    }
}

/// No script of the website can type into our frame. So this shows that the person means to pay
/// into this account, before a card is kept there.
fn check_email(
    typed: &impl Held<Value = Option<Email>>,
    buyer: &Id<Person>,
    repos: &dyn Repos,
) -> Result<(), Stop> {
    let mut form = Form::default();
    if let Some(typed) = form.take("with.email", typed)? {
        let mailbox = repos.people().mailbox(buyer)?;
        let is_theirs = mailbox
            .is_some_and(|mailbox| mailbox.email.as_str().eq_ignore_ascii_case(typed.as_str()));
        form.check("with.email", is_theirs);
    } else {
        form.refuse("with.email", FieldCode::Missing);
    }
    Ok(form.finish()?)
}

impl Command for PayInBox {
    type Done = BoxAnswer;
    const FACTS: Facts = Facts {
        name: "pay_in_box",
        path: "/api/v1/checkout/box/pay",
        title: "Pay in the payment box",
        description: "For our payment box only, with its ticket: begins to take the money from the card that was typed, or from a saved one after the emailed code.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            with: PayWith::NewCard {
                confirmation_token: "ctoken_1Example".to_owned(),
                email: None,
            },
            robot_answer: None,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BoxAnswer, Stop> {
        let order = order_to_pay(repos, ask)?;
        place_of_box(&order.id, repos)?;
        let credit = repos.payment_box().credit_in_box(&order.id)?;
        let credit = credit.ok_or(ProblemCode::NotFound)?;
        let last = repos.card_payments().last_of(&order.id)?;
        let is_paying = last.as_ref().is_some_and(|last| last.state.is_open());
        if is_paying || order.state != OrderState::AwaitingPayment {
            return Err(ProblemCode::WrongMoment.into());
        }
        check_takes_cards(&order, repos)?;
        let buyer = order.buyer.as_ref().ok_or(ProblemCode::NotFound)?;
        let (with, keeps_card) = match &self.with {
            PayWith::NewCard {
                confirmation_token,
                email,
            } => {
                let keeps_card = keeps_card(&order.id, repos)?;
                if keeps_card {
                    check_email(email, buyer, repos)?;
                }
                (BoxCard::Typed(typed(confirmation_token)?), keeps_card)
            }
            PayWith::SavedCard { card_id } => (choose(card_id, &order, repos, ask)?, false),
        };
        let network = robots::network_of(ask)?;
        check_declines(buyer, &network, repos, ask)?;
        robots::check(&order, repos, ask)?;
        let here = InBox {
            with,
            keeps_card,
            network: Some(network),
        };
        let attempt = last.map_or(1, |last| last.attempt.saturating_add(1));
        begin((&order, credit), attempt, With::Box(here), repos, ask)?;
        let now = BoxNow::Working;
        Ok(BoxAnswer { now })
    }
}

fn typed(token: &str) -> Result<openmind_ports::payments::ConfirmationToken, Stop> {
    let typed = token.parse().ok();
    let typed = typed.filter(|_| token.starts_with("ctoken_"));
    Ok(typed.ok_or(crate::action::Refusal::wrong("with.confirmation_token"))?)
}

impl Command for GoOnInBox {
    type Done = BoxAnswer;
    const FACTS: Facts = Facts {
        name: "go_on_in_box",
        path: "/api/v1/checkout/box/go-on",
        title: "Go on after the bank's check",
        description: "For our payment box only, with its ticket: the bank has checked the person, or they gave up. We ask Stripe, and confirm the payment once more if it is our turn.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BoxAnswer, Stop> {
        let order = order(repos, ask)?;
        let payment = repos.card_payments().last_of(&order.id)?;
        if let Some(payment) = payment.filter(|payment| payment.state.is_open()) {
            look_once(&payment, repos, ask)?;
        }
        Ok(BoxAnswer {
            now: stands(&order, repos, ask)?,
        })
    }
}
