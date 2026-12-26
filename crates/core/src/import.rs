//! Bringing a studio over from another system: what a file or a program says is read into one shape,
//! and nothing after that knows where it came from.
//!
//! A value that cannot be read is a named problem of its row, never a guess and never a blank.

pub mod columns;
pub mod csv;
pub mod matching;
pub mod read;
pub mod record;
pub mod translate;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The system that a studio leaves.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ImportSource {
    Mindbody,
    Arketa,
    /// Any other, by our own templates.
    Csv,
    /// Another instance of Openmind.
    Openmind,
}

/// Whether a source takes a visit off a pass when a class is booked, or when it is over. It decides
/// what a client has left after the move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FutureUses {
    /// What is left on a pass is without the visits that are booked.
    AlreadyTaken,
    NotYet,
}

impl ImportSource {
    /// What is likely, for a person to confirm. No sample of the two systems has proven it yet.
    pub fn likely_future_uses(self) -> FutureUses {
        match self {
            Self::Mindbody | Self::Arketa | Self::Openmind => FutureUses::AlreadyTaken,
            Self::Csv => FutureUses::NotYet,
        }
    }
}

/// What a file can be about. In this order they are brought over, because each needs those before.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ImportPart {
    People,
    Credit,
    GiftCards,
    Passes,
    Memberships,
    Sessions,
    Bookings,
    /// Private sessions to come: the time and the client in one row.
    Appointments,
    PastVisits,
    PastSales,
    SavedCards,
}

impl ImportPart {
    pub const ALL: [Self; 11] = [
        Self::People,
        Self::Credit,
        Self::GiftCards,
        Self::Passes,
        Self::Memberships,
        Self::Sessions,
        Self::Bookings,
        Self::Appointments,
        Self::PastVisits,
        Self::PastSales,
        Self::SavedCards,
    ];

    /// Whether what happened, and not what is true now. It only grows, so a later file adds to it.
    pub fn is_history(self) -> bool {
        matches!(self, Self::PastVisits | Self::PastSales)
    }
}

/// What an outside name stands for here.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum NameKind {
    Service,
    Staff,
    Room,
    /// A pass of some visits.
    Pass,
    Membership,
    /// A kind of private session.
    Appointment,
}

/// What a person decided about an outside name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NameDecision {
    /// Nobody looked at it yet.
    Open,
    /// It is one of ours.
    Ours,
    /// A new one is made for it.
    Create,
    /// Its rows are left out.
    LeaveOut,
}

/// What will become of a row.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Not looked at since it was read.
    Unchecked,
    Create,
    /// We have it already, such as a client who signed up here.
    Link,
    /// Brought over before, and changed since.
    Update,
    Same,
    /// It was there at an earlier reading and is not any more.
    Gone,
    /// A person decided to leave it out.
    LeftOut,
    /// It is over or used up, so there is nothing to bring over.
    Over,
    Problem,
}

/// Why a row, or a part of it, cannot come over.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum TroubleKind {
    Missing,
    Unreadable,
    /// It names a person, class or pass that no file has.
    Unknown,
    /// Two rows say different things about the same.
    Conflict,
    /// Staff changed it here too, so ours stays.
    ChangedHere,
    /// We have nothing like it.
    NotSupported,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub struct Trouble {
    pub kind: TroubleKind,
    pub field: columns::Field,
}

impl Trouble {
    pub fn missing(field: columns::Field) -> Self {
        Self {
            kind: TroubleKind::Missing,
            field,
        }
    }

    pub fn unreadable(field: columns::Field) -> Self {
        Self {
            kind: TroubleKind::Unreadable,
            field,
        }
    }

    /// Whether the row cannot come over at all. Otherwise only this value is left out.
    pub fn is_fatal(self) -> bool {
        match self.kind {
            TroubleKind::ChangedHere => false,
            TroubleKind::Missing | TroubleKind::Unknown | TroubleKind::Conflict => true,
            TroubleKind::Unreadable | TroubleKind::NotSupported => !self.field.is_extra(),
        }
    }

    pub fn unknown(field: columns::Field) -> Self {
        Self {
            kind: TroubleKind::Unknown,
            field,
        }
    }
}
