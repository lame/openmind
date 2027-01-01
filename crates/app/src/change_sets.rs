//! Proposes changes, shows what they would do, and makes them when someone agrees.

use jiff::SignedDuration;
use openmind_contract::change_sets::{
    ApplyChanges, ChangeSetInfo, ChangeSetLine, ChangeSetState, ChangeSets, ChangesApplied,
    ChangesPreview, GetChangeSet, ListChangeSets, PreviewChanges, ProposeChanges, ProposedChange,
    RefuseChanges,
};
use openmind_contract::me::Done;
use openmind_contract::problem::{Param, ProblemCode};
use openmind_core::access::{Actor, ApiScope, Need, Permission, Scope};
use openmind_core::id::{ChangeSet, Id};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::change_sets::{ChangeSetRow, Decision, NewChangeSet, Whose};
use openmind_ports::repos::{DomainEvent, Repos};
use serde_json::Map;

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::form::Form;
use crate::proposal::{self, Tried, action, at_their_best};

/// Long enough for a holiday, short enough that the studio is still much the same.
const WAITS: SignedDuration = SignedDuration::from_hours(14 * 24);
const MOST_CHANGES: usize = 50;
const LONGEST_TITLE: usize = 120;

fn sees_all(ask: &Ask<'_>) -> bool {
    let need = Need::Can(Permission::CompanyEdit, Scope::Company);
    ask.actor.meets(&need).is_ok()
}

/// An agent sees only what it proposed itself. What people propose can hold more than the agent was
/// ever allowed to read.
fn may_see(row: &ChangeSetRow, ask: &Ask<'_>) -> bool {
    match ask.actor {
        Actor::Agent { grant, .. } => row.set.grant.as_ref() == Some(grant),
        Actor::Visitor | Actor::Job(_) | Actor::Person { .. } | Actor::OnSite { .. } => {
            ask.person() == Ok(&row.set.person) || sees_all(ask)
        }
    }
}

/// One that the caller may see. Another is as if it were not there.
fn visible(id: &Id<ChangeSet>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ChangeSetRow, Stop> {
    let found = repos.change_sets().change_set(id)?;
    let found = found.filter(|row| may_see(row, ask));
    Ok(found.ok_or(ProblemCode::NotFound)?)
}

fn state(row: &ChangeSetRow, ask: &Ask<'_>) -> ChangeSetState {
    if row.state == ChangeSetState::Open && row.set.expires_at <= ask.now {
        ChangeSetState::Expired
    } else {
        row.state
    }
}

/// The same, if it still waits for an answer.
fn undecided(id: &Id<ChangeSet>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ChangeSetRow, Stop> {
    let row = visible(id, repos, ask)?;
    if state(&row, ask) == ChangeSetState::Open {
        Ok(row)
    } else {
        Err(ProblemCode::NotOpen.into())
    }
}

fn line(row: &ChangeSetRow, ask: &Ask<'_>) -> ChangeSetLine {
    ChangeSetLine {
        change_set_id: row.set.id.clone(),
        title: row.set.title.clone(),
        state: state(row, ask),
        needs_person: row.set.needs_person,
        person_id: row.set.person.clone(),
        person_name: row.person_name.clone(),
        program: row.program.clone(),
        proposed_at: row.set.proposed_at,
        expires_at: row.set.expires_at,
    }
}

/// The one that all of its merchants use.
fn currency(repos: &dyn Repos) -> Result<Option<String>, DbFault> {
    let merchants = repos.books().merchants()?;
    let mut all: Vec<_> = merchants
        .iter()
        .map(|one| one.currency.to_string())
        .collect();
    all.dedup();
    Ok(all.pop().filter(|_| all.is_empty()))
}

fn info(
    row: &ChangeSetRow,
    mut tried: Tried,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<ChangeSetInfo, Stop> {
    let preview_hash = tried.hash(ask)?;
    hide_people(&mut tried, ask);
    Ok(ChangeSetInfo {
        about: line(row, ask),
        address: format!("{}/proposals/{}", ask.origin, row.set.id),
        preview_hash,
        changes: tried.previews,
        names: tried.names,
        currency: currency(repos)?,
    })
}

/// An agent reads about people only if it may.
fn hide_people(tried: &mut Tried, ask: &Ask<'_>) {
    if let Actor::Agent { scopes, .. } = ask.actor
        && !scopes.contains(&ApiScope::ReadPeople)
    {
        let Tried {
            names,
            about_people,
            ..
        } = tried;
        names.retain(|key, _| !about_people.contains(key));
    }
}

/// What the changes would do now. Nothing of it stays.
fn try_out(changes: &[ProposedChange], repos: &dyn Repos, ask: &Ask<'_>) -> Result<Tried, DbFault> {
    try_as(&at_their_best(ask.actor), changes, repos, ask)
}

fn try_as(
    actor: &Actor,
    changes: &[ProposedChange],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Tried, DbFault> {
    let mut tried = Tried::default();
    repos.aside(&mut |repos| {
        let ask = Ask { actor, ..*ask };
        tried = proposal::make(changes, repos, &ask)?;
        Ok(())
    })?;
    Ok(tried)
}

/// Some needs show only once a change runs, so the agent tries it as itself too.
fn is_beyond_an_agent(
    changes: &[ProposedChange],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, DbFault> {
    if !matches!(ask.actor, Actor::Agent { .. }) {
        return Ok(false);
    }
    let tried = try_as(ask.actor, changes, repos, ask)?;
    Ok(tried
        .refused
        .is_some_and(|(_, refusal)| refusal.code == ProblemCode::NeedsPerson))
}

/// The refusal of one change, with its number.
fn refusal_of(tried: &Tried) -> Result<(), Refusal> {
    let Some((number, refusal)) = &tried.refused else {
        return Ok(());
    };
    let mut refusal = refusal.clone();
    let number = i64::try_from(*number).unwrap_or_default();
    let number = Param::Number(number);
    refusal.params.insert("change".to_owned(), number);
    Err(refusal)
}

/// An agent may propose only what it was allowed to do.
fn check_scopes(changes: &[ProposedChange], actor: &Actor) -> Result<(), ProblemCode> {
    let Actor::Agent { scopes, .. } = actor else {
        return Ok(());
    };
    let granted = changes.iter().all(|change| {
        let scope = action(&change.action).and_then(|action| action.facts.scope);
        scope.is_none_or(|scope| scopes.contains(&scope))
    });
    granted.then_some(()).ok_or(ProblemCode::NotAllowed)
}

fn note(event: &DomainEvent, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    repos.events().add(event, ask.actor, ask.now)
}

impl Command for ProposeChanges {
    type Done = ChangeSetInfo;
    const FACTS: Facts = Facts {
        name: "propose_changes",
        path: "/api/v1/change-sets/propose",
        title: "Propose changes",
        description: "Checks up to 50 changes together and keeps them for someone to look at. It \
                      answers what they would do. Nothing happens until they are applied.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        let mut input = Map::new();
        input.insert("name".to_owned(), "Regulars".into());
        input.insert("color".to_owned(), "#336699".into());
        Self {
            title: "A tag for regulars".to_owned(),
            changes: vec![ProposedChange {
                action: "create_tag".to_owned(),
                input,
            }],
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ChangeSetInfo, Stop> {
        let mut form = Form::default();
        let title = form.text("title", &self.title, LONGEST_TITLE);
        form.check("changes", (1..=MOST_CHANGES).contains(&self.changes.len()));
        form.finish()?;
        check_scopes(&self.changes, ask.actor)?;
        let tried = try_out(&self.changes, repos, ask)?;
        refusal_of(&tried)?;
        let grant = match ask.actor {
            Actor::Agent { grant, .. } => Some(grant.clone()),
            Actor::Visitor | Actor::Job(_) | Actor::Person { .. } | Actor::OnSite { .. } => None,
        };
        let new = NewChangeSet {
            id: ask.new_id()?,
            title,
            grant,
            person: ask.person()?.clone(),
            changes: self.changes.clone(),
            previews: tried.previews.clone(),
            needs_person: tried.needs_person || is_beyond_an_agent(&self.changes, repos, ask)?,
            proposed_at: ask.now,
            expires_at: ask.now.saturating_add(WAITS).unwrap_or(ask.now),
        };
        repos.change_sets().propose(&new)?;
        let set = new.id.clone();
        note(&DomainEvent::ChangesProposed { set }, repos, ask)?;
        info(&visible(&new.id, repos, ask)?, tried, repos, ask)
    }
}

impl Command for PreviewChanges {
    type Done = ChangesPreview;
    const FACTS: Facts = Facts {
        name: "preview_changes",
        path: "/api/v1/change-sets/preview",
        title: "Try changes without making them",
        description: "A dry run: says what up to 50 changes would do together, or refuses them with \
                      the number of the one that cannot be made. Nothing is changed, and nothing is proposed.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            changes: ProposeChanges::example().changes,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ChangesPreview, Stop> {
        let mut form = Form::default();
        form.check("changes", (1..=MOST_CHANGES).contains(&self.changes.len()));
        form.finish()?;
        check_scopes(&self.changes, ask.actor)?;
        let mut tried = try_out(&self.changes, repos, ask)?;
        // As with a proposal: whoever may not make them learns nothing about what they name.
        refusal_of(&tried)?;
        let needs_person = tried.needs_person || is_beyond_an_agent(&self.changes, repos, ask)?;
        hide_people(&mut tried, ask);
        Ok(ChangesPreview {
            needs_person,
            changes: tried.previews,
            names: tried.names,
            currency: currency(repos)?,
        })
    }
}

impl Query for ListChangeSets {
    type Answer = ChangeSets;
    const FACTS: Facts = Facts {
        name: "list_change_sets",
        path: "/api/v1/change-sets",
        title: "Proposed changes",
        description: "What was proposed: by the program itself, by the person who asks or, for \
                      who runs the company, by anyone. The newest hundred.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ChangeSets, Stop> {
        ask.check_not_held_back()?;
        let of = match ask.actor {
            Actor::Agent { grant, .. } => Whose::Grant(grant),
            _ if sees_all(ask) => Whose::Everyone,
            Actor::Visitor | Actor::Job(_) | Actor::Person { .. } | Actor::OnSite { .. } => {
                Whose::Person(ask.person()?)
            }
        };
        let rows = repos.change_sets().change_sets(of)?;
        Ok(ChangeSets {
            items: rows.iter().map(|row| line(row, ask)).collect(),
        })
    }
}

impl Query for GetChangeSet {
    type Answer = ChangeSetInfo;
    const FACTS: Facts = Facts {
        name: "get_change_set",
        path: "/api/v1/change-sets/one",
        title: "One set of proposed changes",
        description: "What each change would do now, or did when it was applied. Send its \
                      `preview_hash` to apply them.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            change_set_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let Some(row) = repos.change_sets().change_set(&self.change_set_id)? else {
            return Ok(About::default());
        };
        Ok(About {
            owner: Some(row.set.person),
            proposed_by: row.set.grant,
            ..About::default()
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ChangeSetInfo, Stop> {
        ask.check_not_held_back()?;
        let row = visible(&self.change_set_id, repos, ask)?;
        let is_open = state(&row, ask) == ChangeSetState::Open;
        let tried = if is_open {
            try_out(&row.set.changes, repos, ask)?
        } else {
            proposal::kept(&row.set.previews, repos)?
        };
        let mut info = info(&row, tried, repos, ask)?;
        info.preview_hash = info.preview_hash.filter(|_| is_open);
        Ok(info)
    }
}

impl Command for ApplyChanges {
    type Done = ChangesApplied;
    const FACTS: Facts = Facts {
        name: "apply_changes",
        path: "/api/v1/change-sets/apply",
        title: "Make the proposed changes",
        description: "Makes all the changes of a set, or none. Those that reach clients, or need a \
                      new sign-in, only a person can apply: give them the `address` of the set.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    // Each change asks for its own permission, and an agent is stopped at those that need more.
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            change_set_id: Id::example(1),
            preview_hash: "the-hash-of-what-was-seen".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let Some(row) = repos.change_sets().change_set(&self.change_set_id)? else {
            return Ok(About::default());
        };
        Ok(About {
            owner: Some(row.set.person),
            // Of what a person proposed, an agent does not even learn that much.
            needs_person: row.set.needs_person && row.set.grant.is_some(),
            proposed_by: row.set.grant,
            ..About::default()
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ChangesApplied, Stop> {
        ask.check_not_held_back()?;
        let row = undecided(&self.change_set_id, repos, ask)?;
        if row.set.needs_person && matches!(ask.actor, Actor::Agent { .. }) {
            return Err(ProblemCode::NeedsPerson.into());
        }
        let tried = proposal::make(&row.set.changes, repos, ask)?;
        refusal_of(&tried)?;
        if tried.hash(ask)?.as_ref() != Some(&self.preview_hash) {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        let set = row.set.id;
        decide(&set, ChangeSetState::Applied, &tried, repos, ask)?;
        note(&DomainEvent::ChangesApplied { set }, repos, ask)?;
        Ok(ChangesApplied {
            answers: tried.answers,
        })
    }
}

fn decide(
    set: &Id<ChangeSet>,
    state: ChangeSetState,
    tried: &Tried,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let decision = Decision {
        state,
        by: ask.person()?,
        at: ask.now,
        previews: &tried.previews,
    };
    Ok(repos.change_sets().decide(set, &decision)?)
}

impl Command for RefuseChanges {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "refuse_changes",
        path: "/api/v1/change-sets/refuse",
        title: "Drop the proposed changes",
        description: "Closes a set of changes without making any of them.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            change_set_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let Some(row) = repos.change_sets().change_set(&self.change_set_id)? else {
            return Ok(About::default());
        };
        Ok(About {
            owner: Some(row.set.person),
            proposed_by: row.set.grant,
            ..About::default()
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        ask.check_not_held_back()?;
        let row = undecided(&self.change_set_id, repos, ask)?;
        let tried = proposal::kept(&row.set.previews, repos)?;
        let set = row.set.id;
        decide(&set, ChangeSetState::Refused, &tried, repos, ask)?;
        note(&DomainEvent::ChangesRefused { set }, repos, ask)?;
        Ok(Done {})
    }
}
