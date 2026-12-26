//! The payment box on a website of the studio. Any script there can read its ticket, so there is
//! nothing at Stripe that a browser could confirm: our own key does it, each time.

use std::net::IpAddr;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::checkout::BoxTicket;
use openmind_contract::payment_box::{BoxAnswer, BoxBuyer, BoxNow, BoxShown, GoOnInBox, PayInBox};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sign_in::Token;
use openmind_core::access::Need;
use openmind_core::box_ticket::{read_ticket, ticket};
use openmind_core::id::{Id, Order, Person};
use openmind_core::keys::Purpose;
use openmind_core::order::{Fulfilment, OrderEvent, OrderState};
use openmind_core::payment::{PaymentFailure, PaymentState};
use openmind_core::secret::Secret;
use openmind_ports::database::DbFault;
use openmind_ports::payments::{PaymentSeen, WaitsFor};
use openmind_ports::repos::Repos;
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::orders::{OrderRow, SoldThrough};
use openmind_ports::repos::payment_box::InBox;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::box_page::PAGE;
use super::follow::look_once;
use super::{With, begin, settle};
use crate::action::{Ask, AtBox, CalledFrom, Command, Facts, Query, Risk, Said, Stop};
use crate::card_accounts::account_of;
use crate::form::{Form, too_many};
use crate::sales::lists::info;
use crate::sales::{moves, seller};

/// Cards that can be tried for one order.
const MOST_TRIES: u32 = 5;
const DAY: SignedDuration = SignedDuration::from_hours(24);
const HOUR: SignedDuration = SignedDuration::from_hours(1);
const MOST_IN_A_DAY: u32 = 10;
/// Many people can share one network.
const MOST_IN_AN_HOUR: u32 = 20;

/// What a website needs to show the box, while there is something left to pay in it.
pub fn ticket_for(
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<BoxTicket>, DbFault> {
    let ends_at = order.expires_at.filter(|until| *until > ask.now);
    let Some(ends_at) = ends_at.filter(|_| order.state == OrderState::AwaitingPayment) else {
        return Ok(None);
    };
    if repos.payment_box().credit_in_box(&order.id)?.is_none() {
        return Ok(None);
    }
    let ticket = ticket(&ask.secrets.root, &order.id, ends_at);
    let url = format!("{}{PAGE}#{}", ask.origin, ticket.reveal());
    Ok(Some(BoxTicket {
        url: Token(Secret::new(url)),
        ends_at,
    }))
}

fn at_box<'a>(ask: &Ask<'a>) -> Result<&'a AtBox, Stop> {
    Ok(ask.at_box.ok_or(ProblemCode::NeedsSignIn)?)
}

/// The order of the ticket, to pay it.
fn order_to_pay(repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderRow, Stop> {
    order_until(ask.now, repos, ask)
}

/// To see what became of it. A card can be asked for the money in the last second, so the box
/// still answers for a day after the time to pay.
pub fn order(repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderRow, Stop> {
    order_until(before(ask.now, DAY), repos, ask)
}

fn order_until(now: Timestamp, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderRow, Stop> {
    let ticket = at_box(ask)?.ticket.reveal();
    let id = read_ticket(&ask.secrets.root, ticket, now).ok_or(ProblemCode::NeedsSignIn)?;
    Ok(repos.orders().get(&id)?.ok_or(ProblemCode::NotFound)?)
}

/// The address where the order began, if the studio still lets it sell.
fn page_of(order: &Id<Order>, repos: &dyn Repos) -> Result<String, Stop> {
    let from = repos.sites().order_from(order)?;
    let from = from.ok_or(ProblemCode::NotFound)?;
    let mut sites = repos.sites().list()?.into_iter();
    let site = sites.find(|site| site.id == from.site);
    let site = site.ok_or(ProblemCode::OriginNotListed)?;
    if !site.origins.iter().any(|own| own.as_str() == from.origin) {
        return Err(ProblemCode::OriginNotListed.into());
    }
    if site.allows.payment {
        Ok(from.origin)
    } else {
        Err(ProblemCode::TurnedOffHere.into())
    }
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
    let is_open = row.here.is_some()
        && was_refused
        && row.attempt < MOST_TRIES
        && order.expires_at.is_some_and(|until| until > ask.now);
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

/// One household has a whole range of the newer addresses, so they count as one.
fn network_of(address: &str) -> String {
    match address.parse() {
        Ok(IpAddr::V6(address)) => {
            let [one, two, three, four, ..] = address.segments();
            format!("{one:x}:{two:x}:{three:x}:{four:x}")
        }
        Ok(IpAddr::V4(_)) | Err(_) => address.to_owned(),
    }
}

fn before(at: Timestamp, time: SignedDuration) -> Timestamp {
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
    seen: Option<&PaymentSeen>,
    ask: &Ask<'_>,
) -> BoxNow {
    if order.paid_at.is_some() {
        return BoxNow::Paid;
    }
    let is_over = order.state != OrderState::AwaitingPayment
        || order.expires_at.is_none_or(|until| until <= ask.now);
    match payment {
        Some(row) if row.failure == Some(PaymentFailure::SentBack) => BoxNow::SentBack,
        Some(row) if row.state.is_open() => bank_check(row, seen).unwrap_or(BoxNow::Working),
        Some(row) if row.failure != Some(PaymentFailure::GivenUp) => BoxNow::Declined {
            try_again: !is_over,
        },
        Some(_) | None if is_over => BoxNow::Over,
        Some(_) | None => BoxNow::Ready,
    }
}

fn bank_check(row: &CardPaymentRow, seen: Option<&PaymentSeen>) -> Option<BoxNow> {
    let seen = seen.filter(|seen| settle::is_of(seen, row))?;
    let is_asked = row.state == PaymentState::NeedsClient && seen.waits_for == Some(WaitsFor::Bank);
    let secret = seen.client_secret.clone().filter(|_| is_asked)?;
    Some(BoxNow::BankCheck {
        client_secret: Token(secret),
    })
}

/// The networks that cards were typed in, and the declines. Called once a day.
pub fn forget_old(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    repos.payment_box().forget_networks(before(ask.now, DAY))
}

fn stands(order: &OrderRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BoxNow, DbFault> {
    let payment = repos.card_payments().last_of(&order.id)?;
    let is_open = payment.as_ref().is_some_and(|row| row.state.is_open());
    let goes_back = |row: &CardPaymentRow| row.failure == Some(PaymentFailure::SentBack);
    let has_money = order.paid_at.is_some() || payment.as_ref().is_some_and(goes_back);
    if !is_open && !has_money && repos.payment_box().was_left(&order.id)? {
        return Ok(BoxNow::Over);
    }
    let seen = match ask.outside {
        Some(Said::Payment(seen)) => Some(&**seen),
        Some(_) | None => None,
    };
    Ok(now(order, payment.as_ref(), seen, ask))
}

fn keeps_card(order: &Id<Order>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let lines = repos.orders().lines(order)?;
    let mut lines = lines.iter();
    Ok(lines.any(|one| one.line.gives == Fulfilment::Membership))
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
            page: page_of(&order.id, repos)?,
            by_card: by_card.map_err(|_| DbFault::TooLarge)?,
            buyer: buyer_of(&order, repos)?,
            keeps_card: keeps_card(&order.id, repos)?,
            public_key: account.map(|account| account.public.as_str().to_owned()),
            ends_at: order.expires_at,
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
fn check_email(typed: Option<&str>, buyer: &Id<Person>, repos: &dyn Repos) -> Result<(), Stop> {
    let typed = typed.map(str::trim).unwrap_or_default();
    let mut form = Form::default();
    if typed.is_empty() {
        form.refuse("email", FieldCode::Missing);
    } else {
        let mailbox = repos.people().mailbox(buyer)?;
        let is_theirs =
            mailbox.is_some_and(|mailbox| mailbox.email.as_str().eq_ignore_ascii_case(typed));
        form.check("email", is_theirs);
    }
    Ok(form.finish()?)
}

impl Command for PayInBox {
    type Done = BoxAnswer;
    const FACTS: Facts = Facts {
        name: "pay_in_box",
        path: "/api/v1/checkout/box/pay",
        title: "Pay in the payment box",
        description: "For our payment box only, with its ticket: begins to take the money from the card that was typed.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            confirmation_token: "ctoken_1Example".to_owned(),
            email: None,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BoxAnswer, Stop> {
        let order = order_to_pay(repos, ask)?;
        page_of(&order.id, repos)?;
        let credit = repos.payment_box().credit_in_box(&order.id)?;
        let credit = credit.ok_or(ProblemCode::NotFound)?;
        let last = repos.card_payments().last_of(&order.id)?;
        let is_paying = last.as_ref().is_some_and(|last| last.state.is_open());
        if is_paying || order.state != OrderState::AwaitingPayment {
            return Err(ProblemCode::WrongMoment.into());
        }
        let (seller, _) = seller(&order.merchant, repos)?;
        let account = account_of(&seller.id, repos)?;
        if !account.is_some_and(|account| account.state.takes_cards()) {
            return Err(ProblemCode::NoCards.into());
        }
        let buyer = order.buyer.as_ref().ok_or(ProblemCode::NotFound)?;
        let keeps_card = keeps_card(&order.id, repos)?;
        if keeps_card {
            check_email(self.email.as_deref(), buyer, repos)?;
        }
        let root = &ask.secrets.root;
        let network = root.mark_text(Purpose::NetworkHash, &network_of(&at_box(ask)?.network));
        check_declines(buyer, &network, repos, ask)?;
        let here = InBox {
            typed: typed(&self.confirmation_token)?,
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
    Ok(typed.ok_or(crate::action::Refusal::wrong("confirmation_token"))?)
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
