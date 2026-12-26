//! What follows from the news of a payment. Hearing the same twice changes nothing.

use openmind_contract::problem::ProblemCode;
use openmind_core::books::{SourceKind, Tender, payment};
use openmind_core::id::{Id, PaymentMethod};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_core::order::{Fulfilment, OrderEvent, OrderState};
use openmind_core::payment::{PaymentEvent, PaymentFailure, PaymentState, PaymentStep, Shown};
use openmind_ports::database::DbFault;
use openmind_ports::payments::{DeclineReason, PaymentSeen, WaitsFor};
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::orders::{OrderRow, SoldLine, SoldThrough};
use openmind_ports::repos::payment_box::BoxCard;
use openmind_ports::repos::saved_cards::Payer;
use openmind_ports::repos::{DomainEvent, Repos};

use super::follow::{look_once, send_back};
use super::in_box;
use crate::action::{Ask, Stop};
use crate::books::{Happened, sums, write};
use crate::courses::joining::check_order;
use crate::memberships::charge;
use crate::sales::{check_people, complete, moves, source, take_one};
use crate::saved_cards::{plan_to_read, use_for_memberships};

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
    if row.card.is_some()
        && let Some(decline) = &seen.decline
    {
        row.failure = Some(why_declined(decline.reason));
    }
    if is_declined_while_leaving(&row, seen) {
        row.failure = seen.decline.as_ref().map(|no| why_declined(no.reason));
        repos.card_payments().change(&row)?;
        in_box::note_decline(&row, repos, ask)?;
    }
    if is_untried(&row, seen) {
        return Ok(());
    }
    if is_declined_here(&row, seen) {
        return decline(row, seen, repos, ask);
    }
    happens(row, PaymentEvent::Shows(seen.shown), repos, ask)
}

/// In the payment box, a payment is there before anyone asks the card for money. So its number is
/// known before any money can move, and nothing is asked of the card once the person has left.
pub fn is_untried(row: &CardPaymentRow, seen: &PaymentSeen) -> bool {
    row.here.is_some()
        && matches!(row.state, PaymentState::Starting | PaymentState::Uncertain)
        && seen.waits_for == Some(WaitsFor::Card)
        && seen.decline.is_none()
}

/// In the payment box each card is a payment of its own, so a refused one is over.
fn is_declined_here(row: &CardPaymentRow, seen: &PaymentSeen) -> bool {
    row.here.is_some()
        && row.state.is_open()
        && row.state != PaymentState::Cancelling
        && seen.waits_for == Some(WaitsFor::Card)
        && seen.decline.is_some()
}

/// Whoever leaves while a card is asked still used up a try.
fn is_declined_while_leaving(row: &CardPaymentRow, seen: &PaymentSeen) -> bool {
    row.here.is_some()
        && row.state == PaymentState::Cancelling
        && row.failure.is_none()
        && seen.decline.is_some()
}

fn decline(
    mut row: CardPaymentRow,
    seen: &PaymentSeen,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let why = seen.decline.as_ref().map(|decline| decline.reason);
    row.failure = Some(why.map_or(PaymentFailure::Declined, why_declined));
    row.state = PaymentState::Cancelling;
    repos.card_payments().change(&row)?;
    in_box::note_decline(&row, repos, ask)?;
    // Stripe cancels it, and then the next card can be tried.
    Ok(look_once(&row, repos, ask)?)
}

fn why_declined(reason: DeclineReason) -> PaymentFailure {
    match reason {
        DeclineReason::MayPass => PaymentFailure::Declined,
        DeclineReason::Final => PaymentFailure::DeclinedForGood,
        DeclineReason::NeedsPerson => PaymentFailure::NeedsPerson,
    }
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
            // A saved card that was declined is given up then, and the decline is what counts.
            row.failure = row.failure.or(Some(why(event)));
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
/// membership stays, and is tried again if it was charged to a saved card.
pub fn ends(mut row: CardPaymentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    row.settled_at = Some(ask.now);
    repos.card_payments().change(&row)?;
    let mut order = order_of(&row, repos)?;
    if order.state != OrderState::AwaitingPayment {
        return Ok(());
    }
    if in_box::takes_another(&row, &order, repos, ask)? {
        return Ok(());
    }
    if order.through == SoldThrough::Web {
        moves(&mut order, OrderEvent::GivenUp, repos)?;
    } else if row.failure == Some(PaymentFailure::SentBack) {
        charge::ask_staff(&order, repos, ask)?;
    } else if row.card.is_some() {
        charge::failed(&row, &order, repos, ask)?;
    }
    Ok(())
}

/// We can no longer ask about it, because the account goes. If it took money after all, that shows
/// at the provider only. So a bill is not charged again before a person looked there.
pub fn let_go(mut row: CardPaymentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let was_declined = row.card.is_some() && row.state == PaymentState::NeedsClient;
    row.state = PaymentState::Failed;
    row.failure = row.failure.or(Some(PaymentFailure::NotTaken));
    let order = order_of(&row, repos)?;
    let is_open_bill =
        order.through == SoldThrough::Billing && order.state == OrderState::AwaitingPayment;
    ends(row, repos, ask)?;
    if is_open_bill && !was_declined {
        charge::ask_staff(&order, repos, ask)?;
    }
    Ok(())
}

fn order_of(row: &CardPaymentRow, repos: &dyn Repos) -> Result<OrderRow, Stop> {
    let order = repos.orders().get(&row.order)?;
    Ok(order.ok_or(ProblemCode::NotFound)?)
}

/// What credit has to pay besides the card, and whether there still is as much. The buyer may have
/// spent it on something else meanwhile.
fn paid_with_credit(
    row: &CardPaymentRow,
    order: &OrderRow,
    repos: &dyn Repos,
) -> Result<(Cents, bool), DbFault> {
    let credit = order.total.minus(row.amount);
    let credit = credit.map_err(|_| DbFault::TooLarge)?;
    let left = match &order.buyer {
        Some(buyer) => repos.credit().left(buyer, &order.merchant)?,
        None => Cents::ZERO,
    };
    Ok((credit, credit <= left))
}

/// The saved card that someone chose in the payment box.
pub fn chosen_in_box(row: &CardPaymentRow) -> Option<&Id<PaymentMethod>> {
    match row.here.as_ref().map(|here| &here.with) {
        Some(BoxCard::Saved(card)) => Some(card),
        Some(BoxCard::Typed(_)) | None => None,
    }
}

/// The money came. If what it was for can still be given, it is.
fn came(mut row: CardPaymentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let mut order = order_of(&row, repos)?;
    let lines = repos.orders().lines(&order.id)?;
    let can_give =
        check_people(&order, &lines, repos).and_then(|()| check_order(&order, &lines, repos, ask));
    let (credit, has_credit) = paid_with_credit(&row, &order, repos)?;
    let fits = match can_give {
        Ok(()) => order.state == OrderState::AwaitingPayment && has_credit,
        Err(Stop::Db(fault)) => return Err(fault.into()),
        Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => false,
    };
    if !fits {
        return send_back(row, repos, ask);
    }
    row.state = PaymentState::Succeeded;
    row.failure = None;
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
    if credit > Cents::ZERO {
        take_one((Tender::Credit, credit), &order, &books, repos, ask)?;
    }
    let is_membership = |one: &SoldLine| one.line.gives == Fulfilment::Membership;
    if let Some(card) = chosen_in_box(&row).filter(|_| lines.iter().any(is_membership)) {
        use_for_memberships(card, repos, ask)?;
    }
    if let Some(payer) = kept_for(&row, &order, &lines) {
        plan_to_read(&payer, ask.now, repos, ask)?;
    }
    Ok(())
}

/// Whose card is kept when it is filled in to pay this: a membership is charged to it later.
pub fn kept_for(row: &CardPaymentRow, order: &OrderRow, lines: &[SoldLine]) -> Option<Payer> {
    let mut lines = lines.iter().map(|one| one.line.gives);
    let is_kept = row.card.is_none()
        && chosen_in_box(row).is_none()
        && lines.any(|gives| gives == Fulfilment::Membership);
    order.buyer.clone().filter(|_| is_kept).map(|person| Payer {
        person,
        merchant: order.merchant.clone(),
    })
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
