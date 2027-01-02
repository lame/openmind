//! Live updates: who hears of what. A message says only that something changed. The screen then
//! reads again in the usual way, so what someone may see is decided in one place.

use std::collections::BTreeSet;

use openmind_core::access::{Actor, Need, Permission};
use openmind_core::id::{AuthSession, Id};
use openmind_ports::database::DbFault;
use openmind_ports::repos::{Happened, Store};

/// For everyone who works here: the company, its studios and offer, and proposals.
const OFFICE: &str = "office";
const SCHEDULE: &str = "schedule";
const PEOPLE: &str = "people";

fn of_person(id: &str) -> String {
    format!("person:{id}")
}

fn of_session(id: &str) -> String {
    format!("session:{id}")
}

/// What a person who signed in hears of. `None` for anyone else.
pub fn topics(actor: &Actor, session: Option<&Id<AuthSession>>) -> Option<Vec<String>> {
    let (Actor::Person { id, roles, .. }, Some(session)) = (actor, session) else {
        return None;
    };
    let mut topics = vec![of_person(id.as_str()), of_session(session.as_str())];
    if !roles.is_empty() {
        topics.push(OFFICE.to_owned());
    }
    for (topic, permission) in [
        (SCHEDULE, Permission::ScheduleView),
        (PEOPLE, Permission::PeopleView),
    ] {
        if actor.meets(&Need::CanSomewhere(permission)).is_ok() {
            topics.push(topic.to_owned());
        }
    }
    Some(topics)
}

/// What happened since the last look.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    /// The number of the newest event.
    pub seq: i64,
    /// Who should read again.
    pub tell: BTreeSet<String>,
    /// Who may no longer listen as they do, and has to come in again.
    pub close: BTreeSet<String>,
}

pub fn news(store: &dyn Store, since: i64) -> Result<News, DbFault> {
    let mut news = News {
        seq: since,
        ..News::default()
    };
    store.look(&mut |repos| {
        for happened in repos.events().since(since)? {
            news.seq = news.seq.max(happened.seq);
            sort(&happened, &mut news);
        }
        Ok(())
    })?;
    Ok(news)
}

/// The number of the newest event.
pub fn newest(store: &dyn Store) -> Result<i64, DbFault> {
    let mut newest = 0;
    store.look(&mut |repos| {
        newest = repos.events().newest()?;
        Ok(())
    })?;
    Ok(newest)
}

fn sort(happened: &Happened, news: &mut News) {
    let id = happened.subject_id.as_str();
    match (happened.kind.as_str(), &happened.session) {
        // Nothing on a screen changes when someone comes in.
        ("SignedIn" | "SignedInOnSite", _) => return,
        ("SessionEnded", Some(session)) => {
            news.close.insert(of_session(session));
            return;
        }
        // The new roles count from the next time they come in.
        ("RoleGiven" | "RoleTaken" | "PersonArchived" | "PersonErased", _) => {
            news.close.insert(of_person(id));
        }
        // Neither of the two is who they were.
        ("RecordsJoined", _) => {
            news.close.insert(of_person(id));
            news.close.extend(happened.owner.as_deref().map(of_person));
        }
        ("CustomRoleSaved" | "CustomRoleArchived", _) => {
            news.close.insert(OFFICE.to_owned());
        }
        _ => {}
    }
    if let Some(owner) = &happened.owner {
        news.tell.insert(of_person(owner));
    }
    let topic = match happened.subject_kind.as_str() {
        "session"
        | "series"
        | "course"
        | "booking"
        | "appointment_request"
        | "standing_time"
        | "substitution" => SCHEDULE,
        // Who leads a class sees what is still to pay.
        "pass" => {
            news.tell.insert(PEOPLE.to_owned());
            SCHEDULE
        }
        // Not a word of it to the client. Whoever leads a class sees what is pinned.
        "person" if happened.kind == "NotesChanged" => {
            news.tell.insert(SCHEDULE.to_owned());
            PEOPLE
        }
        "person" => {
            news.tell.insert(of_person(id));
            // Who leads a class sees whose form is missing, and who is in a course.
            if ["FormSigned", "FormNotSigned"].contains(&&*happened.kind)
                || happened.kind.starts_with("Course")
            {
                news.tell.insert(SCHEDULE.to_owned());
            }
            PEOPLE
        }
        _ => OFFICE,
    };
    news.tell.insert(topic.to_owned());
}
