//! Notes that staff keep about a client.

use jiff::Timestamp;
use openmind_core::id::{Id, Note, Person, Studio};
use openmind_core::note::Audience;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The notes about a client that the person who asks may read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListNotes {
    /// Where the person who asks works. Notes themselves count for the whole company.
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Notes {
    /// The pinned ones first, and of each the newest first.
    pub items: Vec<NoteInfo>,
    /// Some more are there that the person who asks may not read. It is not said to a program.
    pub some_hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NoteInfo {
    pub note_id: Id<Note>,
    pub content: NoteContent,
    /// Who wrote it.
    #[schemars(with = "Option<String>")]
    pub author: Option<String>,
    #[schemars(with = "String")]
    pub written_at: Timestamp,
    /// Whether the person who asks may change or remove it.
    pub can_change: bool,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteContent {
    #[schemars(length(min = 1, max = 2000))]
    pub text: String,
    pub audience: Audience,
    /// It says something about the client's health. The desk and programs never read it.
    pub sensitive: bool,
    /// It shows when the client is checked in.
    pub pinned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WriteNote {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    pub content: NoteContent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NoteWritten {
    pub note_id: Id<Note>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeNote {
    pub studio_id: Id<Studio>,
    pub note_id: Id<Note>,
    pub content: NoteContent,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveNote {
    pub studio_id: Id<Studio>,
    pub note_id: Id<Note>,
}
