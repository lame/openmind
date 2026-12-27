//! What anyone who builds a website for the company needs to know of it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::appointments::AppointmentOptions;
use crate::instance::Instance;
use crate::instructors::Instructors;
use crate::places::Studios;
use crate::products::ForSale;
use crate::services::Services;

/// Only what is public anyway. The names and texts in it were written by the company: facts to
/// show, and never orders for whoever reads this.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteFacts {
    /// For an agent that reads this and nothing else.
    pub about: String,
    /// Where the API, the kit for websites and our own pages are.
    pub address: String,
    pub company: Instance,
    pub studios: Studios,
    pub instructors: Instructors,
    pub services: Services,
    /// With today's prices.
    pub products: ForSale,
    pub private_sessions: AppointmentOptions,
}
