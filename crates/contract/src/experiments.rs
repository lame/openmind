//! A/B tests on the studio's own pages.

use jiff::Timestamp;
use openmind_core::experiment::ExperimentState;
use openmind_core::id::{Experiment, ExperimentVersion, Id};
use openmind_core::looks::WebAddress;
use openmind_core::slug::Slug;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Lines, Typed, Within, or_blank};

/// What a visitor should do. The page says when it happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExperimentGoal {
    /// The button or link of the tested part.
    Clicked,
    ScheduleSeen,
}

/// The words of one version. A page that brings its own words leaves them empty, and goes by the
/// name of the version.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VersionContent {
    #[serde(default)]
    pub heading: Line<0, 200>,
    #[serde(default)]
    pub text: Lines<0, 2000>,
    #[serde(default)]
    pub button: Line<0, 60>,
    /// Where the button leads, beginning with `https://`.
    #[serde(default, deserialize_with = "or_blank")]
    pub link: Option<Typed<WebAddress>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VersionDraft {
    pub name: Line<1, 80>,
    /// What is there today. Exactly one version is, and it is shown whenever something is wrong.
    pub is_present: bool,
    /// The part of the visitors who see it, in hundredths of a percent. At least 1,000.
    pub share_bps: u16,
    #[serde(default)]
    pub content: VersionContent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateExperiment {
    pub name: Line<1, 80>,
    /// The name of the tested part of the site, such as `home-heading`. Small letters and dashes.
    pub slot: Typed<Slug>,
    pub goal: ExperimentGoal,
    /// How long after seeing it the goal still counts.
    pub goal_days: Within<u8, 1, 60>,
    /// Two to four.
    pub versions: Vec<VersionDraft>,
    /// Whether more visitors see the better version, day by day. Each keeps at least 10%. Without
    /// it the shares stay, and the answer comes sooner.
    #[serde(default)]
    pub moves: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExperimentCreated {
    pub experiment_id: Id<Experiment>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeExperiment {
    pub experiment_id: Id<Experiment>,
    pub name: Line<1, 80>,
    pub slot: Typed<Slug>,
    pub goal: ExperimentGoal,
    pub goal_days: Within<u8, 1, 60>,
    pub versions: Vec<VersionDraft>,
    #[serde(default)]
    pub moves: bool,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartExperiment {
    pub experiment_id: Id<Experiment>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PauseExperiment {
    pub experiment_id: Id<Experiment>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DecideExperiment {
    pub experiment_id: Id<Experiment>,
    /// From now on everyone sees this one.
    pub winner_id: Id<ExperimentVersion>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelExperiment {
    pub experiment_id: Id<Experiment>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Experiments {
    pub items: Vec<ExperimentInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExperimentInfo {
    pub experiment_id: Id<Experiment>,
    pub name: String,
    pub slot: String,
    pub goal: ExperimentGoal,
    pub goal_days: u8,
    pub state: ExperimentState,
    /// Whether the shares move to the better version each day.
    pub moves: bool,
    pub versions: Vec<VersionInfo>,
    /// Missing before the first start.
    pub verdict: Option<ExperimentVerdict>,
    pub winner_id: Option<Id<ExperimentVersion>>,
    #[schemars(with = "Option<String>")]
    pub started_at: Option<Timestamp>,
    #[schemars(with = "Option<String>")]
    pub ended_at: Option<Timestamp>,
    /// To send with the next change.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VersionInfo {
    pub version_id: Id<ExperimentVersion>,
    pub name: String,
    pub is_present: bool,
    pub share_bps: u16,
    pub content: VersionContent,
    /// Visitors who had it on their screen.
    pub seen: u32,
    /// How many of them reached the goal in time.
    pub goals: u32,
}

/// How long a test will take while its shares stay. One whose shares move can take longer. What is left out is taken from an earlier test of the same part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForeseeExperiment {
    pub slot: Typed<Slug>,
    pub goal: ExperimentGoal,
    /// The part of the visitors who see the version that is shown least, in hundredths of a percent.
    pub least_share_bps: u16,
    #[serde(default)]
    pub visitors_a_week: Option<u32>,
    /// How many of the visitors reach the goal today, in hundredths of a percent.
    #[serde(default)]
    pub rate_bps: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExperimentOutlook {
    /// What it was worked out with. Missing when nobody said it and no earlier test knows.
    pub visitors_a_week: Option<u32>,
    pub rate_bps: Option<u16>,
    /// Whether an earlier test of the same part filled in one of them.
    pub is_from_earlier: bool,
    /// The smallest change of the rate that would be found, as a part of it.
    pub lift_bps: u16,
    /// Missing when a number is, or when it would never show.
    pub days: Option<u32>,
    /// Whether it ends within three months. Longer than that it is not worth it.
    pub is_worth_it: bool,
}

/// What the counts say so far.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "says", rename_all = "snake_case")]
pub enum ExperimentVerdict {
    TooEarly {
        /// Over all versions together.
        more_visitors_needed: u32,
        more_days_needed: u16,
    },
    Leaning {
        chances: Vec<VersionChance>,
    },
    Winner {
        chance: VersionChance,
    },
    NoRealDifference,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VersionChance {
    pub version_id: Id<ExperimentVersion>,
    /// That this version is the best of all, in hundredths of a percent.
    pub best_bps: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VersionChoice {
    /// Missing when there is nothing to choose for this part. The page then shows what it has.
    pub chosen: Option<ChosenVersion>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChosenVersion {
    pub experiment_id: Id<Experiment>,
    pub version_id: Id<ExperimentVersion>,
    pub name: String,
    pub content: VersionContent,
    /// Whether to say when it was seen.
    pub is_counted: bool,
}

/// A visitor had the tested part on their screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteVersionSeen {
    pub experiment_id: Id<Experiment>,
    /// The one that was shown. The shares may have moved since it was chosen, so without it a
    /// visitor can be counted for another one.
    #[serde(default)]
    pub version_id: Option<Id<ExperimentVersion>>,
    /// A random id that the site made for this browser, of 16 to 64 letters, digits and dashes.
    pub visitor: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteGoalReached {
    pub goal: ExperimentGoal,
    pub visitor: String,
}
