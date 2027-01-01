//! What keeps the company's data safe.

use jiff::Timestamp;
use openmind_core::id::{Backup, Id};
use openmind_core::ledger::TriedRule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BackupState {
    Copying,
    /// It was read back, and nothing was missing.
    Checked,
    Failed,
    /// Removed, because it was too old.
    Expired,
}

/// A restore in an empty database of its own. The company's own data stays as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TrialState {
    /// It is on its way.
    Asked,
    /// What came out is what went in.
    Equal,
    Different,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Backups {
    /// The newest first.
    pub items: Vec<BackupInfo>,
    /// The last try failed. The next one comes by itself.
    pub is_failing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BackupInfo {
    pub backup_id: Id<Backup>,
    pub state: BackupState,
    #[schemars(with = "String")]
    pub made_at: Timestamp,
    pub size_bytes: u64,
    pub trial: Option<TrialState>,
    #[schemars(with = "Option<String>")]
    pub tried_at: Option<Timestamp>,
}

/// Makes a backup now, and not only tonight.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MakeBackup {}

/// Restores a backup in an empty database of its own, to see that it works.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TryBackup {
    pub backup_id: Id<Backup>,
}

/// What a restore would bring back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BackupComparison {
    pub tables: Vec<TableThenAndNow>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TableThenAndNow {
    /// Such as `people`.
    pub table: String,
    pub rows_then: u64,
    pub rows_now: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DatabaseState {
    Ready,
    Refused,
}

/// How a database's backups stand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BackupFacts {
    #[schemars(with = "Option<String>")]
    pub newest_good_at: Option<Timestamp>,
    pub newest_good_id: Option<Id<Backup>>,
    /// The last backup or trial failed. The next one comes by itself.
    pub is_failing: bool,
    /// A backup is being copied now.
    pub is_running: bool,
    /// How many backups in a row failed. It grows when the one that was asked for fails too.
    pub failed_tries: u32,
}

/// Which keys the instance has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Keys {
    pub has_root_key: bool,
    /// The name of its root key, when it has one.
    pub root_key: Option<String>,
    pub has_set_up_code: bool,
}

/// What the installer sees of an instance, also when its last upgrade failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct InstanceState {
    /// The plain variable `RELEASE`, where it is set.
    pub release: Option<String>,
    pub database: DatabaseState,
    /// Why the database was refused, in the words of the migration fault.
    pub fault: Option<String>,
    /// The steps the database has seen. `None` if it was refused.
    pub steps_here: Option<u32>,
    /// The steps this release knows.
    pub steps_known: u32,
    /// `None` if the database was refused, because then nobody can tell.
    pub is_set_up: Option<bool>,
    #[serde(flatten)]
    pub keys: Keys,
    pub has_bucket: bool,
    /// An address to send from is set, live values included when they can be read.
    pub sends_email: bool,
    /// `None` if the database was refused.
    pub backup: Option<BackupFacts>,
    /// What waits for a person since a restore. `None` if nothing does.
    pub held: Option<HeldBack>,
    /// Where a move stands, if there is one.
    pub moving: Option<MovingInfo>,
    /// The copy of every change with another company.
    pub ledger: LedgerFacts,
    /// Where it goes, as the settings say it, also if they can't be right. `None` without any.
    pub ledger_to: Option<LedgerTo>,
    /// The way back to before the newest steps, also if the database was refused. `None` if there
    /// were none since it is new, or nobody can tell.
    pub way_back: Option<WayBack>,
}

/// Tells one set of settings from another, without the secret itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LedgerTo {
    pub bucket: Option<String>,
    pub region: Option<String>,
    /// The name of the key, which opens nothing.
    pub key_id: Option<String>,
}

/// What the Worker was given for the ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LedgerSet {
    Off,
    /// Something is missing or can't be right.
    Wrong,
    On,
}

/// What the last weekly comparison of the full copies there says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LedgerProof {
    /// Nothing is wrong. In the first weeks there is nothing to compare yet.
    Good,
    Wrong,
}

/// How the copy of every change with another company stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LedgerFacts {
    pub is_set: LedgerSet,
    /// Changes do not arrive.
    pub is_late: bool,
    /// It was on not long ago and is not any more, or its settings can't be right.
    pub is_off: bool,
    pub is_copy_late: bool,
    /// The weekly proof found a difference, or none came to an end for a long time.
    pub proof: LedgerProof,
    /// When something last arrived.
    #[schemars(with = "Option<String>")]
    pub arrived_at: Option<Timestamp>,
    /// The moment that the newest full copy there shows.
    #[schemars(with = "Option<String>")]
    pub copied_at: Option<Timestamp>,
    /// The moment of the last full copy that was proven, or of the first one.
    #[schemars(with = "Option<String>")]
    pub proven_at: Option<Timestamp>,
}

/// Where a database stood just before the steps of a newer release. It is kept outside of it,
/// because a database that goes back forgets what it knew later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WayBack {
    /// The platform's name for that moment. It understands it for 30 days.
    pub bookmark: String,
    /// In milliseconds since 1970.
    pub at_ms: i64,
    /// The release whose steps came next, if it has a name.
    pub release: Option<String>,
    /// How many steps the database had seen. A release that knows only these can read it.
    pub steps_before: u32,
    pub steps_after: u32,
    /// The last of the company's events. Later ones are missing there.
    pub newest_event: Option<i64>,
}

/// Where a move stands, for whoever looks after the instance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MovingInfo {
    /// `old` or `new`.
    pub side: String,
    /// The state of that side, in snake case.
    pub state: String,
    /// The other side's address, if known.
    pub other: Option<String>,
    pub may_be_deleted: bool,
}

/// What a restore holds back, because it may have been done before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HeldBack {
    pub messages: Vec<HeldKind>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HeldKind {
    /// Such as `SendReceipt`.
    pub kind: String,
    pub count: u64,
}

/// The backups that are in the bucket, whatever the database says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct KeptBackups {
    /// The newest first.
    pub items: Vec<KeptBackup>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct KeptBackup {
    pub backup_id: Id<Backup>,
    #[schemars(with = "String")]
    pub made_at: Timestamp,
    pub can: KeptState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KeptState {
    Restore,
    /// It was sealed with another root key, or is broken.
    NotOpen,
    /// A newer release made it.
    NeedsNewerRelease,
    /// It was never finished.
    NotFinished,
}

/// What a restore would bring back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RestorePreview {
    pub backup: KeptBackup,
    /// Empty if the backup cannot be read.
    pub tables: Vec<TableThen>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TableThen {
    /// Such as `people`.
    pub table: String,
    pub rows_then: u64,
    /// `None` if the database was refused.
    pub rows_now: Option<u64>,
}

/// What came of asking for a restore.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RestoreAnswer {
    Restored {
        /// Memberships whose bills a person has to look at first.
        memberships_held: u64,
        /// Whether what was paid, sent, refused or taken away since then is still known.
        knows_today: bool,
    },
    /// Nothing was changed.
    Refused { why: RestoreRefusal },
}

/// Whether the ledger begins again with a new full copy. It does not where there is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BegunAnew {
    pub has_begun: bool,
}

/// What came of trying each rule at the other company. None where there is no such copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LedgerTried {
    pub rules: Vec<TriedRule>,
}

/// What came of making a backup from the ledger at the other company.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RebuildAnswer {
    /// It is among the backups now, and can be restored like any other.
    Rebuilt {
        backup_id: Id<Backup>,
        /// The end of the last change in it.
        #[schemars(with = "String")]
        shows_at: Timestamp,
        /// The ledger begins anew here, before the moment that was asked for. What changed between
        /// the two is not in it.
        #[schemars(with = "Option<String>")]
        begins_anew_at: Option<Timestamp>,
        /// Clients who were deleted after that moment. A restore deletes them again.
        erased_since: u32,
        /// Someone wrote another file under a name that was taken. The oldest was used.
        has_doubles: bool,
        /// Something newer lies there that does not open. It is damaged, or from another installation.
        is_passed_over: bool,
    },
    /// Nothing was made.
    Refused {
        why: RebuildRefusal,
        /// The file that is missing, damaged, or not from this ledger.
        file: Option<String>,
        /// Until here the files are good.
        #[schemars(with = "Option<String>")]
        good_until: Option<Timestamp>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RebuildRefusal {
    /// Another one is running, or a backup is being tried.
    Running,
    /// No ledger is set up here.
    NoLedger,
    /// There is no full copy from before that moment.
    NoCopy,
    /// A file is missing or does not fit.
    Torn,
    /// A newer release wrote some of it.
    NeedsNewerRelease,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RestoreRefusal {
    /// Another one is running.
    Running,
    NotThere,
    NotOpen,
    NeedsNewerRelease,
    NotFinished,
    /// The trial in an empty database did not bring everything back.
    Different,
    /// Today's data has no backup from just before.
    NoFreshBackup,
    /// Another backup came back since, and the newest one from before that has to come first.
    NewestFirst,
    /// The instance is an old side that stopped, or moved, for a move.
    Moving,
    /// The other side of a move answered and proved that it is there, whatever its state.
    OtherSideAnswers,
}

/// What a person decided about what was held back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HeldThen {
    Send,
    Drop,
}

/// The moment a backup asked for by the installer is due.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BackupAsked {
    #[schemars(with = "String")]
    pub asked_at: Timestamp,
}
