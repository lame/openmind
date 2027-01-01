//! Webinars and meetings in live rooms on our own page: signing up, coming in, and what follows from
//! it. The rooms are at Cloudflare, and what is said in them never comes here.

pub mod entry;
pub mod gifts;
pub mod guests;
pub(crate) mod letters;
pub mod office;
pub(crate) mod plans;
pub(crate) mod rooms;

use std::collections::BTreeMap;

use openmind_contract::online::LiveCopy;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::id::{Id, LiveEvent, Person, Studio};
use openmind_core::keys::RootKey;
use openmind_core::online::{LinkOf, LiveLink, LiveRole};
use openmind_ports::database::DbFault;
use openmind_ports::repos::online::LiveEventRow;
use openmind_ports::repos::places::StudioRow;
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, Stop};
use crate::older_browsers::check_works_here;
use crate::sign_in::{may_sign_in, recovery};

/// Whoever makes the schedule of a studio plans its webinars too.
fn manages(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::ScheduleEdit, Scope::Studio(studio.clone()))
}

fn studio_of(event: &LiveEventRow, repos: &dyn Repos) -> Result<StudioRow, DbFault> {
    let mut studios = repos.places().studios()?.into_iter();
    let studio = studios.find(|one| one.id == event.studio);
    studio.ok_or(DbFault::Corrupt {
        column: "studio_id",
    })
}

fn changed(event: &Id<LiveEvent>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let news = DomainEvent::LiveEventChanged {
        live_event: event.clone(),
    };
    repos.events().add(&news, ask.actor, ask.now)
}

fn guests_changed(event: &Id<LiveEvent>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let news = DomainEvent::LiveGuestsChanged {
        live_event: event.clone(),
    };
    repos.events().add(&news, ask.actor, ask.now)
}

fn token(event: &Id<LiveEvent>, of: LinkOf, root: &RootKey) -> String {
    let event = event.clone();
    LiveLink { event, of }.token(root)
}

/// The address of the page, with what lets them in after the `#`. No browser sends that part to a
/// server, so it stands in no log.
fn address(event: &LiveEventRow, of: LinkOf, root: &RootKey) -> String {
    format!("{}/live#{}", event.origin, token(&event.id, of, root))
}

/// Only guests get what there is to read.
fn without_handout(copy: BTreeMap<String, LiveCopy>) -> BTreeMap<String, LiveCopy> {
    let words = copy.into_iter().map(|(language, copy)| {
        let copy = LiveCopy {
            handout: None,
            ..copy
        };
        (language, copy)
    });
    words.collect()
}

/// Whether this person still runs it, however old their link is. Whoever is kept out does not.
fn runs_it(person: &Id<Person>, event: &LiveEventRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    if !may_sign_in(person, repos)? {
        return Ok(false);
    }
    let roles = recovery::roles_in_use(person, repos)?;
    let at = Scope::Studio(event.studio.clone());
    let manages = roles
        .iter()
        .any(|held| held.gives(Permission::ScheduleEdit, &at));
    Ok(manages || (event.host.as_ref() == Some(person) && !roles.is_empty()))
}

/// The event and whose link it is. For a link that was good once and is not any more, too.
fn opened(
    link: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<(LiveLink, LiveEventRow)>, Stop> {
    let Some(mut link) = LiveLink::read(&ask.secrets.root, link) else {
        return Ok(None);
    };
    // Two records of one person may have become one since.
    if let LinkOf::Host(person) | LinkOf::Helper(person) = &mut link.of {
        *person = repos.joining().now_of(person)?;
    }
    let Some(event) = repos.live().event(&link.event)? else {
        return Ok(None);
    };
    let may = match &link.of {
        LinkOf::Host(person) | LinkOf::Helper(person) => runs_it(person, &event, repos)?,
        LinkOf::Guest(_) | LinkOf::Invited => true,
    };
    // Whoever runs it works here, also when they come by their link and are not signed in.
    check_works_here(may && link.role() != LiveRole::Guest, ask)?;
    Ok(may.then_some((link, event)))
}

/// The same, where nothing can be done with any other link.
fn must_open(
    link: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(LiveLink, LiveEventRow), Stop> {
    Ok(opened(link, repos, ask)?.ok_or(ProblemCode::NotFound)?)
}
