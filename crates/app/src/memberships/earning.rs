//! What a membership earns: a share of its price for each day the member could use it.

use std::collections::BTreeMap;

use jiff::civil::Date;
use openmind_core::books::{SoldAs, SourceKind, earned};
use openmind_core::id::{Id, JournalEntry, Studio};
use openmind_core::membership::{after_freeze, days_of_use, earned_before};
use openmind_core::money::Cents;
use openmind_ports::database::DbFault;
use openmind_ports::repos::memberships::{FreezeRow, MembershipRow, PeriodRow};

use super::Work;
use crate::books::{Happened, sums, write_on};
use crate::sales::source;

/// Writes income of memberships on a day, or takes some back when it is below zero.
pub fn write_down(
    amount: Cents,
    studio: &Id<Studio>,
    day: Date,
    work: &Work<'_>,
) -> Result<(), DbFault> {
    let Work {
        books, repos, ask, ..
    } = *work;
    // What was written for which period stands with the period. So each entry is one of its own.
    let own: Id<JournalEntry> = ask.new_id()?;
    let what = Happened {
        merchant: books,
        studio: Some(studio),
        at: ask.now,
        source: source(SourceKind::BillingPeriod, own.as_str()),
    };
    write_on(
        repos,
        ask,
        &what,
        day,
        sums(earned(SoldAs::Memberships, amount))?,
    )
}

/// How much of a period is earned by the days before today.
fn earned_of(row: &MembershipRow, period: &PeriodRow, freezes: &[FreezeRow], today: Date) -> Cents {
    // At most one freeze begins in a period.
    let mut freezes = freezes.iter().map(|freeze| freeze.days);
    let freeze =
        freezes.find(|freeze| period.days.from <= freeze.from && freeze.from < period.days.until);
    let made_up = freeze
        .and_then(|freeze| after_freeze(row.agreement.terms.every, period.days, freeze).made_up);
    let days = days_of_use(period.days, freeze, made_up);
    earned_before(period.amount, &days, today)
}

/// Brings the books to what is earned until today, for so many periods. Answers whether there may
/// be more.
pub fn earn(work: &Work<'_>, most: u32) -> Result<bool, DbFault> {
    let Work {
        books, repos, ask, ..
    } = *work;
    let today = books.zone().day(ask.now);
    let memberships = repos.memberships();
    let periods = memberships.unearned(books.id(), today, most)?;
    let is_full = u32::try_from(periods.len()).is_ok_and(|found| found >= most);
    let mut by_studio: BTreeMap<Id<Studio>, Cents> = BTreeMap::new();
    for mut period in periods {
        let Some(row) = memberships.get(&period.membership)? else {
            continue;
        };
        let freezes = memberships.freezes(&row.id)?;
        let earned = earned_of(&row, &period, &freezes, today);
        let more = earned.minus(period.earned).map_err(|_| DbFault::TooLarge)?;
        let sum = by_studio.entry(row.studio).or_default();
        *sum = sum.plus(more).map_err(|_| DbFault::TooLarge)?;
        period.earned = earned;
        period.earned_until = Some(today);
        memberships.change_period(&period)?;
    }
    // Today is not over, so the last day that earned something is the one before.
    let day = today.yesterday().unwrap_or(today);
    for (studio, amount) in &by_studio {
        write_down(*amount, studio, day, work)?;
    }
    Ok(is_full)
}

/// The member gets no more of it, so the rest is income now.
pub fn earn_rest(
    row: &MembershipRow,
    mut period: PeriodRow,
    work: &Work<'_>,
) -> Result<(), DbFault> {
    let Work {
        books, repos, ask, ..
    } = *work;
    let rest = period.amount.minus(period.earned);
    let rest = rest.map_err(|_| DbFault::TooLarge)?;
    write_down(rest, &row.studio, books.zone().day(ask.now), work)?;
    period.earned = period.amount;
    repos.memberships().change_period(&period)
}
