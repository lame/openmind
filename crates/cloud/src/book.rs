//! The control plane's own database: who our customers are and what runs where. It is SQL over
//! [`Database`], so it runs in a Durable Object and, in tests, on rusqlite.

use std::cell::Cell;
use std::fmt;

use jiff::Timestamp;
use openmind_ports::ambient::Clock;
use openmind_ports::database::{Database, DbFault};
use openmind_store::migrations::{Before, Migration, upgrade_from};
use serde::Serialize;

use crate::operation::{Kind, Operation, Release};
use crate::run::{Door, Instance, MovingSureness};
use crate::words::words;

pub use openmind_store::migrations::MigrateFault;

mod accounts;
mod audit;
mod health;
mod instances;
mod invoices;
mod life;
mod moves;
mod names;
mod operations;
mod overdue;
mod rates;
mod releases;
mod rollout;
mod rows;
mod runner;
mod running;
mod sealed;
mod usage;

pub use health::{HealthLook, HealthRow, Look};
pub use instances::Address;
pub use invoices::{DraftFault, DraftReport, InvoiceRow, InvoiceState};
pub use moves::{MoveOperation, WaitingOperation};
pub use operations::{Candidate, Standing, may_begin};
pub use overdue::OverdueReport;
pub use rates::{MonthlyRow, RateKind, RateRow, RateWrite};
pub use rollout::{LeftBehind, Rolled, RolloutRow, RolloutView, roll};
pub use runner::run_due;
pub use sealed::SealedKeyRow;
pub use usage::{UsageInstance, UsageRow, UsageWrite};

const AT_ONCE: u32 = 6;
const MOST_TRIES: u32 = 20;

/// The steps of the control plane's own database.
pub const STEPS: &[Migration] = &[
    Migration {
        name: "control",
        sql: include_str!("../migrations/0001_control.sql"),
    },
    Migration {
        name: "rollout_and_bills",
        sql: include_str!("../migrations/0002_rollout_and_bills.sql"),
    },
    Migration {
        name: "moves",
        sql: include_str!("../migrations/0003_moves.sql"),
    },
];

/// The fewest steps a release must know to work with this database. The third one made `operations`
/// anew with another rule for what may not be there twice, and a release from before it would break that.
pub const READABLE_FROM: i64 = 3;

#[derive(Debug)]
pub struct Book<D> {
    database: D,
    domain: String,
}

impl<D> Book<D> {
    pub fn database(&self) -> &D {
        &self.database
    }

    pub fn domain(&self) -> &str {
        &self.domain
    }
}

/// Brings the control database up to date, and opens it for instances under `domain`.
pub fn open<D: Database>(
    database: D,
    domain: &str,
    now: Timestamp,
    before: Before,
) -> Result<Book<D>, MigrateFault> {
    upgrade_from(&database, (STEPS, READABLE_FROM), now, before)?;
    Ok(Book {
        database,
        domain: domain.to_owned(),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BookFault {
    Database(DbFault),
    NotThere,
    Refused(Refusal),
}

impl From<DbFault> for BookFault {
    fn from(fault: DbFault) -> Self {
        Self::Database(fault)
    }
}

impl fmt::Display for BookFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(fault) => fault.fmt(f),
            Self::NotThere => f.write_str("it is not there"),
            Self::Refused(refusal) => refusal.fmt(f),
        }
    }
}

impl std::error::Error for BookFault {}

impl From<Refusal> for BookFault {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

/// Why the control plane said no.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    EmailTaken,
    ReleaseDiffers,
    NameNotGood,
    NameTaken,
    NotOffered,
    Busy,
    Deleted,
    StillMaking,
    NotNewer,
    TooFar,
    NotOlder,
    Withdrawn,
    StillOpen,
    NotAllowed,
    NothingThere,
    NotWaiting,
    RingNotGood,
    AccountNotGood,
    AlreadyBilled,
    TooMany,
    MonthNotOver,
    UseNotRead,
    Moving,
    DoesNotAnswer,
    TicketNotGood,
    TicketUnknown,
    NotEmpty,
    Taken,
    Over,
    Moved,
    WrongRootKey,
    WrongEmail,
    WrongCode,
    CodeOver,
    GaveOver,
    AlreadyMoving,
    WrongAddress,
    CalledOff,
    NeedsNewerRelease,
    NotTaken,
    ManifestNotReadable,
    MoveTooLarge,
    TablesDiffer,
    FilesDiffer,
    OutOfTime,
    StopEnded,
    TooLate,
    NotStopped,
    NotThere,
    BackupTooOld,
    BackupNotChecked,
    WrongPlace,
    Refused,
}

words! {
    Refusal {
        EmailTaken = "email_taken",
        ReleaseDiffers = "release_differs",
        NameNotGood = "name_not_good",
        NameTaken = "name_taken",
        NotOffered = "not_offered",
        Busy = "busy",
        Deleted = "deleted",
        StillMaking = "still_making",
        NotNewer = "not_newer",
        TooFar = "too_far",
        NotOlder = "not_older",
        Withdrawn = "withdrawn",
        StillOpen = "still_open",
        NotAllowed = "not_allowed",
        NothingThere = "nothing_there",
        NotWaiting = "not_waiting",
        RingNotGood = "ring_not_good",
        AccountNotGood = "account_not_good",
        AlreadyBilled = "already_billed",
        TooMany = "too_many",
        MonthNotOver = "month_not_over",
        UseNotRead = "use_not_read",
        Moving = "moving",
        DoesNotAnswer = "does_not_answer",
        TicketNotGood = "ticket_not_good",
        TicketUnknown = "ticket_unknown",
        NotEmpty = "not_empty",
        Taken = "taken",
        Over = "over",
        Moved = "moved",
        WrongRootKey = "wrong_root_key",
        WrongEmail = "wrong_email",
        WrongCode = "wrong_code",
        CodeOver = "code_over",
        GaveOver = "gave_over",
        AlreadyMoving = "already_moving",
        WrongAddress = "wrong_address",
        CalledOff = "called_off",
        NeedsNewerRelease = "needs_newer_release",
        NotTaken = "not_taken",
        ManifestNotReadable = "manifest_not_readable",
        MoveTooLarge = "too_large",
        TablesDiffer = "tables_differ",
        FilesDiffer = "files_differ",
        OutOfTime = "out_of_time",
        StopEnded = "stop_ended",
        TooLate = "too_late",
        NotStopped = "not_stopped",
        NotThere = "not_there",
        BackupTooOld = "backup_too_old",
        BackupNotChecked = "backup_not_checked",
        WrongPlace = "wrong_place",
        Refused = "refused",
    }
}

impl Refusal {
    /// A word an instance said, kept only when it is one that is known.
    pub fn from_instance_word(word: &str) -> Self {
        match word {
            "moving" => Self::Moving,
            "does_not_answer" => Self::DoesNotAnswer,
            "ticket_not_good" => Self::TicketNotGood,
            "ticket_unknown" => Self::TicketUnknown,
            "not_empty" => Self::NotEmpty,
            "taken" => Self::Taken,
            "over" => Self::Over,
            "moved" => Self::Moved,
            "wrong_root_key" => Self::WrongRootKey,
            "wrong_email" => Self::WrongEmail,
            "wrong_code" => Self::WrongCode,
            "code_over" => Self::CodeOver,
            "gave_over" => Self::GaveOver,
            "already_moving" => Self::AlreadyMoving,
            "wrong_address" => Self::WrongAddress,
            "called_off" => Self::CalledOff,
            "needs_newer_release" => Self::NeedsNewerRelease,
            "not_taken" => Self::NotTaken,
            "manifest_not_readable" => Self::ManifestNotReadable,
            "too_large" => Self::MoveTooLarge,
            "tables_differ" => Self::TablesDiffer,
            "files_differ" => Self::FilesDiffer,
            "out_of_time" => Self::OutOfTime,
            "stop_ended" => Self::StopEnded,
            "too_late" => Self::TooLate,
            "not_stopped" => Self::NotStopped,
            "not_there" => Self::NotThere,
            "backup_too_old" => Self::BackupTooOld,
            "backup_not_checked" => Self::BackupNotChecked,
            "wrong_place" => Self::WrongPlace,
            _ => Self::Refused,
        }
    }

    /// A refusal of the new side: a problem code or a reason word, both known or not.
    pub fn from_instance_answer(code: &str, reason: &str) -> Self {
        if code == "wrong_code" {
            return Self::WrongCode;
        }
        if code == "code_over" {
            return Self::CodeOver;
        }
        if !reason.is_empty() {
            return Self::from_instance_word(reason);
        }
        Self::from_instance_word(code)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::error::Error for Refusal {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    New,
    Offered,
    Withdrawn,
}

words! {
    Channel {
        New = "new",
        Offered = "offered",
        Withdrawn = "withdrawn",
    }; read
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstanceState {
    Making,
    Running,
    Deleted,
}

words! {
    InstanceState {
        Making = "making",
        Running = "running",
        Deleted = "deleted",
    }; read
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AccountRow {
    pub account_id: String,
    pub company_name: String,
    pub owner_email: String,
    pub created_at: Timestamp,
    pub is_ours: bool,
    pub standing: crate::overdue::Standing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NewAccount {
    pub account_id: String,
    pub company_name: String,
    pub owner_email: String,
    pub is_ours: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReleaseInfo {
    pub release: Release,
    pub schema_version: u32,
    pub upgrades_from: Release,
    pub is_security: bool,
    pub notes: String,
    pub archive_sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReleaseRow {
    pub release: Release,
    pub schema_version: u32,
    pub upgrades_from: Release,
    pub is_security: bool,
    pub notes: String,
    pub archive_sha256: String,
    pub channel: Channel,
    pub added_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NewOperation {
    pub instance_id: String,
    pub kind: Kind,
    pub sureness: MovingSureness,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NewInstance {
    pub account_id: String,
    pub name: String,
    pub ring: u8,
    pub release: Release,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OperationRow {
    pub operation_id: String,
    pub instance_id: String,
    #[serde(flatten)]
    pub operation: Operation,
    pub asked_by: String,
    pub due_at: Option<Timestamp>,
    pub ended_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InstanceRow {
    pub instance_id: String,
    pub account_id: String,
    pub number: u32,
    pub name: String,
    pub release: Option<Release>,
    pub ring: u8,
    pub door: Door,
    pub state: InstanceState,
    pub created_at: Timestamp,
    pub moved_at: Option<Timestamp>,
    pub moved_to: Option<String>,
    pub operation: Option<OperationRow>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AuditRow {
    pub audit_id: i64,
    pub operator: String,
    pub action: String,
    pub subject: Option<String>,
    pub at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Job {
    pub operation_id: String,
    pub instance_id: String,
    pub account_id: String,
    pub instance: Instance,
    pub operation: Operation,
    pub revision: i64,
}

/// Where an operation is carried out: its state is written only while it is still running at the
/// revision this runner last saw.
pub struct Kept<'a, D: Database> {
    pub book: &'a Book<D>,
    pub operation_id: &'a str,
    pub clock: &'a dyn Clock,
    pub revision: Cell<i64>,
}

impl<D: Database> std::fmt::Debug for Kept<'_, D> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Kept(..)")
    }
}

impl<D: Database> Book<D> {
    pub fn kept<'a>(
        &'a self,
        operation_id: &'a str,
        revision: i64,
        clock: &'a dyn Clock,
    ) -> Kept<'a, D> {
        Kept {
            book: self,
            operation_id,
            clock,
            revision: Cell::new(revision),
        }
    }
}

#[cfg(test)]
mod tests;
