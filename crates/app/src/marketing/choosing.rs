//! A/B tests as the site sees them: which version to show, and what the visitor did.

use jiff::SignedDuration;
use openmind_contract::experiments::{
    ChosenVersion, ExperimentGoal, NoteGoalReached, NoteVersionSeen, VersionChoice,
};
use openmind_contract::me::Done;
use openmind_contract::problem::FieldCode;
use openmind_core::access::{Actor, ApiScope, Need};
use openmind_core::experiment::{
    Assignment, Draw, ExperimentState, TestFacts, VersionFacts, assign,
};
use openmind_core::id::{Experiment, ExperimentVersion, Id};
use openmind_core::keys::Purpose;
use openmind_core::sign_in::after;
use openmind_core::slug::Slug;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::experiments::{ExperimentRow, Moment, Unit, VersionRow};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::Form;

const VISITOR_LETTERS: std::ops::RangeInclusive<usize> = 16..=64;
const EXAMPLE_VISITOR: &str = "3f1c9a52-7d0e-4b7c-9a55-1f2e3d4c5b6a";

fn check_visitor(visitor: &str) -> Result<(), Refusal> {
    let fits = |letter: u8| letter.is_ascii_alphanumeric() || letter == b'-';
    if VISITOR_LETTERS.contains(&visitor.len()) && visitor.bytes().all(fits) {
        return Ok(());
    }
    Err(Refusal::fields(&[("visitor", FieldCode::WrongForm)]))
}

/// Who works here looks at the site often, and would spoil the counts.
pub fn is_staff(repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    match ask.actor {
        Actor::Person { roles, .. } => Ok(!roles.is_empty()),
        // On the studio's website they are a client like any other, but still work here.
        Actor::OnSite { person, .. } => Ok(!repos.people().roles(person)?.is_empty()),
        Actor::Visitor | Actor::Agent { .. } | Actor::Job(_) => Ok(false),
    }
}

/// The visitor in this test: a mark that says nothing to anyone without the root key.
struct Mark {
    hash: String,
    draw: Draw,
}

impl Mark {
    fn of(experiment: &Id<Experiment>, visitor: &str, ask: &Ask<'_>) -> Self {
        let text = format!("{experiment}:{visitor}");
        let root = &ask.secrets.root;
        Self {
            draw: Draw::of(root.mark(Purpose::ExperimentDraw, &text)),
            hash: root.mark_text(Purpose::ExperimentDraw, &text),
        }
    }

    fn unit<'a>(&'a self, experiment: &'a Id<Experiment>) -> Unit<'a> {
        Unit {
            experiment,
            hash: &self.hash,
        }
    }
}

fn facts(row: &ExperimentRow) -> TestFacts {
    let version = |version: &VersionRow| VersionFacts {
        id: version.id.clone(),
        is_present: version.is_present,
        share: version.share,
    };
    TestFacts {
        state: row.state,
        versions: row.versions.iter().map(version).collect(),
    }
}

/// The version this visitor is counted under. `None` when they are not part of the test.
fn counted_under(
    row: &ExperimentRow,
    visitor: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<Id<ExperimentVersion>>, Stop> {
    let mark = Mark::of(&row.id, visitor, ask);
    let before = repos.experiments().unit(mark.unit(&row.id))?;
    let stored = before.as_ref().map(|unit| &unit.version);
    Ok(match assign(&facts(row), mark.draw, stored) {
        Some(Assignment::In { version }) => Some(version),
        Some(Assignment::Out { .. }) | None => None,
    })
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChooseVersion {
    /// The name of the part of the site.
    pub slot: String,
    /// A random id that the site made for this browser, of 16 to 64 letters, digits and dashes.
    /// Leave it out for someone who did not agree to such an id. They see what was there before the
    /// test, and are not counted.
    #[serde(default)]
    pub visitor: Option<String>,
}

impl Query for ChooseVersion {
    type Answer = VersionChoice;
    const FACTS: Facts = Facts {
        name: "choose_version",
        path: "/api/v1/public/experiments/choose",
        title: "Which version to show",
        description: "The version of a part of the site that this visitor sees. Once it was seen, always the same one. Nothing is chosen where no test was made; the page then shows what it has.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {
            slot: "home-heading".to_owned(),
            visitor: Some(EXAMPLE_VISITOR.to_owned()),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<VersionChoice, Stop> {
        let mut form = Form::default();
        let slot = form.read::<Slug>("slot", &self.slot)?;
        let is_staff = is_staff(repos, ask)?;
        let visitor = self.visitor.as_deref().filter(|_| !is_staff);
        visitor.map_or(Ok(()), check_visitor)?;
        let Some(row) = repos.experiments().at_slot(&slot)? else {
            return Ok(VersionChoice { chosen: None });
        };
        let counted = match visitor {
            Some(visitor) => counted_under(&row, visitor, repos, ask)?,
            None => None,
        };
        let is_counted = counted.is_some();
        let shown = counted.as_ref().or(row.winner.as_ref());
        let version = row.versions.iter().find(|version| match shown {
            Some(shown) => version.id == *shown,
            None => version.is_present,
        });
        Ok(VersionChoice {
            chosen: version.map(|version| ChosenVersion {
                experiment_id: row.id.clone(),
                version_id: version.id.clone(),
                name: version.name.clone(),
                content: version.content.clone(),
                is_counted,
            }),
        })
    }
}

fn now(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Moment, Stop> {
    let day = repos.company().time_zone()?.day(ask.now);
    Ok(Moment { at: ask.now, day })
}

impl Command for NoteVersionSeen {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "note_version_seen",
        path: "/api/v1/public/experiments/seen",
        title: "A tested part was seen",
        description: "Counts a visitor once, when the tested part was on their screen. Say which version was shown.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            experiment_id: Id::example(1),
            version_id: Some(Id::example(1)),
            visitor: EXAMPLE_VISITOR.to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    /// Says nothing about what it did not count, because the page can do nothing about it.
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        check_visitor(&self.visitor)?;
        let row = repos.experiments().get(&self.experiment_id)?;
        let is_staff = is_staff(repos, ask)?;
        let running = row.filter(|row| row.state == ExperimentState::Running && !is_staff);
        let Some(row) = running else {
            return Ok(Done {});
        };
        let mark = Mark::of(&row.id, &self.visitor, ask);
        let unit = mark.unit(&row.id);
        if repos.experiments().unit(unit)?.is_some() {
            return Ok(Done {});
        }
        // Who is in the test stays the same when its shares move, so only the version can differ.
        if let Some(drawn) = counted_under(&row, &self.visitor, repos, ask)? {
            let mut ids = row.versions.iter().map(|version| &version.id);
            let shown = ids.find(|id| Some(*id) == self.version_id.as_ref());
            let version = shown.cloned().unwrap_or(drawn);
            let now = now(repos, ask)?;
            repos.experiments().note_seen(unit, &version, now)?;
        }
        Ok(Done {})
    }
}

impl Command for NoteGoalReached {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "note_goal_reached",
        path: "/api/v1/public/experiments/goal",
        title: "A visitor reached a goal",
        description: "Counts the goal once for each test with this goal that the visitor saw before and in time.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            goal: ExperimentGoal::Clicked,
            visitor: EXAMPLE_VISITOR.to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        check_visitor(&self.visitor)?;
        for row in repos.experiments().going_on(self.goal)? {
            let mark = Mark::of(&row.id, &self.visitor, ask);
            let unit = mark.unit(&row.id);
            let Some(seen) = repos.experiments().unit(unit)? else {
                continue;
            };
            let window = SignedDuration::from_hours(i64::from(row.goal_days).saturating_mul(24));
            if seen.goal_at.is_none() && ask.now <= after(seen.seen_at, window) {
                let now = now(repos, ask)?;
                repos.experiments().note_goal(unit, &seen.version, now)?;
            }
        }
        Ok(Done {})
    }
}
