//! Asking for a substitute, saying yes or no, and agreeing to whoever said yes.

use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::substitutes::{
    AnswerSubstitute, AskForSubstitute, DecideSubstitute, StopSubstitute, SubstituteAnswered,
    SubstituteAsked,
};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Person, Studio, Substitution};
use openmind_core::substitute::SubstituteState;
use openmind_ports::decide::About;
use openmind_ports::effects::SubstituteNews;
use openmind_ports::repos::Repos;
use openmind_ports::repos::schedule::SessionRow;
use openmind_ports::repos::substitutes::SubstitutionRow;

use super::{
    ask_around, can_give, free, given_to, hand_over, is_to_come, let_go_of_taker, live, managers,
    moved, note, over, policy, reopen, runs_it, warn_in_time,
};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::booking::sees_who_comes;
use crate::form::Form;
use crate::plan::{check_free_for_class, edits};
use crate::telling::substitutes::tell;

const LONGEST_NOTE: usize = 500;

fn works_there(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::ScheduleView, Scope::Studio(studio.clone()))
}

/// What is looked for in this studio, with its session. One in another studio is not there.
fn sought(
    substitution: &Id<Substitution>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<Option<(SubstitutionRow, SessionRow)>, Stop> {
    let Some(row) = repos.substitutes().substitution(substitution)? else {
        return Ok(None);
    };
    let session = repos.schedule().session(&row.session)?;
    let session = session.filter(|session| session.studio == *studio);
    Ok(session.map(|session| (row, session)))
}

/// It is their own class, or they run the place.
fn check_may_ask(
    instructor: Option<&Id<Person>>,
    studio: &Id<Studio>,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if instructor == Some(ask.person()?) || runs_it(studio, ask) {
        return Ok(());
    }
    Err(ProblemCode::NotAllowed.into())
}

impl Command for AskForSubstitute {
    type Done = SubstituteAsked;
    const FACTS: Facts = Facts {
        name: "ask_for_substitute",
        path: "/api/v1/substitutes/ask",
        title: "Look for a substitute",
        description: "Asks everyone who can give a class, and is free then, to take it over. Instructors can do it for their own classes. Whoever was planned stays in the schedule until someone says yes.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            session_id: Id::example(1),
            note: String::new(),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::in_session(&self.session_id, &self.studio_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SubstituteAsked, Stop> {
        let mut form = Form::default();
        let note = form.lines("note", &self.note, LONGEST_NOTE);
        form.finish()?;
        let session = repos.schedule().session(&self.session_id)?;
        let session = session.filter(|session| session.studio == self.studio_id);
        let session = session.ok_or(ProblemCode::NotFound)?;
        check_may_ask(session.staging.instructor.as_ref(), &self.studio_id, ask)?;
        if !is_to_come(&session, ask.now) {
            return Err(ProblemCode::NotOpen.into());
        }
        if repos
            .substitutes()
            .live_substitution(&session.id)?
            .is_some()
        {
            return Err(ProblemCode::AlreadyThere.into());
        }
        let starts_at = session.slot.starts_at;
        let row = SubstitutionRow {
            id: ask.new_id()?,
            session: session.id.clone(),
            instructor: session.staging.instructor.clone(),
            asked_by: ask.person()?.clone(),
            taken_by: None,
            state: SubstituteState::Open,
            note,
            starts_at,
            warn_at: policy(&self.studio_id, repos)?.warn_at(ask.now, starts_at),
            warned_at: None,
            asked_at: ask.now,
            settled_at: None,
            version: 0,
        };
        let row = moved(row, repos, ask)?;
        let asked = ask_around(&row, &session, repos, ask)?;
        Ok(SubstituteAsked {
            substitution_id: row.id,
            asked,
        })
    }
}

/// They can give it at all. Whether they are free is asked when they get it.
fn check_can_give(
    person: &Id<Person>,
    session: &SessionRow,
    repos: &dyn Repos,
) -> Result<(), Stop> {
    let may = can_give(session, repos)?.contains(person);
    may.then_some(())
        .ok_or_else(|| ProblemCode::NotAllowed.into())
}

fn say_no(
    person: &Id<Person>,
    row: &SubstitutionRow,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SubstituteState, Stop> {
    repos.substitutes().add_no(&row.id, person, ask.now)?;
    if row.taken_by.as_ref() == Some(person) {
        // They had said yes.
        reopen(row, session, repos, ask)?;
        return Ok(SubstituteState::Open);
    }
    if row.state == SubstituteState::Open && free(row, session, repos, ask.now)?.is_empty() {
        warn_in_time(row, true, repos, ask)?;
    }
    // Its version stays, because a yes of someone else is as good as before.
    note(row, repos, ask)?;
    Ok(row.state)
}

fn row_now(row: &SubstitutionRow, repos: &dyn Repos) -> Result<SubstitutionRow, Stop> {
    let row = repos.substitutes().substitution(&row.id)?;
    Ok(row.ok_or(ProblemCode::NotFound)?)
}

fn say_yes(
    person: &Id<Person>,
    row: &SubstitutionRow,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SubstituteState, Stop> {
    if row.state != SubstituteState::Open {
        return Err(ProblemCode::SomeoneSaidYes.into());
    }
    let rules = policy(&session.studio, repos)?;
    let agrees_too = ask.actor.meets(&edits(&session.studio)).is_ok();
    if agrees_too || SubstituteState::after_yes(rules) == SubstituteState::Found {
        hand_over(row, person, session, repos, ask)?;
        return Ok(SubstituteState::Found);
    }
    check_free_for_class(&given_to(session, person), Some(session), repos, ask.now)?;
    let waiting = SubstitutionRow {
        taken_by: Some(person.clone()),
        state: SubstituteState::Waiting,
        ..row.clone()
    };
    let waiting = moved(waiting, repos, ask)?;
    for manager in managers(&session.studio, repos)? {
        let news = (&waiting, SubstituteNews::Waiting);
        tell(&manager, news, session, repos, ask)?;
    }
    Ok(SubstituteState::Waiting)
}

impl Command for AnswerSubstitute {
    type Done = SubstituteAnswered;
    const FACTS: Facts = Facts {
        name: "answer_substitute",
        path: "/api/v1/substitutes/answer",
        title: "Say whether I can give a class",
        description: "Says yes or no to a class that needs a substitute, for the person who asks. The first yes takes it, or waits for a manager if the studio wants that.",
        from: CalledFrom::OwnPages,
        // Whether they can come is theirs to say.
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            substitution_id: Id::example(1),
            yes: true,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        works_there(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let there = About::at(Scope::Studio(self.studio_id.clone()));
        Ok(
            match sought(&self.substitution_id, &self.studio_id, repos)? {
                Some((_, session)) => About {
                    leads: can_give(&session, repos)?,
                    ..there
                },
                None => there,
            },
        )
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SubstituteAnswered, Stop> {
        let (row, session) = live(&self.substitution_id, &self.studio_id, repos, ask.now)?;
        let person = ask.person()?;
        check_can_give(person, &session, repos)?;
        // The time they saw is the one they answer for. That someone else said no changes nothing.
        let state = if self.yes {
            check_seen(&row, self.version)?;
            say_yes(person, &row, &session, repos, ask)?
        } else {
            say_no(person, &row, &session, repos, ask)?
        };
        Ok(SubstituteAnswered { state })
    }
}

fn check_seen(row: &SubstitutionRow, version: u32) -> Result<(), Stop> {
    (row.version == version)
        .then_some(())
        .ok_or_else(|| ProblemCode::ChangedMeanwhile.into())
}

impl Command for DecideSubstitute {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "decide_substitute",
        path: "/api/v1/substitutes/decide",
        title: "Agree to a substitute",
        description: "Gives a class to whoever said yes, and tells its clients. Or goes on looking without them.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            substitution_id: Id::example(1),
            accept: true,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let (row, session) = live(&self.substitution_id, &self.studio_id, repos, ask.now)?;
        check_seen(&row, self.version)?;
        let taker = row.taken_by.clone().ok_or(ProblemCode::WrongMoment)?;
        if self.accept {
            // They may have left meanwhile, or give something else by now.
            check_can_give(&taker, &session, repos)?;
            hand_over(&row, &taker, &session, repos, ask)?;
            return Ok(Done {});
        }
        repos.substitutes().add_no(&row.id, &taker, ask.now)?;
        reopen(&row, &session, repos, ask)?;
        let now = row_now(&row, repos)?;
        let_go_of_taker(&row, &now, &session, repos, ask)?;
        Ok(Done {})
    }
}

impl Command for StopSubstitute {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "stop_substitute",
        path: "/api/v1/substitutes/stop",
        title: "Stop looking for a substitute",
        description: "Nobody is looked for any more, and whoever was planned gives the class. Instructors can do it for their own classes.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            substitution_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let sought = sought(&self.substitution_id, &self.studio_id, repos)?;
        let instructor = sought.and_then(|(row, _)| row.instructor);
        Ok(About {
            leads: instructor.into_iter().collect(),
            ..About::at(Scope::Studio(self.studio_id.clone()))
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let (row, session) = live(&self.substitution_id, &self.studio_id, repos, ask.now)?;
        check_may_ask(row.instructor.as_ref(), &self.studio_id, ask)?;
        over(&row, &session, repos, ask)?;
        Ok(Done {})
    }
}
