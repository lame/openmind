//! The daily work on memberships: billing, breaks that begin or end, and money that never came.

use std::collections::BTreeSet;

use openmind_core::id::{Id, Membership};
use openmind_core::membership::{
    BillingFacts, BillingStep, Days, MembershipEvent, MembershipState, billing_step,
};
use openmind_core::merchant::{KeepsBooks, LiveMerchant};
use openmind_core::money::Cents;
use openmind_core::pass::PassState;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{CardNews, Notice};
use openmind_ports::repos::memberships::{
    BillingHold, FreezeState, MembershipRow, PeriodRow, PeriodState,
};
use openmind_ports::repos::{DomainEvent, Ending, MembershipChange, Repos, Store};

use super::charge::{WAITS_FOR_MONEY, charge};
use super::leave::{Debts, Held, end_now};
use super::period::{bill, last_period, note, period, rhythm, save, set_passes};
use super::{Work, earning, freeze};
use crate::action::{Ask, Stop};
use crate::jobs::fault;
use crate::sales::seller;
use crate::sign_in::tell;

/// A break can end, a period begin and the membership end on one day.
const MOST_STEPS: u32 = 5;

/// The ones with something to do, so many of each merchant that is live. Only a live one bills.
fn due(
    most: u32,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(BTreeSet<Id<Membership>>, bool), DbFault> {
    let mut all = BTreeSet::new();
    let mut is_full = false;
    let full = |found: usize| u32::try_from(found).is_ok_and(|found| found >= most);
    for row in repos.books().merchants()? {
        let Some(live) = LiveMerchant::check(row.id, row.zone, row.state) else {
            continue;
        };
        let today = live.zone().day(ask.now);
        let due = repos.memberships().due(live.id(), today, most)?;
        let unpaid = repos.memberships().unpaid(live.id(), ask.now, most)?;
        is_full |= full(due.len()) || full(unpaid.len());
        all.extend(due);
        all.extend(unpaid);
    }
    Ok((all, is_full))
}

pub fn hold(id: &Id<Membership>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Ending, DbFault> {
    if repos.memberships().hold(id)? {
        let membership = id.clone();
        let what = MembershipChange::Held;
        let event = DomainEvent::MembershipChanged { membership, what };
        repos.events().add(&event, ask.actor, ask.now)?;
    }
    Ok(Ending::Keep)
}

/// Does what is due for some memberships, each in a transaction of its own. Answers whether there
/// may be more. One that fails is held for a person, and the others go on.
pub fn bill_some(most: u32, store: &dyn Store, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let mut found = (BTreeSet::new(), false);
    store.look(&mut |repos| {
        found = due(most, repos, ask)?;
        Ok(())
    })?;
    let (all, is_full) = found;
    let mut went_well = false;
    for id in &all {
        let went = store.change(&mut |repos| {
            work_on(id, repos, ask).map_err(fault)?;
            Ok(Ending::Keep)
        });
        match went {
            Ok(()) => went_well = true,
            Err(_) => store.change(&mut |repos| hold(id, repos, ask))?,
        }
    }
    // When all of them fail, the next run finds the same ones. So it does not come at once.
    Ok(is_full && went_well)
}

/// What nobody paid for in time comes first, because then nothing more is billed.
fn work_on(id: &Id<Membership>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let Some(mut row) = repos.memberships().get(id)? else {
        return Ok(());
    };
    let (merchant, live) = seller(&row.merchant, repos)?;
    let work = Work {
        seller: &merchant,
        books: &KeepsBooks::from(&live),
        repos,
        ask,
    };
    stop_waiting(&mut row, &work)?;
    bring_to_today(&mut row, &work)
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
        BillingStep::End => {
            end_now(row, row.end_on, (Held::Ignore, Debts::Stay), work)?;
        }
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

/// The bills that waited for a person wait for their money again.
fn wait_again(row: &MembershipRow, work: &Work<'_>) -> Result<(), Stop> {
    for mut period in work.repos.memberships().periods(&row.id)? {
        if period.state == PeriodState::Due && period.next_try_at.is_none() {
            period.next_try_at = Some(after(work.ask.now, WAITS_FOR_MONEY));
            work.repos.memberships().change_period(&period)?;
        }
    }
    Ok(())
}

/// A person looked at it: what is over is not charged, and billing goes on with today.
pub fn go_on(row: &mut MembershipRow, work: &Work<'_>) -> Result<(), Stop> {
    let today = work.books.zone().day(work.ask.now);
    row.hold = None;
    save(row, work.repos)?;
    wait_again(row, work)?;
    loop {
        let days = rhythm(row).period(row.next_bill_on);
        if days.until > today || days.count() == 0 {
            break;
        }
        pass_over(row, days, PeriodState::Waived, work.repos)?;
    }
    bring_to_today(row, work)
}

/// Charges what is to be tried again, and notes which periods nobody paid in time. Then its passes
/// stand still, or it ends if the member was leaving.
fn stop_waiting(row: &mut MembershipRow, work: &Work<'_>) -> Result<(), Stop> {
    let Work { repos, ask, .. } = *work;
    let mut is_late = false;
    for mut period in repos.memberships().periods(&row.id)? {
        if period.next_try_at.is_none_or(|at| at > ask.now) {
            continue;
        }
        if period.state == PeriodState::Retrying {
            charge(row, period, repos, ask)?;
        } else if period.state == PeriodState::Due {
            is_late = true;
            period.state = PeriodState::Uncollected;
            period.next_try_at = None;
            repos.memberships().change_period(&period)?;
        }
    }
    if !is_late {
        return Ok(());
    }
    match row.state.next(MembershipEvent::TriesUsedUp) {
        Ok(MembershipState::Ended) => {
            end_now(row, None, (Held::Ignore, Debts::Stay), work)?;
            Ok(tell(
                &row.payer,
                Notice::Card(CardNews::EndedUnpaid),
                repos,
                ask,
            )?)
        }
        Ok(next) => {
            row.state = next;
            save(row, repos)?;
            set_passes(row, PassState::Active, PassState::Paused, repos)?;
            tell(&row.payer, Notice::Card(CardNews::StandsStill), repos, ask)?;
            Ok(note(row, MembershipChange::PastDue, repos, ask)?)
        }
        // It ended, or is past due with one more of them.
        Err(_) => Ok(()),
    }
}
