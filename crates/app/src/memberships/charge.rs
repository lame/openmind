//! Charges the bill of a membership to a saved card, and says when it is tried again.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::checkout::Checkout;
use openmind_contract::problem::ProblemCode;
use openmind_contract::saved_cards::PayMyBill;
use openmind_core::access::Need;
use openmind_core::id::{Id, PaymentMethod};
use openmind_core::membership::{ChargeFailure, Retry, RetryPolicy, after_failure};
use openmind_core::merchant::LiveMerchant;
use openmind_core::order::OrderState;
use openmind_core::payment::PaymentFailure;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{CardNews, Notice};
use openmind_ports::repos::Repos;
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::memberships::{MembershipRow, PeriodRow, PeriodState};
use openmind_ports::repos::orders::{OrderRow, SoldThrough};
use openmind_ports::repos::saved_cards::Payer;

use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Stop};
use crate::card_accounts::account_of;
use crate::checkout::{begin, shown};
use crate::sales::seller;
use crate::saved_cards::in_use;
use crate::sign_in::tell;

/// How long the money for a period may take. After it, the passes stand still.
const WAITS_FOR_MONEY: SignedDuration = SignedDuration::from_hours(7 * 24);
/// Someone who can still do something about it has at least this long.
const AT_LEAST: SignedDuration = SignedDuration::from_hours(24);
/// The studio's account does not work, or the person is paying just now.
const LATER: SignedDuration = SignedDuration::from_hours(1);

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

fn means(row: &MembershipRow, repos: &dyn Repos) -> Result<Means, DbFault> {
    let account = account_of(&row.merchant, repos)?;
    let card = in_use(&payer_of(row), repos)?;
    Ok(match account.zip(card) {
        Some((account, card)) if account.state.takes_cards() => Means::Card(card.id),
        Some(_) => Means::Later,
        None => Means::Nothing,
    })
}

/// Until when it may still be paid in another way, such as at the desk.
fn waits_until(since: Timestamp, least: SignedDuration, now: Timestamp) -> Timestamp {
    after(since, WAITS_FOR_MONEY).max(after(now, least))
}

/// Charges a period that is owed, or notes what it waits for.
pub fn charge(
    row: &MembershipRow,
    mut period: PeriodRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Some(bill) = &period.bill else {
        return Ok(());
    };
    let order = repos.orders().get(&bill.order)?;
    let order = order.ok_or(ProblemCode::NotFound)?;
    let last = repos.card_payments().last_of(&order.id)?;
    let is_paying = last.as_ref().is_some_and(|last| last.state.is_open());
    let means = if is_paying {
        Means::Later
    } else {
        means(row, repos)?
    };
    (period.state, period.next_try_at) = match means {
        Means::Card(card) => {
            begin(&order, number_after(last.as_ref()), Some(card), repos, ask)?;
            period.tries = period.tries.saturating_add(1);
            (PeriodState::Retrying, None)
        }
        Means::Later => (PeriodState::Retrying, Some(after(ask.now, LATER))),
        Means::Nothing => {
            let until = waits_until(order.created_at, AT_LEAST, ask.now);
            (PeriodState::Due, Some(until))
        }
    };
    Ok(repos.memberships().change_period(&period)?)
}

fn number_after(last: Option<&CardPaymentRow>) -> u32 {
    last.map_or(1, |last| last.attempt.saturating_add(1))
}

/// No money came from a try, and none can come from it any more.
pub fn failed(
    payment: &CardPaymentRow,
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let lines = repos.orders().lines(&order.id)?;
    let line = lines.first().ok_or(ProblemCode::NotFound)?;
    let period = repos.memberships().period_of(&line.line.id)?;
    let Some(mut period) = period.filter(|period| period.state == PeriodState::Retrying) else {
        return Ok(());
    };
    let failure = match payment.failure {
        Some(PaymentFailure::DeclinedForGood) => ChargeFailure::Final,
        Some(_) | None => ChargeFailure::MayPass,
    };
    // Not from the bill on: the studio's account may not have worked for days.
    let first = repos.card_payments().first_charged(&order.id)?;
    let first = first.unwrap_or(payment.created_at);
    let next = after_failure(&RetryPolicy::default(), failure, first, period.tries);
    (period.state, period.next_try_at) = match next {
        Retry::At(at) => (PeriodState::Retrying, Some(at.max(after(ask.now, LATER)))),
        Retry::GiveUp => {
            let until = waits_until(first, SignedDuration::ZERO, ask.now);
            (PeriodState::Due, Some(until))
        }
    };
    repos.memberships().change_period(&period)?;
    if let (Some(news), Some(payer)) = (payment.failure.and_then(news_of), &order.buyer) {
        tell(payer, Notice::Card(news), repos, ask)?;
    }
    Ok(())
}

/// What the person can do something about.
fn news_of(failure: PaymentFailure) -> Option<CardNews> {
    match failure {
        PaymentFailure::Declined => Some(CardNews::Declined),
        PaymentFailure::DeclinedForGood => Some(CardNews::DeclinedForGood),
        PaymentFailure::NeedsPerson => Some(CardNews::BankAsks),
        PaymentFailure::NotTaken | PaymentFailure::GivenUp | PaymentFailure::SentBack => None,
    }
}

/// Someone saved another card. What failed with the one before is charged to it, and what was never
/// charged to a card waits as it did.
pub fn with_new_card(payer: &Payer, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let mut merchants = repos.books().merchants()?.into_iter();
    let merchant = merchants.find(|one| one.id == payer.merchant);
    let live = merchant.and_then(|one| LiveMerchant::check(one.id, one.zone, one.state));
    if live.is_none() {
        return Ok(());
    }
    for row in repos.memberships().of(&payer.person)? {
        if payer_of(&row) != *payer {
            continue;
        }
        for period in repos.memberships().periods(&row.id)? {
            let is_owed = matches!(period.state, PeriodState::Due | PeriodState::Retrying);
            if is_owed && period.tries > 0 && period.next_try_at.is_some() {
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
        title: "Pay a bill of a membership",
        description: "Begins to pay what the caller owes for a period of a membership, by card. Go on with it as with a checkout. The page must say that the card is kept, and that the membership is charged to it from now on.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Checkout, Stop> {
        let caller = ask.person()?;
        let order = repos.orders().get(&self.order_id)?;
        let order = order.filter(|order| {
            order.buyer.as_ref() == Some(caller) && order.through == SoldThrough::Billing
        });
        let order = order.ok_or(ProblemCode::NotFound)?;
        if order.state != OrderState::AwaitingPayment {
            return Err(ProblemCode::NotOpen.into());
        }
        let (seller, _) = seller(&order.merchant, repos)?;
        let account = account_of(&seller.id, repos)?;
        if !account.is_some_and(|account| account.state.takes_cards()) {
            return Err(ProblemCode::NoCards.into());
        }
        let last = repos.card_payments().last_of(&order.id)?;
        match &last {
            // The saved card may still take the money.
            Some(last) if last.state.is_open() && last.card.is_some() => {
                return Err(ProblemCode::WrongMoment.into());
            }
            Some(last) if last.state.is_open() => {}
            Some(_) | None => {
                begin(&order, number_after(last.as_ref()), None, repos, ask)?;
            }
        }
        shown(&order.id, repos)
    }
}
