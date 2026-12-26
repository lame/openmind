//! Asking for a private session, for times that nobody can take by themselves.

use jiff::Timestamp;
use openmind_core::appointment::request::RequestState;
use openmind_core::id::{
    AppointmentOption, AppointmentRequest, ClientPlace, Id, Pass, Person, Studio,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::schedule::When;

/// Asks the studio for a time. It holds nothing until the studio answers. Asking again for the same
/// thing replaces what was asked before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RequestAppointment {
    pub studio_id: Id<Studio>,
    pub appointment_option_id: Id<AppointmentOption>,
    /// Nothing means anyone.
    #[serde(default)]
    pub instructor_id: Option<Id<Person>>,
    /// Someone the caller looks after. Without it, the caller.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    /// When it could begin. Without any, the message must say it.
    #[serde(default)]
    #[schemars(length(max = 5), with = "Vec<String>")]
    pub times: Vec<Timestamp>,
    /// Such as "Tuesday mornings are best".
    #[serde(default)]
    #[schemars(length(max = 1000))]
    pub message: String,
    /// Where, if the option is held at the client's place. One of the client's own places.
    #[serde(default)]
    pub client_place_id: Option<Id<ClientPlace>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AppointmentRequested {
    pub request_id: Id<AppointmentRequest>,
    /// How long the studio has to answer.
    #[schemars(with = "String")]
    pub expires_at: Timestamp,
}

/// What the person who asks, or someone they look after, has asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyRequests {
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

/// A time that the studio keeps for the client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OfferedTime {
    pub when: When,
    /// The studio's clock, which `when` is of.
    pub time_zone: String,
    /// Who it would be with, if the company shows them.
    pub instructor_id: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RequestInfo {
    pub request_id: Id<AppointmentRequest>,
    pub studio_id: Id<Studio>,
    pub appointment_option_id: Id<AppointmentOption>,
    /// Whom the client asked for. Nothing means anyone.
    pub instructor_id: Option<Id<Person>>,
    #[schemars(with = "Vec<String>")]
    pub times: Vec<Timestamp>,
    pub message: String,
    pub state: RequestState,
    pub offer: Option<OfferedTime>,
    /// What the studio wrote with its answer.
    pub note: String,
    #[schemars(with = "String")]
    pub asked_at: Timestamp,
    /// Until when the one whose turn it is can answer.
    #[schemars(with = "String")]
    pub expires_at: Timestamp,
    pub version: u32,
    /// Set when it is at the client's place.
    pub client_place_id: Option<Id<ClientPlace>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Requests {
    /// The newest first.
    pub items: Vec<RequestInfo>,
}

/// What clients of one studio have asked for and is not settled. Instructors see what is for them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListOpenRequests {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OpenRequest {
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    pub request: RequestInfo,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OpenRequests {
    /// The one that waits the longest first.
    pub items: Vec<OpenRequest>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum RequestAnswer {
    /// Any time at which the instructor and a room are free. It is kept for a day.
    Offer {
        #[schemars(with = "String")]
        starts_at: Timestamp,
        instructor_id: Id<Person>,
    },
    Decline,
}

/// Answers a request. A new answer replaces the last one, until the client has taken it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnswerRequest {
    pub studio_id: Id<Studio>,
    pub request_id: Id<AppointmentRequest>,
    pub answer: RequestAnswer,
    /// The client reads it with the answer.
    #[serde(default)]
    #[schemars(length(max = 1000))]
    pub note: String,
}

/// Takes the time that the studio offered. It is booked like any other. If the studio changed the
/// offer meanwhile it is refused, so nobody says yes to a time they did not see.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AcceptOffer {
    pub request_id: Id<AppointmentRequest>,
    /// Of the request, as it was read.
    pub version: u32,
    /// Without it, the best one.
    #[serde(default)]
    pub pass_id: Option<Id<Pass>>,
}

/// Takes a request back, or says no to what the studio offered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WithdrawRequest {
    pub request_id: Id<AppointmentRequest>,
}
