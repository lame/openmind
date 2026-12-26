//! Booking a place, for clients and for the front desk.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::booking::policy::BookingPolicy;
use openmind_core::booking::{Attendance, BookingState};
use openmind_core::id::{Booking, Id, Merchant, Pass, Person, Service, Session, Studio};
use openmind_core::pass::{PassProblem, PassState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::problem::ProblemCode;
use crate::schedule::When;

/// Books a place, or takes one that was offered. Doing it twice books it once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BookSession {
    pub session_id: Id<Session>,
    /// Someone the caller looks after. Without it, the caller.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    /// Without it, in the room if there is one.
    #[serde(default)]
    pub attendance: Option<Attendance>,
    /// Without it, the pass that ends first.
    #[serde(default)]
    pub pass_id: Option<Id<Pass>>,
    /// Wait in line if it is full.
    #[serde(default)]
    pub wait: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookingMade {
    pub booking_id: Id<Booking>,
    pub state: BookingState,
    /// The place is kept until then. It must be paid before.
    #[schemars(with = "Option<String>")]
    pub kept_until: Option<Timestamp>,
}

/// Whether the caller, or someone they look after, can book, and how it would be paid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetBookingOptions {
    pub session_id: Id<Session>,
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    #[serde(default)]
    pub attendance: Option<Attendance>,
}

/// What booking would do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Outlook {
    UsesPass,
    PayAtDesk,
    PayNow,
    /// It is full, and there is a line to wait in.
    CanWait,
    /// There is a booking. `state` says which.
    Booked,
    /// `problem` says why.
    NotPossible,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookingOptions {
    pub outlook: Outlook,
    pub state: Option<BookingState>,
    pub booking_id: Option<Id<Booking>>,
    pub problem: Option<ProblemCode>,
    /// The first moment to book, when it is too early now.
    #[schemars(with = "Option<String>")]
    pub opens_at: Option<Timestamp>,
    /// The pass that would be used.
    pub pass_id: Option<Id<Pass>>,
    /// Every pass of the person, and whether it can be used here.
    pub passes: Vec<PassChoice>,
    /// The last moment to cancel for free.
    #[schemars(with = "String")]
    pub cancel_until: Timestamp,
    /// Whether a later cancel still uses up the visit.
    pub late_cancel_costs_visit: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PassChoice {
    pub pass: PassInfo,
    /// Why it cannot be used. Nothing when it can.
    pub problem: Option<PassProblem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PassInfo {
    pub pass_id: Id<Pass>,
    /// By language.
    pub name: BTreeMap<String, String>,
    pub state: PassState,
    /// Visits left. Nothing when there is no limit.
    pub left: Option<u32>,
    /// Visits it had at first.
    pub granted: Option<u32>,
    /// The last good day, once it is known.
    #[schemars(with = "Option<String>")]
    pub until: Option<Date>,
}

/// Cancels a booking of the caller or of someone they look after. Also leaves a waitlist, and turns
/// down an offered place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelBooking {
    pub booking_id: Id<Booking>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookingCancelled {
    pub state: BookingState,
    /// The visit was given back to the pass it came from.
    pub visit_returned: bool,
}

/// What the caller, or someone they look after, has booked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyBookings {
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

/// The same of any client, for staff.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClientBookings {
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Bookings {
    /// The soonest first.
    pub coming: Vec<Visit>,
    /// The latest first, at most 50.
    pub past: Vec<Visit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Visit {
    pub booking_id: Id<Booking>,
    pub session_id: Id<Session>,
    pub service_id: Id<Service>,
    pub studio_id: Id<Studio>,
    pub when: When,
    /// The studio's clock, which `when` is of.
    pub time_zone: String,
    pub attendance: Attendance,
    pub state: BookingState,
    #[schemars(with = "Option<String>")]
    pub kept_until: Option<Timestamp>,
    pub payment: Payment,
    /// The studio cancelled it.
    pub session_cancelled: bool,
    #[schemars(with = "String")]
    pub cancel_until: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Payment {
    Pass,
    Order,
    /// Still to be paid.
    Open,
    /// There is nothing to pay, such as while waiting.
    NotNeeded,
}

/// The passes of the caller, or of someone they look after.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyPasses {
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

/// The same of any client, for staff.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClientPasses {
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Passes {
    pub items: Vec<PassInfo>,
}

/// What staff want when there is no place left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WhenFull {
    #[default]
    Refuse,
    Wait,
    /// Book one more than there are places.
    AddPlace,
}

/// Books a place for a client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BookForClient {
    pub studio_id: Id<Studio>,
    pub session_id: Id<Session>,
    pub person_id: Id<Person>,
    #[serde(default)]
    pub attendance: Option<Attendance>,
    /// Without it, the pass that ends first. Without any pass, they pay at the desk.
    #[serde(default)]
    pub pass_id: Option<Id<Pass>>,
    /// Leave their passes alone. They pay at the desk.
    #[serde(default)]
    pub pays_at_desk: bool,
    #[serde(default)]
    pub when_full: WhenFull,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelForClient {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
    /// Give the visit back, however late it is.
    #[serde(default)]
    pub forgive: bool,
}

/// Who comes to a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetRoster {
    pub studio_id: Id<Studio>,
    pub session_id: Id<Session>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Roster {
    /// By family name. Those who wait stand last, in the order of the line.
    pub items: Vec<RosterLine>,
    /// Whether people can be checked in now.
    pub check_in_open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RosterLine {
    pub booking_id: Id<Booking>,
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    pub attendance: Attendance,
    pub state: BookingState,
    pub payment: Payment,
    /// They have been to nothing here before.
    pub first_visit: bool,
}

/// Someone came.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckIn {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UndoCheckIn {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
}

/// Someone did not come. The studio's rules say what becomes of the visit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MarkNoShow {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
}

/// Lets a late cancel or a no-show pass, and gives the visit back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForgiveBooking {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
}

/// Pays a booking that is still open with a pass of the client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UsePass {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
    /// Without it, the pass that ends first.
    #[serde(default)]
    pub pass_id: Option<Id<Pass>>,
}

/// What a studio decided about bookings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetBookingRules {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookingRules {
    pub rules: BookingPolicy,
    /// To send with the next change.
    pub version: u32,
}

/// Replaces them. What is left out gets its usual value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetBookingRules {
    pub studio_id: Id<Studio>,
    pub rules: BookingPolicy,
    pub version: u32,
}

/// From now on this merchant runs on Openmind: its clients can book.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GoLive {
    /// It may be left out when the company has only one.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
}
