//! The daily work on memberships: billing, breaks that begin or end, and money that never came.

use jiff::SignedDuration;
use openmind_core::membership::{
    BillingFacts, BillingStep, Days, MembershipEvent, MembershipState, billing_step,
};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_core::pass::PassState;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::memberships::{
    BillingHold, FreezeState, MembershipRow, PeriodRow, PeriodState,
};
use openmind_ports::repos::{MembershipChange, Repos};

use super::leave::{Held, end_now};
use super::period::{bill, last_period, note, period, rhythm, save, set_passes};
use super::{Work, earning, freeze};
use crate::action::{Ask, Stop};
use crate::sales::seller;

/// A break can end, a period begin and the membership end on one day.
const MOST_STEPS: u32 = 5;
const A_DAY: SignedDuration = SignedDuration::from_hours(24);

/// Does what is due, for so many memberships of each merchant. Answers whether there may be more.
/// Only a live merchant bills.
pub fn bill_all(most: u32, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, Stop> {
    let mut is_full = false;
    let full = |found: usize| u32::try_from(found).is_ok_and(|found| found >= most);
    for merchant in repos.books().merchants()? {
        let Ok((merchant, live)) = seller(&merchant.id, repos) else {
            continue;
        };
        let books = KeepsBooks::from(&live);
        let work = Work {
            seller: &merchant,
            books: &books,
            repos,
            ask,
        };
        let today = books.zone().day(ask.now);
        let due = repos.memberships().due(live.id(), today, most)?;
        for id in &due {
            if let Some(mut row) = repos.memberships().get(id)? {
                bring_to_today(&mut row, &work)?;
            }
        }
        let unpaid = repos.memberships().unpaid(live.id(), ask.now, most)?;
        is_full |= full(due.len()) || full(unpaid.len());
        for period in unpaid {
            never_came(period, &work)?;
        }
    }
    Ok(is_full)
}

/// Writes what was earned, also of a merchant that is paused.
pub fn earn_all(most: u32, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let mut is_full = false;
    for merchant in repos.books().merchants()? {
        let books = KeepsBooks::check(merchant.id.clone(), merchant.zone.clone(), merchant.state);
        let Some(books) = books else {
            continue;
        };
        let work = Work {
            seller: &merchant,
            books: &books,
            repos,
            ask,
        };
        is_full |= earning::earn(&work, most)?;
    }
    Ok(is_full)
}

pub fn bring_to_today(row: &mut MembershipRow, work: &Work<'_>) -> Result<(), Stop> {
    for _ in 0..MOST_STEPS {
        if !move_freeze(row, work)? && !one_step(row, work)? {
            break;
        }
    }
    Ok(())
}

/// Begins or ends a break whose day has come. `false`: none has.
fn move_freeze(row: &mut MembershipRow, work: &Work<'_>) -> Result<bool, Stop> {
    let today = work.books.zone().day(work.ask.now);
    let Some(open) = freeze::open_one(row, work.repos)? else {
        return Ok(false);
    };
    let days = open.days;
    match open.state {
        FreezeState::Planned if days.from <= today => {
            if row.state == MembershipState::Active {
                freeze::begin(row, open, work)?;
            } else {
                work.repos.memberships().drop_freeze(&row.id, days.from)?;
            }
        }
        FreezeState::Running if days.until <= today => {
            freeze::finish(row, open, days.until, work)?;
        }
        FreezeState::Planned | FreezeState::Running | FreezeState::Over => return Ok(false),
    }
    Ok(true)
}

/// `false`: there is nothing more to do today.
fn one_step(row: &mut MembershipRow, work: &Work<'_>) -> Result<bool, Stop> {
    let Work {
        books, repos, ask, ..
    } = *work;
    let facts = BillingFacts {
        state: row.state,
        rhythm: rhythm(row),
        next_bill_on: row.next_bill_on,
        end_on: row.end_on,
        not_before: row.not_before,
    };
    let step = billing_step(&facts, books.zone().day(ask.now));
    if row.hold.is_some() && step != BillingStep::End {
        return Ok(false);
    }
    match step {
        BillingStep::Wait => return Ok(false),
        BillingStep::Bill(days) => bill(row, days, work)?,
        BillingStep::BilledBefore(days) => pass_over(row, days, PeriodState::Paid, repos)?,
        BillingStep::AskFirst(_) => {
            row.hold = Some(BillingHold::Staff);
            save(row, repos)?;
            note(row, MembershipChange::Held, repos, ask)?;
            return Ok(false);
        }
        BillingStep::End => end_now(row, row.end_on, Held::Ignore, work)?,
    }
    Ok(true)
}

/// Writes a period down that nobody is charged for here.
fn pass_over(
    row: &mut MembershipRow,
    days: Days,
    state: PeriodState,
    repos: &dyn Repos,
) -> Result<(), Stop> {
    let number = last_period(row, repos)?.map_or(1, |last| last.number.saturating_add(1));
    repos.memberships().add_period(&PeriodRow {
        state,
        ..period(row, number, days, Cents::ZERO)
    })?;
    row.next_bill_on = days.until;
    save(row, repos)
}

/// A person looked at it: what is over is not charged, and billing goes on with today.
pub fn go_on(row: &mut MembershipRow, work: &Work<'_>) -> Result<(), Stop> {
    let today = work.books.zone().day(work.ask.now);
    row.hold = None;
    save(row, work.repos)?;
    loop {
        let days = rhythm(row).period(row.next_bill_on);
        if days.until > today || days.count() == 0 {
            break;
        }
        pass_over(row, days, PeriodState::Waived, work.repos)?;
    }
    bring_to_today(row, work)
}

/// The time to pay for a period is over.
fn never_came(mut period: PeriodRow, work: &Work<'_>) -> Result<(), Stop> {
    let Work { repos, ask, .. } = *work;
    let Some(mut row) = repos.memberships().get(&period.membership)? else {
        return Ok(());
    };
    match row.state.next(MembershipEvent::TriesUsedUp) {
        Ok(MembershipState::Ended) => return end_now(&mut row, None, Held::Ignore, work),
        Ok(next) => {
            row.state = next;
            save(&mut row, repos)?;
            set_passes(&row, PassState::Active, PassState::Paused, repos)?;
            note(&row, MembershipChange::PastDue, repos, ask)?;
        }
        // One more of it is not paid.
        Err(_) if row.state == MembershipState::PastDue => {}
        Err(_) => {
            period.next_try_at = Some(after(ask.now, A_DAY));
            return Ok(repos.memberships().change_period(&period)?);
        }
    }
    period.state = PeriodState::Uncollected;
    period.next_try_at = None;
    Ok(repos.memberships().change_period(&period)?)
}
