//! What a studio offers: a kind of class, course or private session.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ServiceKind {
    /// Each time is booked on its own.
    Class,
    /// Several times that are joined as a whole.
    Course,
    Workshop,
    /// A private session.
    Appointment,
    /// A room for someone else's event.
    Rental,
}

/// Where people take part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    InPerson,
    OnlineOneToOne,
    OnlineGroup,
    /// Some in the room, some online.
    Hybrid,
}
