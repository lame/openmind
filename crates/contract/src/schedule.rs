//! What is held when, where and by whom.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::civil::Time;
use openmind_core::id::{
    AppointmentOption, Booking, ClientPlace, CourseRun, Id, Person, Room, Series, Service, Session,
    Studio,
};
use openmind_core::schedule::{Day, SessionState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Typed, Within, or_blank};

/// What a studio holds, by time. At most 62 days at once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSchedule {
    pub studio_id: Id<Studio>,
    /// A day, such as `2027-01-05`.
    pub from: Typed<Date>,
    /// The last day, included.
    pub to: Typed<Date>,
    #[serde(default)]
    pub service_id: Option<Id<Service>>,
    #[serde(default)]
    pub instructor_id: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Schedule {
    /// The studio's clock, which `day` and `time` are of.
    pub time_zone: String,
    pub items: Vec<PublicSession>,
}

/// One time as everyone sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PublicSession {
    pub session_id: Id<Session>,
    pub service_id: Id<Service>,
    /// The course it is a part of. `list_courses` says whether it can be booked by itself.
    pub course_run_id: Option<Id<CourseRun>>,
    pub when: When,
    /// Missing while nobody was chosen, or when they do not want to be public.
    pub instructor_id: Option<Id<Person>>,
    pub room: Option<String>,
    pub online: bool,
    /// Places left in the room.
    pub places_left: u32,
    pub online_places_left: u32,
    /// Shown, so nobody comes for nothing.
    pub cancelled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct When {
    #[schemars(with = "String")]
    pub starts_at: Timestamp,
    #[schemars(with = "String")]
    pub ends_at: Timestamp,
    #[schemars(with = "String")]
    pub day: Date,
    /// Such as `09:30`.
    pub time: String,
}

/// The same for staff, with what is not public.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetOfficeSchedule {
    pub studio_id: Id<Studio>,
    pub from: Typed<Date>,
    pub to: Typed<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OfficeSchedule {
    pub time_zone: String,
    pub items: Vec<OfficeSession>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OfficeSession {
    pub session_id: Id<Session>,
    pub service_id: Id<Service>,
    pub when: When,
    pub plan: Plan,
    pub state: SessionState,
    pub cancelled_reason: Option<String>,
    /// How many have a place, in the room and online.
    pub booked: u32,
    /// Of these, how many places are only kept for a while: until they are paid, or until whoever
    /// waited takes one.
    pub kept: u32,
    pub waiting: u32,
    /// Whether clients get an email if it is changed or cancelled now: the business is live, and it is
    /// not over.
    pub clients_are_told: bool,
    pub series_id: Option<Id<Series>>,
    pub course_run_id: Option<Id<CourseRun>>,
    /// Set for a private session. It is moved with `move_appointment_for_client`.
    pub appointment_option_id: Option<Id<AppointmentOption>>,
    /// Someone changed it apart from its series.
    pub changed: bool,
    /// To send with the next change.
    pub version: u32,
    /// Set when it is at the client's place.
    pub client_place_id: Option<Id<ClientPlace>>,
    /// Who has a private session. Only for whoever may see who comes to it: everyone else, and an agent that may not read about people, gets nothing here.
    pub client: Option<SessionClient>,
}

/// Who has a private session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SessionClient {
    pub booking_id: Id<Booking>,
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
}

/// How something is held. A session has it, and so does a series.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    /// On the studio's clock, such as `09:30`.
    pub time: Typed<Time>,
    pub minutes: Within<u32, 5, 1440>,
    /// How many people can come. Never more than fit in the room.
    pub capacity: Within<u32, 0, 10_000>,
    /// How many people can join from elsewhere.
    #[serde(default)]
    pub online_capacity: Within<u32, 0, 10_000>,
    #[serde(default)]
    pub room_id: Option<Id<Room>>,
    #[serde(default)]
    pub instructor_id: Option<Id<Person>>,
}

/// Plans one time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateSession {
    pub studio_id: Id<Studio>,
    pub service_id: Id<Service>,
    pub day: Typed<Date>,
    pub plan: Plan,
    /// Only staff see it until it is opened.
    #[serde(default)]
    pub draft: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SessionCreated {
    pub session_id: Id<Session>,
}

/// Changes one time. If it belongs to a series, the series leaves alone what was changed here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeSession {
    pub studio_id: Id<Studio>,
    pub session_id: Id<Session>,
    pub day: Typed<Date>,
    pub plan: Plan,
    pub version: u32,
}

/// Shows a draft to everyone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenSession {
    pub studio_id: Id<Studio>,
    pub session_id: Id<Session>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelSession {
    pub studio_id: Id<Studio>,
    pub session_id: Id<Session>,
    /// For staff.
    #[serde(default)]
    pub reason: Line<0, 300>,
}

/// The days of a series.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Repeats {
    #[schemars(length(min = 1))]
    pub days: Vec<Day>,
    /// 1 is every week, 2 is every second week.
    pub every_weeks: Within<u8, 1, 8>,
    /// The last day it can be held. Without one, it goes on until someone ends it.
    #[serde(default, deserialize_with = "or_blank")]
    pub until: Option<Typed<Date>>,
}

/// Plans something for certain days of the week, from a day on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateSeries {
    pub studio_id: Id<Studio>,
    pub service_id: Id<Service>,
    pub from: Typed<Date>,
    pub repeats: Repeats,
    pub plan: Plan,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SeriesCreated {
    pub series_id: Id<Series>,
    /// How many times are in the schedule now. More follow as time goes on.
    pub sessions: u32,
}

/// Changes a series from a day on. What was before keeps its shape.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeSeries {
    pub studio_id: Id<Studio>,
    pub series_id: Id<Series>,
    /// A day after today. In the days of the series as it is now: what is planned on it or later changes.
    pub from: Typed<Date>,
    pub repeats: Repeats,
    pub plan: Plan,
    /// Moves every time by so many days, from -6 to 6, so that Fridays become Thursdays and everyone keeps their booking. `repeats` is then as it is after the move, also its last day.
    #[serde(default)]
    #[schemars(range(min = -6, max = 6))]
    pub shift_days: i32,
    pub version: u32,
}

/// Takes what comes after a day out of the schedule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndSeries {
    pub studio_id: Id<Studio>,
    pub series_id: Id<Series>,
    /// The last day it can be held. Today or later.
    pub last_day: Typed<Date>,
    pub version: u32,
}

/// The series of a studio that still go on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListSeries {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SeriesList {
    pub items: Vec<SeriesInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SeriesInfo {
    pub series_id: Id<Series>,
    pub service_id: Id<Service>,
    #[schemars(with = "String")]
    pub from: Date,
    pub repeats: Repeats,
    pub plan: Plan,
    /// To send with the next change.
    pub version: u32,
}

/// How much a change of a series from a day on reaches.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSeriesReach {
    pub studio_id: Id<Studio>,
    pub series_id: Id<Series>,
    /// A day after today.
    pub from: Typed<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SeriesReach {
    /// Times that are planned and not cancelled.
    pub sessions: u32,
    /// Places that are taken in them, counted like `booked` of a session.
    pub bookings: u32,
    /// People who wait for a place in them, each counted once.
    pub waiting: u32,
}
