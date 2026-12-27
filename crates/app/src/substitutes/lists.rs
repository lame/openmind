//! The classes that need someone.

use openmind_contract::substitutes::{
    Colleague, ListSubstitutions, SubstitutionInfo, Substitutions,
};
use openmind_core::access::{Actor, ApiScope, Need};
use openmind_core::id::{Id, Person};
use openmind_core::substitute::SubstituteState;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::substitutes::SubstitutionRow;

use super::{free, is_to_come, runs_it};
use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::booking::sees_who_comes;
use crate::plan::{edits, when};

fn colleague(person: &Id<Person>, repos: &dyn Repos) -> Result<Option<Colleague>, DbFault> {
    let name = repos.people().name(person)?;
    Ok(name.map(|name| Colleague {
        person_id: person.clone(),
        given_name: name.given,
        family_name: name.family,
    }))
}

fn colleagues(people: &[Id<Person>], repos: &dyn Repos) -> Result<Vec<Colleague>, DbFault> {
    let mut named = Vec::new();
    for person in people {
        named.extend(colleague(person, repos)?);
    }
    Ok(named)
}

fn maybe(person: Option<&Id<Person>>, repos: &dyn Repos) -> Result<Option<Colleague>, DbFault> {
    Ok(person
        .map(|person| colleague(person, repos))
        .transpose()?
        .flatten())
}

/// It may be about someone's health, so an agent hears only that there is one.
fn note_for(row: &SubstitutionRow, ask: &Ask<'_>) -> String {
    match ask.actor {
        Actor::Agent { .. } if !row.note.is_empty() => "(for people only)".to_owned(),
        Actor::Visitor
        | Actor::Person { .. }
        | Actor::Agent { .. }
        | Actor::OnSite { .. }
        | Actor::Job(_) => row.note.clone(),
    }
}

/// `None` for what is over, or is no business of whoever asks.
fn info(
    row: &SubstitutionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<SubstitutionInfo>, Stop> {
    let session = repos.schedule().session(&row.session)?;
    let Some(session) = session.filter(|session| is_to_come(session, ask.now)) else {
        return Ok(None);
    };
    let me = ask.person()?;
    let runs_it = runs_it(&session.studio, ask);
    let free = free(row, &session, repos, ask.now)?;
    let is_taker = row.taken_by.as_ref() == Some(me);
    let can_stop = runs_it || row.instructor.as_ref() == Some(me);
    let can_answer = is_taker || (row.state == SubstituteState::Open && free.contains(me));
    if !(can_stop || can_answer) {
        return Ok(None);
    }
    let (free, noes) = if can_stop {
        (free, repos.substitutes().noes(&row.id)?)
    } else {
        (vec![], vec![])
    };
    Ok(Some(SubstitutionInfo {
        substitution_id: row.id.clone(),
        session_id: session.id,
        service_id: session.service,
        when: when(&session.slot),
        instructor: maybe(row.instructor.as_ref(), repos)?,
        note: note_for(row, ask),
        state: row.state,
        taken_by: maybe(row.taken_by.as_ref(), repos)?,
        free: colleagues(&free, repos)?,
        said_no: colleagues(&noes, repos)?,
        can_answer,
        can_decide: row.taken_by.is_some() && ask.actor.meets(&edits(&session.studio)).is_ok(),
        can_stop,
        version: row.version,
    }))
}

impl Query for ListSubstitutions {
    type Answer = Substitutions;
    const FACTS: Facts = Facts {
        name: "list_substitutions",
        path: "/api/v1/substitutes",
        title: "Classes that need a substitute",
        description: "The classes of a studio for which someone else is looked for, the next one first. Instructors see their own, and those they could give.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Substitutions, Stop> {
        let mut items = Vec::new();
        for row in repos.substitutes().live_substitutions(&self.studio_id)? {
            items.extend(info(&row, repos, ask)?);
        }
        Ok(Substitutions { items })
    }
}
