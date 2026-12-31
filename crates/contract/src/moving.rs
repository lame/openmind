//! Moving a studio between hosts: what the old and new instances are asked, and what they answer.

use jiff::Timestamp;
use openmind_core::id::{Backup, Id, Person};
use openmind_core::moving::{MoveFault, MoveReport, NewState, OldState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::me::Done;
use crate::sign_in::Token;

/// Brings the proof that someone has the ticket, where the new instance is, and the hash of its
/// claim.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveTake {
    pub take: Token,
    pub origin: String,
    pub claim_hash: String,
}

/// The root key, sealed under the ticket's wrap key. The one answer that carries it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoveTaken {
    pub sealed_root: String,
    pub root_key_name: String,
}

/// Where the move stands on the old instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMove {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoveState {
    pub state: OldState,
    /// The owner who made the ticket.
    pub made_by: Option<Id<Person>>,
    #[schemars(with = "Option<String>")]
    pub made_at: Option<Timestamp>,
    /// The address of the owner who made the ticket, where emails go to them.
    pub email_to: Option<String>,
    /// Where emails go from.
    pub email_from: Option<String>,
    /// The studio's language, for the test email of a move.
    pub locale: Option<String>,
    /// The address that took the ticket.
    pub taken_by: Option<String>,
    #[schemars(with = "Option<String>")]
    pub taken_at: Option<Timestamp>,
    /// When the ticket or the claim ends.
    #[schemars(with = "Option<String>")]
    pub ends_at: Option<Timestamp>,
    pub release: Option<String>,
    /// The number of migrations the database has seen.
    pub migrations: u32,
    pub root_key_name: Option<String>,
    pub stop: Option<MoveStopped>,
    /// Only a backup that was checked.
    pub newest_backup: Option<MoveBackedUp>,
    pub is_backing_up: bool,
    /// Staff who may work here and can sign in only with a passkey.
    pub passkey_only_people: Vec<String>,
    pub heard_live: bool,
    /// Names of variables that are set at Cloudflare and not in the app, so they do not travel.
    pub settings_at_cloudflare: Vec<String>,
}

/// Makes a ticket for whoever sets up the new instance. Shown once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MakeMoveTicket {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoveTicketMade {
    /// The text to copy to the new instance.
    pub ticket: Token,
    #[schemars(with = "String")]
    pub ends_at: Timestamp,
}

/// Ends the ticket until the old instance stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndMove {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoveStopped {
    pub number: String,
    #[schemars(with = "String")]
    pub until: Timestamp,
    #[schemars(with = "Option<String>")]
    pub stopped_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoveBackedUp {
    pub id: Id<Backup>,
    #[schemars(with = "String")]
    pub began_at: Timestamp,
}

/// Asks for a backup, as the upkeep door does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveBackup {}

/// Lists the bucket, 500 names at a time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMoveNames {
    /// The opaque cursor of the page before.
    pub cursor: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoveNames {
    pub items: Vec<MoveObject>,
    /// The opaque cursor for the next page, if there is one.
    pub cursor: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoveObject {
    pub name: String,
    pub size_bytes: u64,
    /// The checksum that the bucket gives.
    pub etag: String,
}

/// Reads one object of the bucket. Never what is under `upkeep/`, and of `backups/` only the one
/// that was asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMoveObject {
    pub name: String,
}

/// Stops all work, with the number of this stop (16 random bytes).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveStop {
    pub number: String,
}

/// Goes on as before. Refused once the old instance gave over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveLetGo {
    pub number: String,
}

/// The last step: names this stop and the backup that was begun after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveGiveOver {
    pub number: String,
    pub backup_id: Id<Backup>,
}

/// What the old instance keeps while it stands still, for the new one to carry out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoveGivenOver {
    pub noes: Vec<MoveNo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoveNo {
    pub kind: MoveNoKind,
    /// What makes it one for each person or phone number.
    pub about: String,
    pub request: serde_json::Value,
    #[schemars(with = "String")]
    pub at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MoveNoKind {
    Email,
    Text,
}

/// Asks the other side of a move whether it is there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveAsksOther {
    pub question: String,
    pub from: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoveOtherAnswer {
    pub proof: String,
    pub stands: OldOrNew,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OldOrNew {
    Works,
    Shut,
    Moved,
    Arrived,
}

impl OldOrNew {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Works => "works",
            Self::Shut => "shut",
            Self::Moved => "moved",
            Self::Arrived => "arrived",
        }
    }
}

/// The new instance works, so the old one may be deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveLive {}

/// A new instance is given the old address and the sealed claim.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveBegin {
    pub from: String,
    /// This instance's own address.
    pub address: String,
    pub claim: Token,
}

/// Rehearses the copy, and sends the test email from this address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveRehearse {
    /// Where emails will come from. `None`: this instance sends none.
    pub email_from: Option<String>,
}

/// Makes the move for good.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveGo {
    /// The code in the test email, if one was sent.
    pub email_code: Option<String>,
}

/// How the move stands on the new instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveStands {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoveStanding {
    pub from: String,
    pub state: NewState,
    pub email_from: Option<String>,
    pub is_email_confirmed: bool,
    pub report: Option<MoveReport>,
    pub fault: Option<MoveFault>,
    pub tries: u32,
    pub files: u64,
    pub bytes: u64,
    pub backup: Option<Id<Backup>>,
    /// When the move last showed a sign of life.
    #[schemars(with = "String")]
    pub last_seen_at: Timestamp,
}

/// What the old and new side answer when nothing else is asked for.
pub type MoveDone = Done;
