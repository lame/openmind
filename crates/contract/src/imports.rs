//! Bringing a studio over from another system.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::business::Business;
use openmind_core::id::{Id, Import, Merchant, Person, StoredFile, Studio};
pub use openmind_core::import::answers::{
    OldAnswer, OldPassLeft, OldPlaceLeft, OldSaid, SaidAbout, SaidPass, SaidSide, Tally,
};
use openmind_core::import::columns::{Columns, Field, Wanted};
use openmind_core::import::plan::{Compared, Count, ImportState, Layout};
use openmind_core::import::{
    ImportPart, ImportSource, NameDecision, NameKind, PastOutcome, Trouble, Verdict,
};
use openmind_core::practice::{PracticeAnswer, PracticeQuestion};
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
    /// Once some of the business runs here: gives up a step that does not work. What is here stays.
    Stop,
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
    /// For phone numbers without one, such as `1`. Without it, such numbers are left out. When it is
    /// not sent, the one from before still counts.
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

/// Keeps the key that the old system signs its notices with. Without one it is forgotten.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HearOldSystem {
    pub import_id: Id<Import>,
    #[serde(default)]
    pub key: Option<Token>,
}

/// Makes the key with which the website's server sends what the old system answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MakeAnswerKey {
    pub import_id: Id<Import>,
}

/// The key of that server, shown once, and where it sends the answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AnswerKeyMade {
    pub key: Token,
    pub address: String,
}

/// Ends the key, so that the server may no longer send answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndAnswerKey {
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
    pub notices: OldNotices,
}

/// What the old system tells by itself about bookings and cancels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OldNotices {
    /// Where it sends them.
    pub address: String,
    /// Whether we have the key that it signs with.
    pub has_key: bool,
    /// When the last one came.
    #[schemars(with = "Option<String>")]
    pub last_at: Option<Timestamp>,
    /// Bookings and cancels that were compared, and how many of them went differently here.
    pub compared: u32,
    pub differed: u32,
    /// New bookings of which no notice came. They are not compared.
    pub unheard: u32,
    /// Notices that we could not read, and the names of the fields of the last one.
    pub unread: u32,
    pub unread_fields: Vec<String>,
    /// None came for two days, and a reading found new bookings meanwhile.
    pub is_quiet: bool,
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

/// The studio changes over, or some lines of its business: from now on they run here. It cannot be
/// undone.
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
    /// Which lines of business change over now. The others go on following the old system, and can
    /// come later. Without any in the list, the studio goes live with what hangs on no line: emails to
    /// groups of clients, and things from the shelf. Leave it out for all that still follow.
    #[serde(default)]
    #[schemars(length(max = 3))]
    pub lines: Option<Vec<Business>>,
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

/// Saved cards, which memberships are charged to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImportCards {
    /// How many people pay a membership that came over and have no card here.
    pub missing: u32,
    /// When they were last asked for one by email.
    #[schemars(with = "Option<String>")]
    pub asked_at: Option<Timestamp>,
    /// Whether the merchant takes cards, so that a file with saved cards can be read.
    pub taken: bool,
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
    pub cards: ImportCards,
    pub direct: DirectWay,
    /// The one that is connected.
    pub account: Option<OldAccount>,
    /// When it was last read to the end.
    #[schemars(with = "Option<String>")]
    pub fetched_at: Option<Timestamp>,
    /// How often it was asked so far, while it is read.
    pub asked: Option<u32>,
    /// Whether the studio is live, at least with some lines of its business.
    pub live: bool,
    /// The lines of business that follow the old system.
    pub follows: Vec<Business>,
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

/// Practice: what our rules would have done with what clients did in the old system, and where that
/// differs from what it did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetPractice {
    pub import_id: Id<Import>,
    /// `next` of the page before.
    #[serde(default)]
    pub before: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Practice {
    /// Those lines of business that were practised.
    pub lines: Vec<PracticeLine>,
    /// The differences, the newest first.
    pub differences: Vec<PracticeDifference>,
    /// What the website's server sends of what another system answered.
    pub answers: SaidThere,
    pub time_zone: String,
    pub currency: String,
    pub next: Option<String>,
}

/// What the website's server said that the old system answered, next to what we would have said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SaidThere {
    /// Where the server sends what the old system answered.
    pub address: String,
    /// Whether there is a key for it now.
    pub has_key: bool,
    /// Whether the key with which the old system signs its notices is set.
    pub hears_notices: bool,
    /// When the last answer came.
    #[schemars(with = "Option<String>")]
    pub last_at: Option<Timestamp>,
    pub places: Tally,
    pub clients: Tally,
    /// Answers not compared because a notice still waits for a reading.
    pub skipped: u32,
    /// Classes that we do not know, or that are over, and clients with a class we do not know.
    pub unknown: u32,
    /// The differences, the longest standing first.
    pub differences: Vec<SaidDifference>,
}

/// Something that the old system answered differently from what we say now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SaidDifference {
    /// The class with its name and start, or the client as the other differences show them.
    pub about: SaidAbout,
    /// When the old system answered.
    #[schemars(with = "String")]
    pub at: Timestamp,
    /// Since when it differs without a break.
    #[schemars(with = "String")]
    pub since: Timestamp,
    pub theirs: SaidSide,
    pub ours: SaidSide,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PracticeLine {
    pub line: Business,
    /// How many bookings, cancellations and bills were answered here too.
    pub asked: u32,
    pub differ: u32,
    /// Differences that nobody has explained.
    pub unexplained: u32,
    #[schemars(with = "String")]
    pub since: Timestamp,
    /// When the last one was that nobody has explained.
    #[schemars(with = "Option<String>")]
    pub last_unexplained_at: Option<Timestamp>,
}

/// Something that would have gone differently here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PracticeDifference {
    pub question: PracticeQuestion,
    pub part: ImportPart,
    pub outside_id: String,
    pub line: Business,
    pub person_id: Id<Person>,
    pub person_name: String,
    /// What was booked. A bill has none.
    pub service_name: Option<String>,
    #[schemars(with = "Option<String>")]
    pub starts_at: Option<Timestamp>,
    /// When the client did it. For a bill, when we read of it.
    #[schemars(with = "String")]
    pub at: Timestamp,
    pub theirs: PracticeAnswer,
    pub ours: PracticeAnswer,
    pub note: Option<String>,
    /// The name of the one who wrote it.
    pub noted_by: Option<String>,
}

/// Says why a difference is fine, or takes that back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExplainDifference {
    pub import_id: Id<Import>,
    pub question: PracticeQuestion,
    pub part: ImportPart,
    #[schemars(length(max = 500))]
    pub outside_id: String,
    /// Without one, it counts as not explained again.
    #[serde(default)]
    #[schemars(length(max = 1000))]
    pub note: Option<String>,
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
