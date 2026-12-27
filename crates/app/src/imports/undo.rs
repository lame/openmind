//! Takes back what the import made: a row that is gone in the old system, or everything.

use openmind_core::id::{Id, Membership, Person};
use openmind_core::import::ImportPart;
use openmind_core::import::plan::ImportState;
use openmind_core::merchant::MerchantState;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::imports::{ImportRow, StagedRow};

use super::bring::session_of;
use super::round::{Round, ours};
use super::{cards, direct};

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
    remove_wholly(row.part, our_id, round).map(|()| true)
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
