//! A break of a membership: planned, begun and over.

use jiff::civil::Date;
use openmind_contract::problem::{Param, ProblemCode};
use openmind_core::membership::{
    Days, FreezeProblem, MembershipEvent, MembershipState, after_freeze, check_freeze,
};
use openmind_core::money::Cents;
use openmind_core::pass::PassState;
use openmind_core::product::FreezePolicy;
use openmind_ports::database::DbFault;
use openmind_ports::repos::memberships::{FreezeRow, FreezeState, MembershipRow, PeriodState};
use openmind_ports::repos::{MembershipChange, Repos};

use super::Work;
use super::period::{
    give_next_pass, give_pass, goes, last_period, note, period, save, set_passes, stays_longer,
};
use crate::action::{Refusal, Stop};

/// Whether the rules of the product bind who asks. Staff may give a longer break.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Staff,
    Member,
}

/// The one that is planned or runs.
pub fn open_one(row: &MembershipRow, repos: &dyn Repos) -> Result<Option<FreezeRow>, DbFault> {
    let mut all = repos.memberships().freezes(&row.id)?.into_iter();
    Ok(all.find(|freeze| freeze.state != FreezeState::Over))
}

fn refused(problem: FreezeProblem) -> Stop {
    match problem {
        FreezeProblem::NotOffered => ProblemCode::NotAllowed.into(),
        FreezeProblem::WrongDays => Refusal::wrong("from").into(),
        FreezeProblem::TooLong { days_left } => {
            let mut refusal = Refusal::wrong("until");
            let left = Param::Number(i64::from(days_left));
            refusal.params.insert("days_left".to_owned(), left);
            refusal.into()
        }
    }
}

/// How many days of the last year it was frozen.
fn used(freezes: &[FreezeRow], today: Date) -> u32 {
    let year = Days {
        from: today.saturating_sub(jiff::Span::new().days(365)),
        until: today,
    };
    let days = freezes
        .iter()
        .map(|freeze| year.overlap(freeze.days).count());
    days.fold(0, u32::saturating_add)
}

/// Plans a break, and begins it if it starts today.
pub fn plan(row: &mut MembershipRow, days: Days, by: By, work: &Work<'_>) -> Result<(), Stop> {
    let Work {
        books, repos, ask, ..
    } = *work;
    if row.state != MembershipState::Active {
        return Err(ProblemCode::NotOpen.into());
    }
    let today = books.zone().day(ask.now);
    let freezes = repos.memberships().freezes(&row.id)?;
    let policy = match by {
        By::Member => row.agreement.terms.freeze,
        By::Staff => FreezePolicy::DaysInAYear(std::num::NonZeroU16::MAX),
    };
    check_freeze(policy, used(&freezes, today), days, today).map_err(refused)?;
    let periods = repos.memberships().periods(&row.id)?;
    let is_owed = periods.iter().any(|period| match period.state {
        PeriodState::Due | PeriodState::Retrying | PeriodState::Uncollected => true,
        PeriodState::Paid | PeriodState::Waived => false,
    });
    let last = periods.iter().find(|period| period.number > 0);
    let began = last.map(|period| period.days.from);
    // Its days are given back once. A second break would have to give back days given back.
    let had_one = |freeze: &FreezeRow| {
        freeze.state != FreezeState::Over || began.is_none_or(|began| began <= freeze.days.from)
    };
    if is_owed || freezes.iter().any(had_one) {
        return Err(ProblemCode::InUse.into());
    }
    // Later there is no period yet whose days could be given back.
    if days.from > row.next_bill_on {
        return Err(Refusal::wrong("from").into());
    }
    // A day with a visit was used, so it cannot be given back.
    if repos.memberships().has_place(&row.id, days)? {
        return Err(ProblemCode::InUse.into());
    }
    let state = FreezeState::Planned;
    let freeze = FreezeRow { days, state };
    repos.memberships().put_freeze(&row.id, &freeze)?;
    if days.from <= today {
        begin(row, freeze, work)
    } else {
        Ok(note(row, MembershipChange::FreezePlanned, repos, ask)?)
    }
}

pub fn begin(row: &mut MembershipRow, freeze: FreezeRow, work: &Work<'_>) -> Result<(), Stop> {
    let Work { repos, ask, .. } = *work;
    goes(row, MembershipEvent::Frozen)?;
    save(row, repos)?;
    let running = FreezeRow {
        state: FreezeState::Running,
        ..freeze
    };
    repos.memberships().put_freeze(&row.id, &running)?;
    set_passes(row, PassState::Active, PassState::Paused, repos)?;
    Ok(note(row, MembershipChange::Frozen, repos, ask)?)
}

/// Ends the break on this day, and gives back the paid days it took. Billing moves with them.
pub fn finish(
    row: &mut MembershipRow,
    freeze: FreezeRow,
    until: Date,
    work: &Work<'_>,
) -> Result<(), Stop> {
    let Work { repos, ask, .. } = *work;
    let days = Days {
        from: freeze.days.from,
        until,
    };
    goes(row, MembershipEvent::Unfrozen)?;
    set_passes(row, PassState::Paused, PassState::Active, repos)?;
    if days.count() == 0 {
        // It ends on the day it began, so it never was.
        repos.memberships().drop_freeze(&row.id, days.from)?;
        save(row, repos)?;
        return Ok(note(row, MembershipChange::Unfrozen, repos, ask)?);
    }
    let state = FreezeState::Over;
    let over = FreezeRow { days, state };
    repos.memberships().put_freeze(&row.id, &over)?;
    let last = last_period(row, repos)?.ok_or(ProblemCode::NotFound)?;
    let after = after_freeze(row.agreement.terms.every, last.days, days);
    if let Some(made_up) = after.made_up {
        let given_back = period(row, 0, made_up, Cents::ZERO);
        repos.memberships().add_period(&given_back)?;
    }
    stays_longer(row, days);
    row.anchor = after.rhythm.anchor;
    row.next_bill_on = after.next_bill_on;
    save(row, repos)?;
    let good = Days {
        from: last.days.from,
        until: row.next_bill_on,
    };
    give_pass(row, last.number, good, repos, ask)?;
    give_next_pass(row, last.number, repos, ask)?;
    Ok(note(row, MembershipChange::Unfrozen, repos, ask)?)
}

/// Ends the break that runs today, or calls off the one that is planned. `false`: there is none.
pub fn stop(row: &mut MembershipRow, work: &Work<'_>) -> Result<bool, Stop> {
    let Work {
        books, repos, ask, ..
    } = *work;
    let Some(freeze) = open_one(row, repos)? else {
        return Ok(false);
    };
    match freeze.state {
        FreezeState::Planned => {
            repos.memberships().drop_freeze(&row.id, freeze.days.from)?;
            note(row, MembershipChange::Unfrozen, repos, ask)?;
        }
        FreezeState::Running | FreezeState::Over => {
            let today = books.zone().day(ask.now).min(freeze.days.until);
            finish(row, freeze, today, work)?;
        }
    }
    Ok(true)
}
