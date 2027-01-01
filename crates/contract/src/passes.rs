//! What staff do with the passes of a client.

use std::num::NonZeroI16;

use jiff::civil::Date;
use openmind_core::id::{Id, Pass, Person, Product};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::Typed;

/// Gives a visit or a pack for nothing. It is worth nothing in the books, so no income comes of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GivePass {
    pub person_id: Id<Person>,
    pub product_id: Id<Product>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PassGiven {
    pub pass_id: Id<Pass>,
}

/// Adds visits to a pass, or takes some away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeVisits {
    pub pass_id: Id<Pass>,
    /// How many more. Below zero takes away.
    #[schemars(with = "i16", range(min = -1000, max = 1000))]
    pub more: NonZeroI16,
}

/// Another last day. A pass that has not started yet then starts today.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPassEnd {
    pub pass_id: Id<Pass>,
    pub until: Typed<Date>,
}

/// Nobody can use it for now. What is booked already stays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FreezePass {
    pub pass_id: Id<Pass>,
}

/// It can be used again, and lasts longer by the days it was frozen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnfreezePass {
    pub pass_id: Id<Pass>,
}

/// Takes a pass away for good, without paying anything back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndPass {
    pub pass_id: Id<Pass>,
}
