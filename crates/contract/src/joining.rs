//! Two records of one person become one.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::joining::{Alike, Obstacle};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::people::{ContactAddress, PersonLine};

/// Shows two records beside each other, and what stands in the way of joining them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CompareRecords {
    /// The one that would stay.
    pub keep_id: Id<Person>,
    /// The one that would go into it.
    pub other_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RecordsCompared {
    pub keep: RecordSide,
    pub other: RecordSide,
    /// With none, they can be joined.
    pub obstacles: Vec<Obstacle>,
    /// One of them has a card, credit, a pass, a membership, answers to forms or someone to look
    /// after. Then it takes `passes.adjust` too.
    pub takes_manager: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a page shows all of them at once"
)]
pub struct RecordSide {
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    /// `YYYY-MM-DD`.
    pub born_on: Option<String>,
    pub archived: bool,
    pub contacts: Vec<ContactAddress>,
    #[schemars(with = "String")]
    pub since: Timestamp,
    pub signs_in: bool,
    /// Bookings of what is still to come.
    pub coming: u32,
    /// Visits that took place, here and in the system before this one.
    pub visits: u32,
    /// Passes that count.
    pub passes: u32,
    /// Memberships that have not ended.
    pub memberships: u32,
    pub has_credit: bool,
    /// It does not go along. The one that stays keeps its own only if the other does not sign in.
    pub has_card: bool,
}

/// Moves all that one record has to the other. It cannot be undone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JoinRecords {
    /// The one that stays, with its name.
    pub keep_id: Id<Person>,
    /// The one that goes into it. From then on it only points there.
    pub other_id: Id<Person>,
}

/// Records that may be of the same person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListDoubles {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Doubles {
    /// The surest first, and at most a hundred.
    pub items: Vec<Double>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Double {
    /// The older record.
    pub one: PersonLine,
    pub two: PersonLine,
    pub alike: Alike,
}

/// Says that two records are of different people, so the list leaves them out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeepApart {
    pub one_id: Id<Person>,
    pub two_id: Id<Person>,
}
