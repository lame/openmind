//! What follows from the news of a payment. Hearing the same twice changes nothing.

use openmind_contract::problem::ProblemCode;
use openmind_core::books::{SourceKind, Tender, payment};
use openmind_core::merchant::KeepsBooks;
use openmind_core::order::{OrderEvent, OrderState};
use openmind_core::payment::{PaymentEvent, PaymentFailure, PaymentState, PaymentStep, Shown};
use openmind_ports::database::DbFault;
use openmind_ports::payments::PaymentSeen;
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::orders::{OrderRow, SoldThrough};
use openmind_ports::repos::{DomainEvent, Repos};

use super::follow::send_back;
use crate::action::{Ask, Stop};
use crate::books::{Happened, sums, write};
use crate::courses::joining::check_order;
use crate::sales::{check_people, complete, moves, source};

/// Whether an answer of the provider is about this payment.
pub fn is_of(seen: &PaymentSeen, row: &CardPaymentRow) -> bool {
    seen.ours.as_ref() == Some(&row.id) && seen.money.amount == row.amount
}

/// The provider showed the payment.
pub fn hear(
    mut row: CardPaymentRow,
    seen: &PaymentSeen,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if !is_of(seen, &row) {
        return Err(ProblemCode::ServiceUnavailable.into());
    }
    if row.provider.is_none() {
        row.provider = Some(seen.payment.clone());
        repos.card_payments().change(&row)?;
    }
    happens(row, PaymentEvent::Shows(seen.shown), repos, ask)
}

/// It was paid, and giving what it was for was refused, for a reason that no check before saw. The
/// money must not stay without anything given for it.
pub fn cannot_give(
    row: CardPaymentRow,
    seen: &PaymentSeen,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let next = row.state.next(PaymentEvent::Shows(seen.shown));
    let is_paid = next == Ok(PaymentStep::To(PaymentState::Succeeded));
    if !is_paid || !is_of(seen, &row) {
        return Ok(());
    }
    let provider = Some(seen.payment.clone());
    send_back(CardPaymentRow { provider, ..row }, repos, ask)
}

/// Something about the payment became known.
pub fn happens(
    mut row: CardPaymentRow,
    event: PaymentEvent,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    // Its money is on the way back, so nothing about it is news.
    if row.failure == Some(PaymentFailure::SentBack) {
        return Ok(());
    }
    match row.state.next(event) {
        Ok(PaymentStep::To(PaymentState::Succeeded)) => came(row, repos, ask),
        Ok(PaymentStep::To(state)) => {
            row.state = state;
            if state.is_open() {
                return Ok(repos.card_payments().change(&row)?);
            }
            row.failure = Some(why(event));
            ends(row, repos, ask)
        }
        // Money that is only on its way cannot be sent back. We hear of it again when it is here.
        Ok(PaymentStep::LateMoney) if event == PaymentEvent::Shows(Shown::Succeeded) => {
            send_back(row, repos, ask)
        }
        // An answer that cannot be right changes nothing. The next one tells.
        Ok(PaymentStep::LateMoney | PaymentStep::Same) | Err(_) => Ok(()),
    }
}

fn why(event: PaymentEvent) -> PaymentFailure {
    use openmind_core::payment::Closed;
    match event {
        PaymentEvent::Shows(Shown::Closed(Closed::Declined)) => PaymentFailure::Declined,
        PaymentEvent::Shows(Shown::Closed(Closed::GivenUp)) => PaymentFailure::GivenUp,
        PaymentEvent::Shows(
            Shown::Unknown | Shown::NeedsClient | Shown::Processing | Shown::Succeeded,
        )
        | PaymentEvent::AnswerLost
        | PaymentEvent::CancelAsked => PaymentFailure::NotTaken,
    }
}

/// No money comes from it any more. An order of the web is over with its payment. A bill of a
/// membership stays, and is tried again.
pub fn ends(mut row: CardPaymentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    row.settled_at = Some(ask.now);
    repos.card_payments().change(&row)?;
    let mut order = order_of(&row, repos)?;
    if order.through == SoldThrough::Web && order.state == OrderState::AwaitingPayment {
        moves(&mut order, OrderEvent::GivenUp, repos)?;
    }
    Ok(())
}

/// We can no longer ask about it, because the account goes. If it took money after all, that shows
/// at the provider.
pub fn let_go(mut row: CardPaymentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    row.state = PaymentState::Failed;
    row.failure = Some(PaymentFailure::NotTaken);
    ends(row, repos, ask)
}

fn order_of(row: &CardPaymentRow, repos: &dyn Repos) -> Result<OrderRow, Stop> {
    let order = repos.orders().get(&row.order)?;
    Ok(order.ok_or(ProblemCode::NotFound)?)
}

/// The money came. If what it was for can still be given, it is.
fn came(mut row: CardPaymentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let mut order = order_of(&row, repos)?;
    let lines = repos.orders().lines(&order.id)?;
    let can_give =
        check_people(&order, &lines, repos).and_then(|()| check_order(&order, &lines, repos, ask));
    let fits = match can_give {
        Ok(()) => order.state == OrderState::AwaitingPayment,
        Err(Stop::Db(fault)) => return Err(fault.into()),
        Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => false,
    };
    if !fits {
        return send_back(row, repos, ask);
    }
    row.state = PaymentState::Succeeded;
    row.settled_at = Some(ask.now);
    repos.card_payments().change(&row)?;
    let mut merchants = repos.books().merchants()?.into_iter();
    let seller = merchants.find(|one| one.id == order.merchant);
    let seller = seller.ok_or(ProblemCode::NotFound)?;
    // A pause stops new payments. This one was begun before it.
    let books = KeepsBooks::check(seller.id, seller.zone, seller.state);
    let books = books.ok_or(ProblemCode::NotLive)?;
    complete(&mut order, &lines, &books, repos, ask)?;
    let what = Happened {
        merchant: &books,
        studio: Some(&order.studio),
        at: ask.now,
        source: source(SourceKind::Payment, row.id.as_str()),
    };
    write(repos, ask, &what, sums(payment(Tender::Card, row.amount))?)?;
    Ok(())
}

/// Notes that the money goes back.
pub fn note_sent_back(
    row: &mut CardPaymentRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    row.state = PaymentState::Failed;
    row.failure = Some(PaymentFailure::SentBack);
    repos.card_payments().change(row)?;
    let event = DomainEvent::OrderSentBack {
        order: row.order.clone(),
    };
    repos.events().add(&event, ask.actor, ask.now)
}
