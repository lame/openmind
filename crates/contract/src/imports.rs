//! Bringing a studio over from another system.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{Id, Import, Merchant, Person, StoredFile, Studio};
use openmind_core::import::columns::{Columns, Field, Wanted};
use openmind_core::import::plan::{Compared, Count, ImportState, Layout};
use openmind_core::import::{
    ImportPart, ImportSource, NameDecision, NameKind, PastOutcome, Trouble, Verdict,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;

/// Begins to bring a studio over. A merchant can do it once, before it is live.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartImport {
    /// Where the classes of the old system are held. Its merchant gets the money.
    pub studio_id: Id<Studio>,
    pub source: ImportSource,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportStarted {
    pub import_id: Id<Import>,
}

/// Begins to take in a CSV file. Its bytes follow in parts, one after the other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartImportFile {
    pub import_id: Id<Import>,
    #[schemars(length(min = 1, max = 200))]
    pub name: String,
    #[schemars(range(min = 1, max = 2_000_000_000))]
    pub bytes: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportFileStarted {
    pub file_id: Id<StoredFile>,
    /// How long each part is, but for the last one.
    pub part_bytes: u32,
    pub parts: u32,
}

/// Says what a file is about and which column holds what, or takes the file away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetImportFile {
    pub file_id: Id<StoredFile>,
    /// Without it, the file is taken away.
    pub layout: Option<Layout>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportWork {
    /// Reads the new files and finds out what will become of each row. Changes nothing yet. A file
    /// about something replaces all that earlier files said about it.
    Read,
    /// Brings over what was read. Nobody is charged or told anything.
    Apply,
    /// Removes all that the import made.
    Undo,
    /// After the move: lets the first bills of the memberships go out.
    StartBilling,
    /// After the move, while the first bills wait: sends an email to every member without a card,
    /// with the page where one is saved. At most once a day.
    AskForCards,
    /// Asks the connected old system for what is new, or for everything the first time. Changes
    /// nothing yet.
    Fetch,
    /// Asks it for everything again.
    FetchAll,
}

/// Lets us read the old system directly. The sign-in is tried there first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConnectOldSystem {
    pub import_id: Id<Import>,
    /// The studio's number there.
    #[schemars(length(min = 1, max = 20))]
    pub site: String,
    /// The sign-in of someone on the staff there.
    #[schemars(length(min = 1, max = 200))]
    pub user: String,
    pub password: Token,
    /// For phone numbers without one, such as `1`. Without it, such numbers are left out.
    #[serde(default)]
    #[schemars(length(max = 3))]
    pub country_code: Option<String>,
}

/// Forgets the sign-in. What was read stays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DisconnectOldSystem {
    pub import_id: Id<Import>,
}

/// Whether the old system can be read without files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DirectWay {
    FilesOnly,
    /// It could be, but this instance has no key from the other company.
    NeedsKey,
    Open,
}

/// The account at the old system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OldAccount {
    pub site: String,
    /// It refused our sign-in, so a person has to connect it again.
    pub needs_sign_in: bool,
}

/// The next piece of work of an import. It is done in the background.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunImport {
    pub import_id: Id<Import>,
    pub work: ImportWork,
    /// Whether the old system takes a visit off a pass when a class is booked, and not when it is
    /// over. Leave it out to keep what was said before.
    #[serde(default)]
    pub visits_taken_when_booked: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DecidedName {
    pub kind: NameKind,
    /// As the import wrote it.
    pub plain: String,
    pub decision: NameDecision,
    /// Which one of ours, if it is one.
    #[serde(default)]
    pub our_id: Option<String>,
}

/// Says what names of the old system stand for here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DecideImportNames {
    pub import_id: Id<Import>,
    #[schemars(length(min = 1, max = 500))]
    pub names: Vec<DecidedName>,
}

/// The studio changes over: from now on it runs here. It cannot be undone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CutOver {
    pub import_id: Id<Import>,
    /// Since when the old system charges nobody. Needed when there are memberships.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    pub autopay_off_on: Option<Date>,
    /// Why what differs or did not come over may stay so. Needed when there is any.
    #[serde(default)]
    #[schemars(length(max = 1000))]
    pub note: Option<String>,
}

/// The import of a merchant, if there is one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetImport {
    /// Needed only when there is more than one.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
}

/// What the import does now, in the background.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportBusy {
    /// Asks the old system.
    Fetching,
    Reading,
    Checking,
    Applying,
    Switching,
    Undoing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportView {
    pub import: Option<ImportInfo>,
    /// What a file about each thing can say. The names are those of our own templates.
    pub templates: Vec<ImportTemplate>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportTemplate {
    pub part: ImportPart,
    pub fields: Vec<ImportField>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportField {
    pub field: Field,
    pub wanted: Wanted,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportInfo {
    pub import_id: Id<Import>,
    pub studio_id: Id<Studio>,
    pub source: ImportSource,
    pub state: ImportState,
    /// `None`: it waits for a person.
    pub busy: Option<ImportBusy>,
    /// Why the work stands still. It is tried again by itself.
    pub fault: Option<String>,
    pub visits_taken_when_booked: bool,
    pub files: Vec<ImportFileInfo>,
    /// Those of the rows that were read.
    pub names: Vec<ImportName>,
    /// What they can stand for here.
    pub choices: Vec<ImportChoice>,
    /// Empty while it is busy.
    pub counts: Vec<Count>,
    /// What the old system says and what is here. Empty while it is busy.
    pub compared: Vec<Compared>,
    /// What the amounts are in, such as `USD`.
    pub currency: String,
    /// Whether the first bills of the memberships wait for a person.
    pub bills_wait: bool,
    /// How many people pay a membership that came over and have no card here.
    pub without_card: u32,
    /// When they were last asked for one by email.
    #[schemars(with = "Option<String>")]
    pub cards_asked_at: Option<Timestamp>,
    /// Whether the merchant takes cards, so that a file with saved cards can be read.
    pub takes_cards: bool,
    pub direct: DirectWay,
    /// The one that is connected.
    pub account: Option<OldAccount>,
    /// When it was last read to the end.
    #[schemars(with = "Option<String>")]
    pub fetched_at: Option<Timestamp>,
    /// How often it was asked so far, while it is read.
    pub asked: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportFileInfo {
    pub file_id: Id<StoredFile>,
    pub name: String,
    pub rows_read: u32,
    /// Whether all of it is here.
    pub complete: bool,
    /// Whether it was read.
    pub read: bool,
    /// The names of its columns.
    pub headers: Vec<String>,
    /// Its first rows.
    pub sample: Vec<Vec<String>>,
    /// As a person confirmed it.
    pub layout: Option<Layout>,
    /// What it seems to be about.
    pub likely: Option<Layout>,
    /// The columns that would fit, for each thing that it could be about. Some that are needed may lack.
    pub fits: BTreeMap<ImportPart, Columns>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportName {
    pub kind: NameKind,
    pub plain: String,
    pub name: String,
    pub decision: NameDecision,
    /// Which one of ours it is, or seems to be while it is open.
    pub our_id: Option<String>,
}

/// One of ours that a name of the old system can stand for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportChoice {
    pub kind: NameKind,
    pub our_id: String,
    pub name: String,
}

/// Rows of an import that a person should look at, such as those with a problem.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListImportRows {
    pub import_id: Id<Import>,
    pub part: ImportPart,
    /// `next` of the page before.
    #[serde(default)]
    pub after: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportRows {
    pub items: Vec<ImportRowInfo>,
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportRowInfo {
    /// What the other system calls it.
    pub outside_id: String,
    pub verdict: Verdict,
    /// What it says, by field.
    pub said: BTreeMap<Field, String>,
    pub troubles: Vec<Trouble>,
}

/// What a client did in the old system, the newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPastVisits {
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PastVisits {
    pub items: Vec<PastVisit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PastVisit {
    #[schemars(with = "String")]
    pub day: Date,
    /// What the old system called the class.
    pub service: String,
    pub instructor: Option<String>,
    pub outcome: PastOutcome,
}
