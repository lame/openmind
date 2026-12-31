//! What actions are about, for the rules of who may do what: docs/design/26-access.md.

use openmind_core::access::Scope;
use openmind_core::id::{Booking, Id, Person, Session, Studio};
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;

use crate::action::{Ask, Stop};

/// Something of one person: whoever asks, unless the request names someone else.
pub fn of_person(
    named: Option<&Id<Person>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<About, Stop> {
    let Some(owner) = named.or(ask.person().ok()) else {
        return Ok(About::default());
    };
    let guardians = repos.directory().guardians(owner)?.into_iter();
    let guardians = guardians.filter(|row| row.can_book);
    Ok(About {
        owner: Some(owner.clone()),
        guardians: guardians.map(|row| row.guardian).collect(),
        ..About::default()
    })
}

/// A booking, for the one who has it.
pub fn of_booking(booking: &Id<Booking>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
    match repos.bookings().get(booking)? {
        Some(row) => of_person(Some(&row.person), repos, ask),
        None => Ok(About::default()),
    }
}

/// A class or private session in this studio. One in another studio is as if it were not there.
pub fn in_session(
    session: &Id<Session>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<About, Stop> {
    let row = repos.schedule().session(session)?;
    let row = row.filter(|row| row.studio == *studio);
    Ok(About {
        places: vec![Scope::Studio(studio.clone())],
        leads: row
            .and_then(|row| row.staging.instructor)
            .into_iter()
            .collect(),
        ..About::default()
    })
}

/// The same, by a booking for it.
pub fn in_session_of(
    booking: &Id<Booking>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<About, Stop> {
    match repos.bookings().get(booking)? {
        Some(row) => in_session(&row.session, studio, repos),
        None => Ok(About {
            places: vec![Scope::Studio(studio.clone())],
            ..About::default()
        }),
    }
}
