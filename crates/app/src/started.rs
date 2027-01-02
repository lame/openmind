//! Long forms that are filled in step by step. What was typed is kept after each step, so that someone
//! can go on later, also on another device.

use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::started::{
    DropStarted, KeepStarted, StartedForm, StartedForms, StartedKept,
};
use openmind_core::access::Need;
use openmind_core::id::{Id, Person};
use openmind_core::started::{Answers, KEPT_FOR, Procedure, fits};
use openmind_ports::repos::started::StartedRow;
use openmind_ports::repos::{Repos, Saved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::Form;

/// Only whoever works here has long forms, and each sees only their own. What a form says is checked
/// when it is finished, together with whether they may do that.
fn whose<'a>(ask: &'a Ask<'_>) -> Result<&'a Id<Person>, Stop> {
    let person = ask.person()?;
    ask.check_not_held_back()?;
    if !ask.actor.works_here() {
        return Err(ProblemCode::NotAllowed.into());
    }
    Ok(person)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListStarted {}

impl Query for ListStarted {
    type Answer = StartedForms;
    const FACTS: Facts = Facts {
        name: "list_started_forms",
        path: "/api/v1/started",
        title: "Forms that I began",
        description: "The long forms that the caller began and has not finished, with what stands in their fields and the step to go on with.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<StartedForms, Stop> {
        let rows = repos.started().of(whose(ask)?)?.into_iter();
        let items = rows.map(|row| StartedForm {
            procedure: row.procedure,
            about: row.about,
            step: row.step,
            answers: row.answers,
            version: row.version,
            kept_at: row.kept_at,
        });
        Ok(StartedForms {
            items: items.collect(),
        })
    }
}

impl Command for KeepStarted {
    type Done = StartedKept;
    const FACTS: Facts = Facts {
        name: "keep_started_form",
        path: "/api/v1/started/keep",
        title: "Keep a form for later",
        description: "Keeps what stands in the fields of a long form that is not finished, for the caller alone. It changes nothing of the studio.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            procedure: Procedure::Product,
            about: "".into(),
            step: 2.into(),
            answers: Answers::from([("copy.name".to_owned(), vec!["Ten visits".to_owned()])]),
            version: 0,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<StartedKept, Stop> {
        let person = whose(ask)?;
        let mut form = Form::default();
        let about = form.words("about", &self.about);
        let step = form.take("step", &self.step);
        form.finish()?;
        if !fits(&self.answers) {
            return Err(Refusal::fields(&[("answers", FieldCode::TooLong)]).into());
        }
        let row = StartedRow {
            procedure: self.procedure,
            about,
            step: step?,
            answers: self.answers.clone(),
            version: self.version,
            kept_at: ask.now,
        };
        if repos.started().keep(person, &row)? == Saved::SomeoneElseChangedIt {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        Ok(StartedKept {
            version: self.version.saturating_add(1),
        })
    }
}

impl Command for DropStarted {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "drop_started_form",
        path: "/api/v1/started/drop",
        title: "Throw a form away",
        description: "Forgets a long form of the caller that was finished, or that they do not want any more.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            procedure: Procedure::Product,
            about: "".into(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = whose(ask)?;
        let mut form = Form::default();
        let about = form.words("about", &self.about);
        form.finish()?;
        // One that is gone already is as it should be.
        repos
            .started()
            .drop_one(person, self.procedure, &about, self.version)?;
        Ok(Done {})
    }
}

/// The last step of a form that was kept. Its key begins with what it finishes, such as
/// `finish:course:3:stu_1:` and then something random. What the form was for and the end of it are
/// one change, so neither another try nor another device makes it a second time.
pub(crate) fn finish(repos: &dyn Repos, ask: &Ask<'_>, key: &str) -> Result<(), Stop> {
    let Some(named) = key.strip_prefix("finish:") else {
        return Ok(());
    };
    let Some((procedure, version, about)) = parts_of(named) else {
        return Err(ProblemCode::NeedsIdempotencyKey.into());
    };
    let person = whose(ask)?;
    match repos
        .started()
        .drop_one(person, procedure, about, version)?
    {
        Saved::Yes => Ok(()),
        Saved::SomeoneElseChangedIt => Err(ProblemCode::ChangedMeanwhile.into()),
    }
}

fn parts_of(named: &str) -> Option<(Procedure, u32, &str)> {
    let mut parts = named.splitn(4, ':');
    let procedure = serde_json::from_value(parts.next()?.into()).ok()?;
    let version = parts.next()?.parse().ok()?;
    let about = parts.next()?;
    parts.next().map(|_| (procedure, version, about))
}

/// Nobody goes on with what is this old.
pub(crate) fn forget_old(
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), openmind_ports::database::DbFault> {
    let before = ask.now.checked_sub(KEPT_FOR).unwrap_or(ask.now);
    repos.started().forget_started(before)
}
