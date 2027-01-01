//! Charges the bill of a membership to a saved card, and says when it is tried again.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::checkout::Checkout;
use openmind_contract::problem::ProblemCode;
use openmind_contract::saved_cards::PayMyBill;
use openmind_core::access::Need;
use openmind_core::business::Business;
use openmind_core::id::{Id, Merchant, PaymentMethod};
use openmind_core::membership::{
    ChargeFailure, MembershipEvent, MembershipState, Retry, RetryPolicy, after_failure,
};
use openmind_core::money::Cents;
use openmind_core::order::OrderState;
use openmind_core::payment::PaymentFailure;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::effects::{CardNews, Notice};
use openmind_ports::repos::Repos;
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::memberships::{MembershipRow, PeriodRow, PeriodState};
use openmind_ports::repos::orders::{OrderRow, SoldThrough};
use openmind_ports::repos::saved_cards::Payer;

use super::job::hold;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::card_accounts::account_of;
use crate::checkout::bill_box::{self, place_that_asks};
use crate::checkout::{With, begin, shown};
use crate::sales::seller;
use crate::saved_cards::{in_use, plan_to_read};
use crate::sign_in::tell;

/// How long the money for a period may take. After it, the passes stand still.
pub const WAITS_FOR_MONEY: SignedDuration = SignedDuration::from_hours(7 * 24);
/// Someone who can still do something about it has at least this long.
const AT_LEAST: SignedDuration = SignedDuration::from_hours(24);
/// The studio's account does not work, or the person is paying just now.
const LATER: SignedDuration = SignedDuration::from_hours(1);
/// When a try is made again that never reached the bank.
const NEXT_DAY: SignedDuration = SignedDuration::from_hours(24);
/// How long after the bill it is not the member's fault that nothing could be charged. After it, the
/// bill waits for its money like one without a card.
const NOT_THEIR_FAULT: SignedDuration = SignedDuration::from_hours(30 * 24);

/// What a bill can be charged to now.
enum Means {
    Card(Id<PaymentMethod>),
    /// They have a card, and the studio's account cannot take it. That is not their fault.
    Later,
    Nothing,
}

pub fn payer_of(row: &MembershipRow) -> Payer {
    Payer {
        person: row.payer.clone(),
        merchant: row.merchant.clone(),
    }
}

fn takes_cards(row: &MembershipRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    let account = account_of(&row.merchant, repos)?;
    Ok(account.is_some_and(|account| account.state.takes_cards()))
}

/// A membership that stands still already has nothing to lose by waiting for the account.
fn is_too_late(row: &MembershipRow, order: &OrderRow, ask: &Ask<'_>) -> bool {
    row.state != MembershipState::PastDue && after(order.created_at, NOT_THEIR_FAULT) <= ask.now
}

fn means(
    row: &MembershipRow,
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Means, DbFault> {
    let Some(card) = in_use(&payer_of(row), repos)? else {
        return Ok(Means::Nothing);
    };
    Ok(if takes_cards(row, repos)? {
        Means::Card(card.id)
    } else if is_too_late(row, order, ask) {
        Means::Nothing
    } else {
        Means::Later
    })
}

/// Until when a bill that no card can pay waits for its money. Whoever hears of it only now has the
/// whole week.
fn waits_until(period: &PeriodRow, order: &OrderRow, now: Timestamp) -> Timestamp {
    if period.tries == 0 {
        after(now, WAITS_FOR_MONEY)
    } else {
        after(order.created_at, WAITS_FOR_MONEY).max(after(now, AT_LEAST))
    }
}

/// Charges a period that is owed, or notes what it waits for. While its merchant is paused, or a
/// person has to look at the membership, it waits for that. The daily work charges it then.
pub fn charge(
    row: &MembershipRow,
    mut period: PeriodRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Some(bill) = &period.bill else {
        return Ok(());
    };
    if row.hold.is_some() || !is_live(&row.merchant, repos)? {
        period.state = PeriodState::Retrying;
        period.next_try_at = Some(ask.now);
        return Ok(repos.memberships().change_period(&period)?);
    }
    let order = repos.orders().get(&bill.order)?;
    let order = order.ok_or(ProblemCode::NotFound)?;
    let last = repos.card_payments().last_of(&order.id)?;
    let is_paying = last.as_ref().is_some_and(|last| last.state.is_open());
    let means = if is_paying {
        Means::Later
    } else {
        means(row, &order, repos, ask)?
    };
    (period.state, period.next_try_at) = match means {
        Means::Card(card) => {
            begin(
                (&order, Cents::ZERO),
                number_after(last.as_ref()),
                With::Saved(card),
                repos,
                ask,
            )?;
            (PeriodState::Retrying, None)
        }
        Means::Later => (PeriodState::Retrying, Some(after(ask.now, LATER))),
        Means::Nothing => {
            // Where no card can be taken, they pay as they always do.
            if takes_cards(row, repos)? {
                tell(&row.payer, Notice::Card(CardNews::NoCard), repos, ask)?;
            }
            let until = waits_until(&period, &order, ask.now);
            (PeriodState::Due, Some(until))
        }
    };
    Ok(repos.memberships().change_period(&period)?)
}

pub fn number_after(last: Option<&CardPaymentRow>) -> u32 {
    last.map_or(1, |last| last.attempt.saturating_add(1))
}

/// The period that an order is the bill of.
fn period_of(order: &OrderRow, repos: &dyn Repos) -> Result<Option<PeriodRow>, DbFault> {
    let lines = repos.orders().lines(&order.id)?;
    match lines.first() {
        Some(line) => repos.memberships().period_of(&line.line.id),
        None => Ok(None),
    }
}

/// The membership that an order is a bill of.
pub fn membership_of(
    order: &OrderRow,
    repos: &dyn Repos,
) -> Result<Option<MembershipRow>, DbFault> {
    match period_of(order, repos)? {
        Some(period) => repos.memberships().get(&period.membership),
        None => Ok(None),
    }
}

/// A no of the bank, and what the person hears of it. Anything else never came to the bank.
fn decline(failure: Option<PaymentFailure>) -> Option<(ChargeFailure, CardNews)> {
    match failure? {
        PaymentFailure::Declined => Some((ChargeFailure::MayPass, CardNews::Declined)),
        PaymentFailure::DeclinedForGood => Some((ChargeFailure::Final, CardNews::DeclinedForGood)),
        PaymentFailure::NeedsPerson => Some((ChargeFailure::MayPass, CardNews::BankAsks)),
        PaymentFailure::NotTaken
        | PaymentFailure::GivenUp
        | PaymentFailure::SentBack
        | PaymentFailure::ReaderOff
        | PaymentFailure::ReaderBusy
        | PaymentFailure::NotKnown => None,
    }
}

/// No money came from a try, and none can come from it any more.
pub fn failed(
    payment: &CardPaymentRow,
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let period = period_of(order, repos)?;
    let Some(mut period) = period.filter(|period| period.state == PeriodState::Retrying) else {
        return Ok(());
    };
    let row = repos.memberships().get(&period.membership)?;
    let row = row.ok_or(ProblemCode::NotFound)?;
    let decline = decline(payment.failure);
    if decline.is_some() {
        period.tries = period.tries.saturating_add(1);
    } else {
        // Perhaps Stripe no longer has the card.
        plan_to_read(&payer_of(&row), ask.now, repos, ask)?;
    }
    if has_another(payment, &row, repos)? {
        return charge(&row, period, repos, ask);
    }
    if let Some(decline) = decline {
        return declined(&row, period, (decline, payment.created_at), repos, ask);
    }
    (period.state, period.next_try_at) = if is_too_late(&row, order, ask) {
        let until = waits_until(&period, order, ask.now);
        (PeriodState::Due, Some(until))
    } else {
        (PeriodState::Retrying, Some(after(ask.now, NEXT_DAY)))
    };
    Ok(repos.memberships().change_period(&period)?)
}

/// Whether they chose another card while this try came to its end.
fn has_another(
    payment: &CardPaymentRow,
    row: &MembershipRow,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    let card = in_use(&payer_of(row), repos)?;
    Ok(card.is_some_and(|card| Some(&card.id) != payment.card.as_ref()))
}

/// Notes when it is tried again, and tells the person.
fn declined(
    row: &MembershipRow,
    mut period: PeriodRow,
    ((failure, news), tried_at): ((ChargeFailure, CardNews), Timestamp),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let policy = RetryPolicy::default();
    let after_this = |failure| after_failure(&policy, failure, tried_at, period.tries);
    let is_last = after_this(ChargeFailure::MayPass) == Retry::GiveUp;
    (period.state, period.next_try_at) = match after_this(failure) {
        Retry::At(at) => (PeriodState::Retrying, Some(at.max(after(ask.now, LATER)))),
        Retry::GiveUp if is_last => (PeriodState::Due, Some(ask.now)),
        Retry::GiveUp => {
            // Perhaps we hear of it days later.
            let until = after(tried_at, WAITS_FOR_MONEY).max(after(ask.now, AT_LEAST));
            (PeriodState::Due, Some(until))
        }
    };
    repos.memberships().change_period(&period)?;
    // The letter that it stands still, or has ended, comes right after the last try.
    if is_last && row.state.next(MembershipEvent::TriesUsedUp).is_ok() {
        return Ok(());
    }
    let news = if is_last && news == CardNews::Declined {
        CardNews::DeclinedTooOften
    } else {
        news
    };
    Ok(tell(&row.payer, Notice::Card(news), repos, ask)?)
}

/// It may have been paid without our knowing, or could not be given what was paid for it. A person
/// looks at it, and until then nothing is charged.
pub fn ask_staff(order: &OrderRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let Some(mut period) = period_of(order, repos)? else {
        return Ok(());
    };
    if period.state == PeriodState::Retrying {
        period.state = PeriodState::Due;
    }
    period.next_try_at = None;
    repos.memberships().change_period(&period)?;
    hold(&period.membership, repos, ask)?;
    Ok(())
}

/// Whether [`ask_staff`] was called for this bill, and nobody said yet that billing goes on.
pub fn waits_for_staff(order: &OrderRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    let Some(period) = period_of(order, repos)? else {
        return Ok(false);
    };
    let last = repos.card_payments().last_of(&order.id)?;
    let is_open = last.is_some_and(|last| last.state.is_open());
    let row = repos.memberships().get(&period.membership)?;
    let is_held = row.is_some_and(|row| row.hold.is_some());
    Ok(is_held && !is_open && period.next_try_at.is_none())
}

/// Whether this bill is still owed. A restore can leave one open whose period was paid after the copy
/// was made.
pub fn is_owed(order: &OrderRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    if order.state != OrderState::AwaitingPayment {
        return Ok(false);
    }
    let period = period_of(order, repos)?;
    let state = period.map(|period| period.state);
    Ok(!matches!(
        state,
        Some(PeriodState::Paid | PeriodState::Waived)
    ))
}

fn is_live(merchant: &Id<Merchant>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let mut merchants = repos.books().merchants()?.into_iter();
    let merchant = merchants.find(|one| one.id == *merchant);
    let live = merchant.and_then(|one| one.live(Some(Business::Classes)));
    Ok(live.is_some())
}

/// Whether a card failed to pay this, and `card` was not the last one that did. While a person looks
/// at the membership, only a no of the bank is sure enough: anything else may have been paid.
fn failed_with_another(
    row: &MembershipRow,
    period: &PeriodRow,
    card: &Id<PaymentMethod>,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    let Some(bill) = &period.bill else {
        return Ok(false);
    };
    let Some(last) = repos.card_payments().last_of(&bill.order)? else {
        return Ok(false);
    };
    let was_declined = decline(last.failure).is_some();
    let is_same = last.card.as_ref() == Some(card) && was_declined;
    let is_sure = was_declined || row.hold.is_none();
    Ok(is_sure && !is_same && (last.card.is_some() || period.tries > 0))
}

/// What is still to be paid with a card, also after it was given up. Who left is not charged again
/// for what was given up.
fn is_chargeable(row: &MembershipRow, period: &PeriodRow) -> bool {
    match period.state {
        PeriodState::Due | PeriodState::Retrying => period.next_try_at.is_some(),
        PeriodState::Uncollected => row.state != MembershipState::Ended,
        PeriodState::Paid | PeriodState::Waived => false,
    }
}

/// Another card is in use. What failed with the one before is charged to it, and what was never
/// charged to a card waits as it did.
pub fn with_new_card(payer: &Payer, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let Some(card) = in_use(payer, repos)? else {
        return Ok(());
    };
    for row in repos.memberships().of(&payer.person)? {
        if payer_of(&row) != *payer {
            continue;
        }
        for period in repos.memberships().periods(&row.id)? {
            if is_chargeable(&row, &period) && failed_with_another(&row, &period, &card.id, repos)?
            {
                charge(&row, period, repos, ask)?;
            }
        }
    }
    Ok(())
}

impl Command for PayMyBill {
    type Done = Checkout;
    const FACTS: Facts = Facts {
        name: "pay_my_bill",
        path: "/api/v1/me/memberships/pay",
        title: "Pay a bill",
        description: "Begins to pay a bill of the caller by card, for a private session, a class or a fee, or for a period of a membership. Go on with it as with a checkout: on our own page in the card form, and on a website in the payment box. That is open for half an hour, and the bill is still owed after it. For a membership the page must say that the card is kept, and that the membership is charged to it from now on.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::Own;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        crate::checkout::of_buyer(&self.order_id, &[SoldThrough::Billing], repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Checkout, Stop> {
        ask.check_may_pay_here()?;
        let place = place_that_asks(ask);
        if ask.is_from_elsewhere() && place.is_none() {
            return Err(ask.on_our_pages("/account"));
        }
        let caller = ask.person()?;
        let order = repos.orders().get(&self.order_id)?;
        let order = order.filter(|order| {
            order.buyer.as_ref() == Some(caller) && order.through == SoldThrough::Billing
        });
        let order = order.ok_or(ProblemCode::NotFound)?;
        if !is_owed(&order, repos)? {
            return Err(ProblemCode::NotOpen.into());
        }
        let (seller, _) = seller(&order.merchant, repos)?;
        let account = account_of(&seller.id, repos)?;
        if !account.is_some_and(|account| account.state.takes_cards()) {
            return Err(ProblemCode::NoCards.into());
        }
        if waits_for_staff(&order, repos)? {
            return Err(ProblemCode::WrongMoment.into());
        }
        let last = repos.card_payments().last_of(&order.id)?;
        // The saved card, or one at the desk, may still take the money.
        let is_charged = |last: &CardPaymentRow| {
            last.state.is_open() && (last.card.is_some() || last.reader.is_some())
        };
        if last.as_ref().is_some_and(is_charged) {
            return Err(ProblemCode::WrongMoment.into());
        }
        match place {
            Some(place) => bill_box::open(&order, (last, place), repos, ask)?,
            None => bill_box::pay_on_our_page(&order, last, repos, ask)?,
        }
        shown(&order.id, repos, ask)
    }
}
