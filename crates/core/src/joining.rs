//! Two records of one person become one.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Why two records cannot be joined, or not yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Obstacle {
    /// The one that would go has a role, or has taught. What staff did stays under their own name.
    WorksHere,
    /// One looks after the other, so they are two people.
    Family,
    /// Nobody could say which sign-in opens the joined record.
    BothSignIn,
    /// Each has a membership of the same kind that has not ended.
    SameMembership,
    /// A payment or a refund of one of them is not settled, or a card is being saved.
    PaymentUnderWay,
    /// Each has a saved card at the same merchant.
    BothHaveCards,
    /// Each is in the same session.
    SameSession,
    SameCourse,
    /// Each waits for an answer to the same request.
    SameRequest,
    /// Staff keep one of them out, and the one that stays works here. Joined, a colleague would be
    /// kept out by it, or an owner, and by someone who may not do that.
    KeptOut,
}

/// What two records have in common, so they may be of one person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Alike {
    /// An email or a phone number, and the first name.
    Address,
    /// The whole name, and no different day of birth.
    Name,
}
