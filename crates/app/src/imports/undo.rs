//! Takes back what the import made: a row that is gone in the old system, or everything.

use openmind_core::id::{Id, Membership, Pass, Person};
use openmind_core::import::ImportPart;
use openmind_core::import::plan::ImportState;
use openmind_core::import::record::OutsideBooking;
use openmind_core::merchant::MerchantState;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::imports::{ImportRow, StagedRow};

use super::bring::session_of;
use super::round::{Round, ours};
use super::{cards, direct};
use crate::passes::worth::bring_up_to_date;

/// Does it, unless something of ours stands in the way. `false`: something does.
fn try_it(
    repos: &dyn Repos,
    work: impl Fn(&dyn Repos) -> Result<(), DbFault>,
) -> Result<bool, DbFault> {
    match repos.aside(&mut |repos| work(repos)) {
        Ok(()) => work(repos).map(|()| true),
        Err(DbFault::Constraint(_)) => Ok(false),
        Err(fault) => Err(fault),
    }
}

/// The pass of ours that a booking took from, where the pass runs here by now and the booking does
/// not.
fn pass_of_ours(row: &StagedRow, round: &Round<'_>) -> Result<Option<Id<Pass>>, DbFault> {
    let is_booking = matches!(row.part, ImportPart::Bookings | ImportPart::Appointments);
    if !is_booking || !row.made || round.seller.lines.is_empty() {
        return Ok(None);
    }
    let passes = round.repos.passes();
    let Some(held) = passes.used_by(&ours(row.our_id.as_deref())?)? else {
        return Ok(None);
    };
    let pass = passes.get(&held.pass)?.filter(|pass| !pass.followed);
    Ok(pass.map(|pass| pass.facts.id))
}

/// Whether a row that is not in the files any more stays, because the class is over and the visit
/// was taken from a pass of ours. It is settled when its line changes over.
pub(super) fn stays(row: &StagedRow, round: &Round<'_>) -> Result<bool, DbFault> {
    let session = match row.part {
        ImportPart::Sessions => ours(row.our_id.as_deref())?,
        ImportPart::Bookings | ImportPart::Appointments => {
            let is_cancelled = row.record.booking_state() == Some(OutsideBooking::Cancelled);
            if is_cancelled || pass_of_ours(row, round)?.is_none() {
                return Ok(false);
            }
            match session_of(row.our_id.as_deref(), round)? {
                Some(session) => session,
                None => return Ok(false),
            }
        }
        ImportPart::People
        | ImportPart::Credit
        | ImportPart::GiftCards
        | ImportPart::Passes
        | ImportPart::Memberships
        | ImportPart::PastVisits
        | ImportPart::PastSales
        | ImportPart::SavedCards => return Ok(false),
    };
    let session = round.repos.schedule().session(&session)?;
    Ok(session.is_some_and(|session| session.slot.ends_at <= round.ask.now))
}

/// Removes what a row stands for, if the import made it. `false`: something here needs it, so it
/// stays.
pub(super) fn remove(row: &StagedRow, round: &Round<'_>) -> Result<bool, DbFault> {
    let Some(our_id) = row.our_id.as_deref().filter(|_| row.made) else {
        return Ok(true);
    };
    if row.part == ImportPart::Sessions {
        let session = ours(Some(our_id))?;
        return try_it(round.repos, |repos| {
            repos.schedule().remove_session(&session)
        });
    }
    let pass = pass_of_ours(row, round)?;
    remove_wholly(row.part, our_id, round)?;
    if let Some(pass) = pass {
        // The visit is back, and is lost if the pass ran out meanwhile.
        bring_up_to_date(&pass, round.repos, round.ask)?;
    }
    Ok(true)
}

fn remove_wholly(part: ImportPart, our_id: &str, round: &Round<'_>) -> Result<(), DbFault> {
    let repos = round.repos;
    match part {
        ImportPart::People => remove_person(our_id, round),
        ImportPart::Memberships => {
            let id: Id<Membership> = ours(Some(our_id))?;
            repos.imports().clear_membership(&id)?;
            repos.imports().remove_ours(part, our_id)
        }
        ImportPart::Appointments => {
            let session = session_of(Some(our_id), round)?;
            repos.imports().remove_ours(part, our_id)?;
            match session {
                Some(session) => repos.schedule().remove_session(&session),
                None => Ok(()),
            }
        }
        ImportPart::SavedCards => cards::remove(our_id, round),
        ImportPart::Credit
        | ImportPart::GiftCards
        | ImportPart::Passes
        | ImportPart::Bookings
        | ImportPart::PastVisits
        | ImportPart::PastSales
        | ImportPart::Sessions => repos.imports().remove_ours(part, our_id),
    }
}

/// Someone who signed a form here meanwhile, or has a role, is archived instead.
fn remove_person(our_id: &str, round: &Round<'_>) -> Result<(), DbFault> {
    let person: Id<Person> = ours(Some(our_id))?;
    let remove = |repos: &dyn Repos| repos.imports().remove_ours(ImportPart::People, our_id);
    if try_it(round.repos, remove)? {
        return Ok(());
    }
    let directory = round.repos.directory();
    directory.set_presence(&person, Presence::Archived, round.ask.now)
}

/// The last of it: what was made for names. Then the studio is as it was, and can start anew.
pub(super) fn finish(round: &Round<'_>) -> Result<ImportRow, DbFault> {
    let repos = round.repos;
    direct::forget(&round.import.merchant, repos, round.ask)?;
    for name in round.names.0.iter().filter(|name| name.made) {
        let Some(our_id) = name.our_id.as_deref() else {
            continue;
        };
        let remove = |repos: &dyn Repos| repos.imports().remove_named(name.kind, our_id);
        // What someone used here meanwhile stays.
        try_it(repos, remove)?;
    }
    repos
        .books()
        .set_state(&round.import.merchant, MerchantState::Setup)?;
    Ok(ImportRow {
        state: ImportState::Undone,
        step: None,
        ..round.import.clone()
    })
}
