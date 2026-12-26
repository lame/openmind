//! How a membership ends, now or later, and how a member stays after all.

use jiff::civil::Date;
use openmind_contract::memberships::LeaveWhen;
use openmind_contract::problem::ProblemCode;
use openmind_core::membership::{MembershipEvent, MembershipState, end_after_cancel};
use openmind_core::pass::{PassState, Window};
use openmind_ports::repos::memberships::{MembershipRow, PeriodState};
use openmind_ports::repos::{MembershipChange, Repos};

use super::period::{give_next_pass, goes, last_period, let_go, note, rhythm, save};
use super::{Work, earning, freeze};
use crate::action::{Ask, Stop};

/// Whether a pass that a coming booking needs keeps the membership from ending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Refuse,
    /// Our own work cannot ask anyone.
    Ignore,
}

/// Its passes that would still be good on `end` or later end now.
fn take_passes(
    row: &MembershipRow,
    end: Option<Date>,
    held: Held,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    for (pass, _) in repos.memberships().passes(&row.id)? {
        let Some(found) = repos.passes().get(&pass)? else {
            continue;
        };
        let begins = match found.facts.window {
            Window::Fixed { from, .. } => Some(from),
            Window::FromFirstUse { .. } => None,
        };
        let is_open = matches!(found.facts.state, PassState::Active | PassState::Paused);
        if !is_open || end.zip(begins).is_some_and(|(end, begins)| begins < end) {
            continue;
        }
        if held == Held::Refuse && repos.passes().is_held(&pass, ask.now)? {
            return Err(ProblemCode::InUse.into());
        }
        repos.passes().set_state(&pass, PassState::Void)?;
    }
    Ok(())
}

/// It is over now. What is owed is let go, and what was paid is income. Passes that begin before
/// `from` run out by themselves, so the desk can still set the last visits right.
pub fn end_now(
    row: &mut MembershipRow,
    from: Option<Date>,
    held: Held,
    work: &Work<'_>,
) -> Result<(), Stop> {
    let Work { repos, ask, .. } = *work;
    freeze::stop(row, work)?;
    take_passes(row, from, held, repos, ask)?;
    for period in repos.memberships().periods(&row.id)? {
        match period.state {
            PeriodState::Due | PeriodState::Retrying | PeriodState::Uncollected => {
                let_go(row, period, work)?;
            }
            PeriodState::Paid => earning::earn_rest(row, period, work)?,
            PeriodState::Waived => {}
        }
    }
    goes(row, MembershipEvent::Over)?;
    save(row, repos)?;
    Ok(note(row, MembershipChange::Ended, repos, ask)?)
}

/// Ends it when it was asked for. Without a paid day to wait for, that is now.
pub fn leave(row: &mut MembershipRow, when: LeaveWhen, work: &Work<'_>) -> Result<(), Stop> {
    let Work {
        books, repos, ask, ..
    } = *work;
    let committed = match when {
        LeaveWhen::AsAgreed => row.committed_until,
        LeaveWhen::PaidDaysOver => None,
        LeaveWhen::Today => return end_now(row, None, Held::Refuse, work),
    };
    if row.state == MembershipState::PastDue {
        return end_now(row, None, Held::Refuse, work);
    }
    freeze::stop(row, work)?;
    let end = end_after_cancel(rhythm(row), row.next_bill_on, committed);
    if end <= books.zone().day(ask.now) {
        return end_now(row, Some(end), Held::Refuse, work);
    }
    goes(row, MembershipEvent::Cancelled)?;
    row.end_on = Some(end);
    save(row, repos)?;
    take_passes(row, Some(end), Held::Refuse, repos, ask)?;
    Ok(note(row, MembershipChange::Leaving, repos, ask)?)
}

pub fn stay(row: &mut MembershipRow, work: &Work<'_>) -> Result<(), Stop> {
    let Work { repos, ask, .. } = *work;
    goes(row, MembershipEvent::CancelTakenBack)?;
    row.end_on = None;
    save(row, repos)?;
    if let Some(last) = last_period(row, repos)? {
        give_next_pass(row, last.number, repos, ask)?;
    }
    Ok(note(row, MembershipChange::Stays, repos, ask)?)
}
