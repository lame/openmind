//! The bill of a private session or a class, and what reminds of it.

use jiff::civil::{Date, Time};
use jiff::{SignedDuration, Span, Timestamp};
use openmind_core::booking::policy::UnpaidClass;
use openmind_core::id::{Id, Order};
use openmind_core::order::OrderState;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::orders::{BookingPart, OrderRow, PaidVisit};

use super::dates::day_of_year;
use super::receipts::{Paper, open, sold, sums};
use super::sending::recipient;
use super::visit::what;
use crate::action::Ask;
use crate::booking::Place;
use crate::card_accounts::account_of;
use crate::jobs::fault;

/// Days after the last day to pay.
const REMINDERS: [i64; 2] = [1, 8];
const IN_THE_MORNING: Time = Time::constant(10, 0, 0, 0);
const HELPS_FOR: SignedDuration = SignedDuration::from_hours(7 * 24);

/// The bill itself at `tell_at`, and two reminders. Each is left out if it is paid by then.
pub(crate) fn plan(
    order: &OrderRow,
    tell_at: Timestamp,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let zone = &place.studio.time_zone;
    let morning = |days: i64| {
        let day = order.pay_by?.saturating_add(Span::new().days(days));
        zone.end_at(day, IN_THE_MORNING)
    };
    let later = REMINDERS.into_iter().filter_map(morning);
    for (nth, at) in (0_u8..).zip(std::iter::once(tell_at).chain(later)) {
        let effect = NewEffect {
            id: ask.new_id()?,
            once_key: format!("bill:{}:{nth}", order.id),
            lane: format!("bill:{}", order.id),
            effect: Effect::TellOfBill {
                order: order.id.clone(),
                nth,
            },
            merchant: Some(order.merchant.clone()),
            run_after: at,
            give_up_at: after(at, HELPS_FOR),
        };
        repos.effects().add(&effect, ask.now)?;
    }
    Ok(())
}

pub(crate) fn takes_cards(order: &OrderRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    let account = account_of(&order.merchant, repos)?;
    Ok(account.is_some_and(|account| account.state.takes_cards()))
}

fn how(paper: &Paper<'_>, pay_by: Option<Date>, by_card: bool) -> String {
    let header = &paper.header;
    let day = pay_by.map(|day| day_of_year(day, header.locale));
    let day = day.unwrap_or_default();
    let when = header.say(
        &format!("Please pay by {day}."),
        &format!("Paga antes del final del {day}."),
    );
    let how = if by_card {
        header.say(
            "You can pay by card in your account, or at the studio.",
            "Puedes pagar con tarjeta en tu cuenta, o en el estudio.",
        )
    } else {
        header.say("You can pay at the studio.", "Puedes pagar en el estudio.")
    };
    format!("{when} {how}")
}

/// The class that it is a bill for. A private session has its name on the bill already, and a fee says
/// what it is.
fn class_of(visit: &PaidVisit, repos: &dyn Repos) -> Result<Option<Place>, DbFault> {
    let row = repos.bookings().get(&visit.booking)?;
    let Some(row) = row.filter(|_| visit.part == BookingPart::Whole) else {
        return Ok(None);
    };
    let place = Place::read(&row.session, repos).map_err(fault)?;
    Ok(Some(place).filter(|place| place.option.is_none()))
}

/// The email. `None` if it was paid or let go, or if there is nobody to write to.
pub(crate) fn letter(
    repos: &dyn Repos,
    (order, nth): (&Id<Order>, u8),
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let order = repos.orders().get(order)?;
    let Some(order) = order.filter(|order| order.state == OrderState::AwaitingPayment) else {
        return Ok(None);
    };
    let reader = match &order.buyer {
        Some(buyer) => recipient(buyer, repos)?,
        None => None,
    };
    let Some((reader, visit)) = reader.zip(repos.orders().visit_of(&order.id)?) else {
        return Ok(None);
    };
    let class = class_of(&visit, repos)?;
    let is_quiet = |place: &Place| place.rules.booking.unpaid_class == UnpaidClass::ListBill;
    if class.as_ref().is_some_and(is_quiet) {
        // The studio changed its mind since.
        return Ok(None);
    }
    let class = class.map(|place| what(&place, &reader.locale, repos));
    let Some((paper, studio)) = open(&order, &reader, visit.starts_at, now, repos)? else {
        return Ok(None);
    };
    let header = &paper.header;
    let title = match (visit.part, nth) {
        (BookingPart::Deposit, 0) => header.say("Your deposit", "Tu depósito"),
        (BookingPart::Deposit, _) => {
            header.say("Your deposit is still open", "Tu depósito sigue pendiente")
        }
        (_, 0) => header.say("Your bill", "Tu factura"),
        (_, _) => header.say("Your bill is still open", "Tu factura sigue pendiente"),
    };
    let lines = repos.orders().lines(&order.id)?;
    let lines = lines.iter().map(|line| sold(line, &paper, &studio));
    let lines = class.into_iter().chain(lines);
    let lines: Vec<_> = lines.collect::<Result<_, _>>()?;
    // Only who pays has it in their account, and not whoever else reads for a child.
    let is_theirs = order.buyer.as_ref() == Some(&reader.person);
    let by_card = is_theirs && takes_cards(&order, repos)?;
    // The card is asked for there, and not before someone presses the button.
    let page = is_theirs.then(|| header.link(("Your account", "Tu cuenta"), "/account"));
    let parts = [
        Some(format!("{title}\n{}", paper.head())),
        Some(lines.join("\n")),
        Some(sums(&paper)?.join("\n")),
        Some(how(&paper, order.pay_by, by_card)),
        page.flatten(),
    ];
    let parts: Vec<_> = parts.into_iter().flatten().collect();
    let subject = format!("{}: {title}, {}", header.company, paper.price(order.total));
    let letter = header.letter(subject, &parts);
    Ok(Some(reader.message(letter, None)))
}
