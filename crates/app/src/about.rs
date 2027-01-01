//! What actions are about, for the rules of who may do what: docs/design/27-access.md.

use std::collections::BTreeSet;

use openmind_core::access::{Permission, Scope};
use openmind_core::id::{Booking, Id, Order, Person, Session, Studio};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;

use crate::action::{Ask, Risk, Stop};
use crate::notes::DAY;

/// Something of one person: whoever asks, unless the request names someone else.
pub fn of_person(
    named: Option<&Id<Person>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<About, Stop> {
    of_owner(named.or(ask.person().ok()).cloned(), repos)
}

/// Something of this person, and for whoever may book for them. What is not there is of nobody.
pub fn of_owner(owner: Option<Id<Person>>, repos: &dyn Repos) -> Result<About, Stop> {
    let Some(owner) = owner else {
        return Ok(About::default());
    };
    let guardians = repos.directory().guardians(&owner)?.into_iter();
    let guardians = guardians.filter(|row| row.can_book);
    Ok(About {
        owner: Some(owner),
        guardians: guardians.map(|row| row.guardian).collect(),
        ..About::default()
    })
}

/// Something for several people at once, such as a purchase. Whoever does it may book for each.
pub fn of_all<'a>(
    named: impl Iterator<Item = Option<&'a Id<Person>>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<About, Stop> {
    let caller = ask.person().ok();
    let named: BTreeSet<_> = named.flatten().filter(|one| Some(*one) != caller).collect();
    let mut all = named.into_iter();
    let Some(first) = all.next() else {
        return of_person(None, repos, ask);
    };
    let mut about = of_owner(Some(first.clone()), repos)?;
    for one in all {
        let others = of_owner(Some(one.clone()), repos)?.guardians;
        about.guardians.retain(|guardian| others.contains(guardian));
    }
    Ok(about)
}

/// Something in this studio, for those who may do it there. What is not there is nowhere.
pub fn in_studio(studio: Option<Id<Studio>>) -> About {
    let studio = studio.map(Scope::Studio);
    About {
        places: studio.into_iter().collect(),
        ..About::default()
    }
}

/// An order, for those who may do it in the studio that sold it.
pub fn of_order(order: &Id<Order>, repos: &dyn Repos) -> Result<About, Stop> {
    let order = repos.orders().get(order)?;
    Ok(in_studio(order.map(|order| order.studio)))
}

/// Where someone has to work to look after this client from this studio. In a company of several
/// owners, what one of them knows is not for the staff of another whom the client never came to.
/// Whoever works for the whole company is for all of them.
pub fn care_of(
    client: &Id<Person>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<Scope, DbFault> {
    let there = Scope::Studio(studio.clone());
    if repos.books().merchants()?.len() < 2 {
        return Ok(there);
    }
    let merchant = repos.places().rules(studio)?.map(|rules| rules.merchant);
    let is_theirs = match merchant {
        Some(merchant) => repos.directory().is_client_of(client, &merchant)?,
        None => false,
    };
    Ok(if is_theirs { there } else { Scope::Company })
}

/// Something about a client, for the desk and for whoever teaches them now or did a moment ago.
pub fn of_visitor(
    client: Option<&Id<Person>>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<About, Stop> {
    let place = match client {
        Some(client) => care_of(client, studio, repos)?,
        None => Scope::Studio(studio.clone()),
    };
    let mut about = About::at(place);
    let since = ask.now.checked_sub(DAY).unwrap_or(ask.now);
    if let (Some(client), Ok(caller)) = (client, ask.person())
        && repos.forms().teaches(caller, client, since)?
    {
        about.leads.push(caller.clone());
    }
    Ok(about)
}

/// Something that takes these permissions, all of them, this time.
pub fn takes(permissions: Vec<Permission>, risk: Risk) -> About {
    About {
        takes: Some(permissions),
        is_serious: risk >= Risk::ReachesPeople,
        ..About::default()
    }
}

/// A booking, for the one who has it.
pub fn of_booking(booking: &Id<Booking>, repos: &dyn Repos) -> Result<About, Stop> {
    let row = repos.bookings().get(booking)?;
    of_owner(row.map(|row| row.person), repos)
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
