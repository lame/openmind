//! A/B tests on the studio's own pages: what staff do with them.

use jiff::SignedDuration;
use openmind_contract::experiments::{
    CancelExperiment, ChangeExperiment, CreateExperiment, DecideExperiment, ExperimentCreated,
    ExperimentGoal, ExperimentInfo, ExperimentVerdict, Experiments, PauseExperiment,
    StartExperiment, VersionChance, VersionContent, VersionDraft, VersionInfo,
};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::experiment::{
    Chance, ExperimentRules, ExperimentState, ExperimentStep, Verdict, VersionCounts,
    check_versions, judge,
};
use openmind_core::id::{Experiment, Id};
use openmind_core::sign_in::after;
use openmind_core::slug::Slug;
use openmind_core::split::Bps;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::experiments::{ExperimentRow, VersionRow};
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{kept, makes};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::{Form, LONGEST_NAME};

const LONGEST_HEADING: usize = 200;
const LONGEST_TEXT: usize = 2_000;
const LONGEST_BUTTON: usize = 60;
const MOST_GOAL_DAYS: u8 = 60;
/// How long the marks of its visitors are kept after a test.
const KEPT_AFTER: SignedDuration = SignedDuration::from_hours(24 * 30);

fn note(row: &ExperimentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let event = DomainEvent::ExperimentChanged {
        experiment: row.id.clone(),
        state: row.state,
    };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

fn chance(chance: Chance) -> VersionChance {
    VersionChance {
        version_id: chance.version,
        best_bps: chance.best.get(),
    }
}

/// How long it has run, or ran. Missing before the first start.
pub(super) fn days_of(row: &ExperimentRow, ask: &Ask<'_>) -> Option<u16> {
    let ended = row.ended_at.unwrap_or(ask.now);
    let days = ended.duration_since(row.started_at?).as_hours() / 24;
    Some(u16::try_from(days).unwrap_or(u16::MAX))
}

/// What the counts say so far.
pub(super) fn judged(row: &ExperimentRow, ask: &Ask<'_>) -> Option<Verdict> {
    let days = days_of(row, ask)?;
    let counts: Vec<_> = row
        .versions
        .iter()
        .map(|version| VersionCounts {
            version: version.id.clone(),
            seen: version.seen,
            goals: version.goals,
        })
        .collect();
    Some(judge(&counts, days, &ExperimentRules::default()))
}

fn verdict(row: &ExperimentRow, ask: &Ask<'_>) -> Option<ExperimentVerdict> {
    Some(match judged(row, ask)? {
        Verdict::TooEarly {
            more_visitors_needed,
            more_days_needed,
        } => ExperimentVerdict::TooEarly {
            more_visitors_needed,
            more_days_needed,
        },
        Verdict::Leaning { chances } => ExperimentVerdict::Leaning {
            chances: chances.into_iter().map(chance).collect(),
        },
        Verdict::Winner { chance: winner } => ExperimentVerdict::Winner {
            chance: chance(winner),
        },
        Verdict::NoRealDifference => ExperimentVerdict::NoRealDifference,
    })
}

fn info(row: ExperimentRow, ask: &Ask<'_>) -> ExperimentInfo {
    let verdict = verdict(&row, ask);
    let version = |version: VersionRow| VersionInfo {
        version_id: version.id,
        name: version.name,
        is_present: version.is_present,
        share_bps: version.share.get(),
        content: version.content,
        seen: version.seen,
        goals: version.goals,
    };
    ExperimentInfo {
        verdict,
        experiment_id: row.id,
        name: row.name,
        slot: row.slot.as_str().to_owned(),
        goal: row.goal,
        goal_days: row.goal_days,
        state: row.state,
        moves: row.moves,
        versions: row.versions.into_iter().map(version).collect(),
        winner_id: row.winner,
        started_at: row.started_at,
        ended_at: row.ended_at,
        version: row.version,
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListExperiments {}

impl Query for ListExperiments {
    type Answer = Experiments;
    const FACTS: Facts = Facts {
        name: "list_experiments",
        path: "/api/v1/marketing/experiments",
        title: "A/B tests",
        description: "The tests, the newest first, with who saw which version, how many reached the goal, and what the counts say so far.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Experiments, Stop> {
        let rows = repos.experiments().list()?.into_iter();
        Ok(Experiments {
            items: rows.map(|row| info(row, ask)).collect(),
        })
    }
}

/// What a person says about a test.
struct Said<'a> {
    name: &'a str,
    slot: &'a str,
    goal_days: u8,
    versions: &'a [VersionDraft],
}

struct Described {
    name: String,
    slot: Slug,
    versions: Vec<VersionRow>,
}

fn checked(said: &Said<'_>, ask: &Ask<'_>) -> Result<Described, Stop> {
    let mut form = Form::default();
    let name = form.text("name", said.name, LONGEST_NAME);
    let slot = form.read::<Slug>("slot", said.slot);
    form.check("goal_days", (1..=MOST_GOAL_DAYS).contains(&said.goal_days));
    let shares: Vec<_> = said
        .versions
        .iter()
        // A share over the whole is over the whole for all of them together, too.
        .map(|draft| (draft.is_present, Bps::new(draft.share_bps)))
        .filter_map(|(is_present, share)| Some((is_present, share.ok()?)))
        .collect();
    let fits = shares.len() == said.versions.len() && check_versions(&shares).is_ok();
    form.check("versions", fits);
    let mut versions = Vec::new();
    for (draft, (is_present, share)) in said.versions.iter().zip(shares) {
        versions.push(VersionRow {
            id: ask.new_id()?,
            name: form.text("versions.name", &draft.name, LONGEST_NAME),
            is_present,
            share,
            content: read_content(&mut form, &draft.content),
            seen: 0,
            goals: 0,
        });
    }
    form.finish()?;
    Ok(Described {
        name,
        slot: slot?,
        versions,
    })
}

fn read_content(form: &mut Form, typed: &VersionContent) -> VersionContent {
    VersionContent {
        heading: form.maybe_text("versions.heading", &typed.heading, LONGEST_HEADING),
        text: form.lines("versions.text", &typed.text, LONGEST_TEXT),
        button: form.maybe_text("versions.button", &typed.button, LONGEST_BUTTON),
        link: form.web_address("versions.link", typed.link.as_deref()),
    }
}

fn example_versions() -> Vec<VersionDraft> {
    let version = |name: &str, is_present, heading: &str| VersionDraft {
        name: name.to_owned(),
        is_present,
        share_bps: 5_000,
        content: VersionContent {
            heading: heading.to_owned(),
            ..VersionContent::default()
        },
    };
    vec![
        version("As it is", true, "Yoga by the harbour"),
        version("First class", false, "Your first class is on us"),
    ]
}

impl Command for CreateExperiment {
    type Done = ExperimentCreated;
    const FACTS: Facts = Facts {
        name: "create_experiment",
        path: "/api/v1/marketing/experiments/create",
        title: "Make an A/B test",
        description: "Makes a test of two to four versions of one part of the site. Nobody sees it before it is started. Prices cannot be tested.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            name: "Heading of the home page".to_owned(),
            slot: "home-heading".to_owned(),
            goal: ExperimentGoal::Clicked,
            goal_days: 7,
            versions: example_versions(),
            moves: false,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ExperimentCreated, Stop> {
        let said = Said {
            name: &self.name,
            slot: &self.slot,
            goal_days: self.goal_days,
            versions: &self.versions,
        };
        let described = checked(&said, ask)?;
        let row = ExperimentRow {
            id: ask.new_id()?,
            name: described.name,
            slot: described.slot,
            goal: self.goal,
            goal_days: self.goal_days,
            state: ExperimentState::Draft,
            moves: self.moves,
            winner: None,
            started_at: None,
            ended_at: None,
            version: 1,
            versions: described.versions,
        };
        repos.experiments().add(&row)?;
        note(&row, repos, ask)?;
        Ok(ExperimentCreated {
            experiment_id: row.id,
        })
    }
}

fn experiment(id: &Id<Experiment>, version: u32, repos: &dyn Repos) -> Result<ExperimentRow, Stop> {
    let row = repos.experiments().get(id)?;
    let row = row.ok_or(ProblemCode::NotFound)?;
    if row.version != version {
        return Err(ProblemCode::ChangedMeanwhile.into());
    }
    Ok(row)
}

fn save(row: &ExperimentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    kept(repos.experiments().change(row)?)?;
    note(row, repos, ask)?;
    Ok(Done {})
}

fn step(row: &mut ExperimentRow, step: ExperimentStep) -> Result<(), ProblemCode> {
    let state = row.state.after(step);
    row.state = state.ok_or(ProblemCode::WrongMoment)?;
    Ok(())
}

impl Command for ChangeExperiment {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_experiment",
        path: "/api/v1/marketing/experiments/change",
        title: "Change an A/B test",
        description: "Replaces everything about a test that was never started. After the start its versions stay as they are, or its counts would mean nothing.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            experiment_id: Id::example(1),
            name: "Heading of the home page".to_owned(),
            slot: "home-heading".to_owned(),
            goal: ExperimentGoal::Clicked,
            goal_days: 14,
            versions: example_versions(),
            moves: false,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = experiment(&self.experiment_id, self.version, repos)?;
        if row.state != ExperimentState::Draft {
            return Err(ProblemCode::WrongMoment.into());
        }
        let said = Said {
            name: &self.name,
            slot: &self.slot,
            goal_days: self.goal_days,
            versions: &self.versions,
        };
        let described = checked(&said, ask)?;
        repos
            .experiments()
            .set_versions(&row.id, &described.versions)?;
        let row = ExperimentRow {
            name: described.name,
            slot: described.slot,
            goal: self.goal,
            goal_days: self.goal_days,
            moves: self.moves,
            ..row
        };
        save(&row, repos, ask)
    }
}

impl Command for StartExperiment {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "start_experiment",
        path: "/api/v1/marketing/experiments/start",
        title: "Start an A/B test",
        description: "Shows the versions to visitors, or goes on after a pause. One test at a time for each part of the site.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Publish),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            experiment_id: Id::example(1),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        approves()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut row = experiment(&self.experiment_id, self.version, repos)?;
        step(&mut row, ExperimentStep::Start)?;
        let there = repos.experiments().at_slot(&row.slot)?;
        let is_taken = there.is_some_and(|other| other.id != row.id && other.state.is_going_on());
        if is_taken {
            return Err(Refusal::fields(&[("slot", FieldCode::Taken)]).into());
        }
        row.started_at = row.started_at.or(Some(ask.now));
        save(&row, repos, ask)
    }
}

/// A test is of the whole company, because every studio may share the site.
fn approves() -> Need {
    Need::CanSomewhere(Permission::MarketingApprove)
}

impl Command for PauseExperiment {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "pause_experiment",
        path: "/api/v1/marketing/experiments/pause",
        title: "Pause an A/B test",
        description: "Shows everyone what was there before, and counts no new visitors.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            experiment_id: Id::example(1),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut row = experiment(&self.experiment_id, self.version, repos)?;
        step(&mut row, ExperimentStep::Pause)?;
        save(&row, repos, ask)
    }
}

impl Command for DecideExperiment {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "decide_experiment",
        path: "/api/v1/marketing/experiments/decide",
        title: "End an A/B test with a winner",
        description: "Ends the test and shows everyone the version that was picked, until another test runs in that place.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Publish),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            experiment_id: Id::example(1),
            winner_id: Id::example(1),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        approves()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut row = experiment(&self.experiment_id, self.version, repos)?;
        if !row.versions.iter().any(|one| one.id == self.winner_id) {
            return Err(ProblemCode::NotFound.into());
        }
        step(&mut row, ExperimentStep::Decide)?;
        row.winner = Some(self.winner_id.clone());
        end(row, repos, ask)
    }
}

impl Command for CancelExperiment {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "cancel_experiment",
        path: "/api/v1/marketing/experiments/cancel",
        title: "Cancel an A/B test",
        description: "Ends the test without a winner. Everyone sees what was there before.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            experiment_id: Id::example(1),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut row = experiment(&self.experiment_id, self.version, repos)?;
        step(&mut row, ExperimentStep::Cancel)?;
        end(row, repos, ask)
    }
}

/// Also plans the day on which the marks of its visitors are deleted.
fn end(mut row: ExperimentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    row.ended_at = Some(ask.now);
    let run_after = after(ask.now, KEPT_AFTER);
    let effect = NewEffect {
        id: ask.new_id()?,
        once_key: format!("forget_visitors:{}", row.id),
        lane: format!("experiment:{}", row.id),
        effect: Effect::ForgetVisitors(row.id.clone()),
        merchant: None,
        run_after,
        give_up_at: after(run_after, KEPT_AFTER),
    };
    repos.effects().add(&effect, ask.now)?;
    save(&row, repos, ask)
}
