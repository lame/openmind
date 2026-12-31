//! Memberships: which days a period has, when it is billed, what happens when a charge fails, and
//! how its price is earned day by day.
//!
//! We keep this calendar ourselves. The payment provider only charges.

use std::cmp::Ordering;
use std::num::NonZeroU8;

use jiff::civil::Date;
use jiff::{SignedDuration, Span, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::money::{AmountError, Cents};
use crate::order::NotAllowed;
use crate::pass::UsesLeft;
use crate::product::{BillingInterval, FreezePolicy, MembershipTerms};
use crate::sign_in::after;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MembershipState {
    /// Waits for the first payment.
    Pending,
    Active,
    Frozen,
    /// Every try to charge failed.
    PastDue,
    /// Cancelled, and good until its last day.
    Ending,
    Ended,
}

impl MembershipState {
    /// Whether a member has what it gives. One that is frozen, or that nobody paid, stands still.
    pub fn gives(self) -> bool {
        matches!(self, Self::Active | Self::Ending)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MembershipEvent {
    /// The first payment came, or a debt was paid.
    Paid,
    TriesUsedUp,
    Frozen,
    Unfrozen,
    Cancelled,
    /// The member stays after all.
    CancelTakenBack,
    /// Its last day is over, or the studio ended it.
    Over,
}

impl MembershipState {
    pub fn next(self, event: MembershipEvent) -> Result<Self, NotAllowed> {
        use MembershipEvent as E;
        match (self, event) {
            (Self::Pending | Self::PastDue | Self::Active, E::Paid)
            | (Self::Frozen, E::Unfrozen)
            | (Self::Ending, E::CancelTakenBack) => Ok(Self::Active),
            (Self::Active, E::Frozen) => Ok(Self::Frozen),
            (Self::Active, E::TriesUsedUp) => Ok(Self::PastDue),
            (Self::Active | Self::Frozen, E::Cancelled) | (Self::Ending, E::Paid) => {
                Ok(Self::Ending)
            }
            // Nothing is paid ahead, so there are no days to wait for.
            (Self::Pending | Self::PastDue, E::Cancelled)
            | (Self::Pending | Self::Ending, E::TriesUsedUp)
            | (Self::Pending | Self::PastDue | Self::Ending | Self::Active, E::Over) => {
                Ok(Self::Ended)
            }
            _ => Err(NotAllowed),
        }
    }
}

/// What a member agreed to on the day they joined. It stays, also when the product changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agreement {
    pub terms: MembershipTerms,
    /// For each period after the first, before tax that is added.
    pub price: Cents,
}

/// Days from one up to, and without, another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Days {
    pub from: Date,
    pub until: Date,
}

impl Days {
    pub fn count(self) -> u32 {
        days_between(self.from, self.until)
    }

    #[must_use]
    pub fn overlap(self, other: Self) -> Self {
        let from = other.from.clamp(self.from, self.until);
        let until = self.until.min(other.until).max(from);
        Self { from, until }
    }
}

/// Zero when `until` is not after `from`.
fn days_between(from: Date, until: Date) -> u32 {
    let hours = from.duration_until(until).as_hours();
    hours
        .checked_div(24)
        .and_then(|days| u32::try_from(days).ok())
        .unwrap_or(0)
}

fn plus_days(day: Date, count: u32) -> Date {
    day.saturating_add(Span::new().days(count))
}

/// When a membership is billed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rhythm {
    pub every: BillingInterval,
    /// The day of the month, from 1 to 31. The 31st is the last day in a short month, and the 31st
    /// again after it. Weeks have no use for it.
    pub anchor: NonZeroU8,
}

impl Rhythm {
    /// The rhythm of a membership whose periods start on this day.
    pub fn from_day(every: BillingInterval, day: Date) -> Self {
        let anchor = u8::try_from(day.day())
            .ok()
            .and_then(NonZeroU8::new)
            .unwrap_or(NonZeroU8::MIN);
        Self { every, anchor }
    }

    /// The period that starts on `from`. When that is not a billing day, such as after an import,
    /// it is short and ends on the next billing day.
    pub fn period(self, from: Date) -> Days {
        let months = match self.every {
            BillingInterval::Weeks(weeks) => {
                let until = from.saturating_add(Span::new().weeks(weeks.get()));
                return Days { from, until };
            }
            BillingInterval::Months(months) => u16::from(months.get()),
            BillingInterval::Years(years) => u16::from(years.get()).saturating_mul(12),
        };
        let this_month = self.billing_day(from);
        let until = match from.cmp(&this_month) {
            Ordering::Less => this_month,
            Ordering::Equal => self.billing_day(months_later(from, months)),
            Ordering::Greater => self.billing_day(months_later(from, 1)),
        };
        Days { from, until }
    }

    /// The period that ends on `until`, which is a billing day.
    pub fn before(self, until: Date) -> Days {
        let months = match self.every {
            BillingInterval::Weeks(weeks) => {
                let from = until.saturating_sub(Span::new().weeks(weeks.get()));
                return Days { from, until };
            }
            BillingInterval::Months(months) => u16::from(months.get()),
            BillingInterval::Years(years) => u16::from(years.get()).saturating_mul(12),
        };
        let month = until
            .first_of_month()
            .saturating_sub(Span::new().months(months));
        Days {
            from: self.billing_day(month),
            until,
        }
    }

    /// The billing day in the month of `day`.
    fn billing_day(self, day: Date) -> Date {
        let anchor = i8::try_from(self.anchor.get()).unwrap_or(i8::MAX);
        let last = day.last_of_month();
        last.with()
            .day(anchor.min(last.day()))
            .build()
            .unwrap_or(last)
    }
}

/// The first of the month that is so many months later.
fn months_later(day: Date, months: u16) -> Date {
    day.first_of_month()
        .saturating_add(Span::new().months(months))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillingFacts {
    pub state: MembershipState,
    pub rhythm: Rhythm,
    /// The first day that no period covers yet.
    pub next_bill_on: Date,
    /// The first day without the membership, once it was cancelled.
    pub end_on: Option<Date>,
    /// For an imported one: periods that start before this were billed by the old system.
    pub not_before: Option<Date>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BillingStep {
    /// Nothing is due today.
    Wait,
    Bill(Days),
    /// Write the period down at no charge: the old system billed it.
    BilledBefore(Days),
    /// Its last day is over already, because billing stood still. A person decides whether it is
    /// charged, so nobody finds three months on one card statement.
    AskFirst(Days),
    End,
}

/// What to do for one membership today, by the merchant's calendar. The job asks again after each
/// period it wrote.
pub fn billing_step(facts: &BillingFacts, today: Date) -> BillingStep {
    match facts.state {
        MembershipState::Active | MembershipState::Ending => {}
        MembershipState::Pending
        | MembershipState::Frozen
        | MembershipState::PastDue
        | MembershipState::Ended => return BillingStep::Wait,
    }
    if facts.end_on.is_some_and(|end| end <= today) {
        return BillingStep::End;
    }
    let covered = facts.end_on.is_some_and(|end| end <= facts.next_bill_on);
    if covered || facts.next_bill_on > today {
        return BillingStep::Wait;
    }
    let period = facts.rhythm.period(facts.next_bill_on);
    if facts.not_before.is_some_and(|first| period.from < first) {
        BillingStep::BilledBefore(period)
    } else if period.until <= today {
        BillingStep::AskFirst(period)
    } else {
        BillingStep::Bill(period)
    }
}

/// The first day without a membership that is cancelled now: the end of what is paid, or of the
/// first period that reaches the end of what the member agreed to.
pub fn end_after_cancel(rhythm: Rhythm, next_bill_on: Date, committed_until: Option<Date>) -> Date {
    let mut end = next_bill_on;
    while committed_until.is_some_and(|committed| end < committed) {
        let period = rhythm.period(end);
        if period.until <= end {
            break;
        }
        end = period.until;
    }
    end
}

/// When a failed charge is tried again: the hours from one try to the next. They count from the last
/// try and not from the first, so that a delay never brings two tries close together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RetryPolicy {
    pub hours_between: Vec<u16>,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            hours_between: vec![24, 48, 48, 48],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChargeFailure {
    /// It may work another day, such as when there was too little money.
    MayPass,
    /// It never will, such as for a stolen card.
    Final,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retry {
    At(Timestamp),
    GiveUp,
}

/// What follows after a try failed. `tries` counts it too. The caller makes sure that it is final
/// at the provider first, so that two tries can never both take money.
pub fn after_failure(
    policy: &RetryPolicy,
    failure: ChargeFailure,
    this_try: Timestamp,
    tries: u32,
) -> Retry {
    let hours = match failure {
        ChargeFailure::Final => None,
        ChargeFailure::MayPass => usize::try_from(tries)
            .ok()
            .and_then(|tries| tries.checked_sub(1))
            .and_then(|place| policy.hours_between.get(place)),
    };
    hours.map_or(Retry::GiveUp, |hours| {
        Retry::At(after(
            this_try,
            SignedDuration::from_hours(i64::from(*hours)),
        ))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FreezeProblem {
    NotOffered,
    /// It would start in the past, or have no days.
    WrongDays,
    TooLong {
        days_left: u32,
    },
}

/// Whether a member may freeze these days. `used` counts frozen days of the last year.
pub fn check_freeze(
    policy: FreezePolicy,
    used: u32,
    freeze: Days,
    today: Date,
) -> Result<(), FreezeProblem> {
    let FreezePolicy::DaysInAYear(most) = policy else {
        return Err(FreezeProblem::NotOffered);
    };
    if freeze.from < today || freeze.count() == 0 {
        return Err(FreezeProblem::WrongDays);
    }
    let days_left = u32::from(most.get()).saturating_sub(used);
    if freeze.count() > days_left {
        return Err(FreezeProblem::TooLong { days_left });
    }
    Ok(())
}

/// How a membership goes on after a freeze.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AfterFreeze {
    /// The paid days that the freeze took, given back as a period of nothing. The paid period
    /// itself never changes.
    pub made_up: Option<Days>,
    /// Billing starts again here, and this is the new billing day.
    pub rhythm: Rhythm,
    pub next_bill_on: Date,
}

/// `paid` is the last period that is paid for.
pub fn after_freeze(every: BillingInterval, paid: Days, freeze: Days) -> AfterFreeze {
    let lost = paid.overlap(freeze).count();
    let from = paid.until.max(freeze.until);
    let next_bill_on = plus_days(from, lost);
    AfterFreeze {
        made_up: (lost > 0).then_some(Days {
            from,
            until: next_bill_on,
        }),
        rhythm: Rhythm::from_day(every, next_bill_on),
        next_bill_on,
    }
}

/// The days on which one paid period is used, in order: all of its own, or, with a freeze, those
/// before it, those after it and those made up.
pub fn days_of_use(paid: Days, freeze: Option<Days>, made_up: Option<Days>) -> Vec<Days> {
    let own = match freeze {
        None => vec![paid],
        Some(freeze) => {
            let taken = paid.overlap(freeze);
            let before = Days {
                from: paid.from,
                until: taken.from,
            };
            let later = Days {
                from: taken.until,
                until: paid.until,
            };
            vec![before, later]
        }
    };
    let days = own.into_iter().chain(made_up);
    days.filter(|days| days.count() > 0).collect()
}

/// How much of a period's price is earned when the days before `today` have passed. The job writes
/// the difference to what it wrote before, so a day it missed is made good.
pub fn earned_before(price: Cents, days: &[Days], today: Date) -> Cents {
    let total: u64 = days.iter().map(|days| u64::from(days.count())).sum();
    let passed: u64 = days
        .iter()
        .map(|days| u64::from(days_between(days.from, days.until.min(today))))
        .sum();
    price.portion(passed, total)
}

/// Unused visits that move on to the next period.
pub fn rolled_over(terms: &MembershipTerms, left: UsesLeft) -> u32 {
    let most = terms.rollover.map_or(0, |most| u32::from(most.get()));
    match left {
        UsesLeft::Unlimited => 0,
        UsesLeft::Count(left) => left.min(most),
    }
}

/// What a job must still write, so that `earned` in all is in the books.
pub fn still_to_earn(earned: Cents, written: Cents) -> Result<Cents, AmountError> {
    earned.minus(written)
}

#[cfg(test)]
mod tests;
