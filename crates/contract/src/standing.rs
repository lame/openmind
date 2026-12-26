//! Standing times: the same private session every week, for as long as it lasts.

use jiff::civil::Date;
use openmind_core::id::{AppointmentOption, ClientPlace, Id, Person, StandingTime, Studio};
use openmind_core::schedule::Day;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Gives a client the same time every week, or every few weeks. Each session can be moved or
/// cancelled without touching the others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartStandingTime {
    pub studio_id: Id<Studio>,
    pub appointment_option_id: Id<AppointmentOption>,
    pub instructor_id: Id<Person>,
    pub person_id: Id<Person>,
    /// The first day, such as `2027-01-05`. It also says which day of the week it is.
    pub from: String,
    /// On the studio's clock, such as `09:30`.
    pub time: String,
    /// 1 is every week.
    #[schemars(range(min = 1, max = 8))]
    pub every_weeks: u8,
    /// The last day it can be. Nothing means until someone ends it.
    #[serde(default)]
    pub until: Option<String>,
    /// Where, if the option is held at the client's place. One of the client's own places.
    #[serde(default)]
    pub client_place_id: Option<Id<ClientPlace>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StandingTimeStarted {
    pub standing_id: Id<StandingTime>,
    /// How many are booked already. More follow four weeks ahead.
    pub sessions: u32,
    /// Days of the next four months on which it cannot be, because something else is planned.
    #[schemars(with = "Vec<String>")]
    pub not_free: Vec<Date>,
}

/// Ends a standing time. What was booked after the last day is cancelled at no cost.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndStandingTime {
    pub studio_id: Id<Studio>,
    pub standing_id: Id<StandingTime>,
    /// Today at the earliest.
    pub last_day: String,
    pub version: u32,
}

/// The standing times of a studio that go on. Instructors see their own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListStandingTimes {
    pub studio_id: Id<Studio>,
}

/// Those of the person who asks, or of someone they look after.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyStandingTimes {
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StandingTimeInfo {
    pub standing_id: Id<StandingTime>,
    pub studio_id: Id<Studio>,
    pub appointment_option_id: Id<AppointmentOption>,
    /// Who it is with. A client learns it if the company shows them.
    pub instructor_id: Option<Id<Person>>,
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    pub weekday: Day,
    pub time: String,
    /// The studio's clock, which `time` is of.
    pub time_zone: String,
    pub every_weeks: u8,
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "Option<String>")]
    pub until: Option<Date>,
    /// To send with the next change.
    pub version: u32,
    /// Set when it is at the client's place.
    pub client_place_id: Option<Id<ClientPlace>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StandingTimes {
    pub items: Vec<StandingTimeInfo>,
}
