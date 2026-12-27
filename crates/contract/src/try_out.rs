//! What only a try-out studio answers.

use jiff::Timestamp;
use openmind_core::id::{Id, Studio};
use serde::{Deserialize, Serialize};

use crate::schedule::PublicSession;
use crate::site_facts::SiteFacts;

/// What anyone can read at a real studio, to fill an empty try-out studio with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FillTryOut {
    pub facts: SiteFacts,
    pub schedules: Vec<StudioSchedule>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioSchedule {
    pub studio_id: Id<Studio>,
    pub items: Vec<PublicSession>,
}

/// The newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TryOutMails {
    pub items: Vec<TryOutMailInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TryOutMailInfo {
    pub to: String,
    pub subject: String,
    pub text: String,
    pub sent_at: Timestamp,
}
