//! The words that stand in the row of a new side that gave up, and what a person reads of them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Why a new side gave up before it was live. In the row it stands as its word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MoveFault {
    CalledOff,
    NeedsNewerRelease,
    WrongRootKey,
    NotTaken,
    ManifestNotReadable,
    TooLarge,
    TablesDiffer,
    FilesDiffer,
    OutOfTime,
    StopEnded,
    TooLate,
    NotStopped,
    NotThere,
    Taken,
    Over,
    WrongPlace,
    BackupTooOld,
    BackupNotChecked,
    Moved,
    Refused,
}

impl MoveFault {
    pub const ALL: [Self; 20] = [
        Self::CalledOff,
        Self::NeedsNewerRelease,
        Self::WrongRootKey,
        Self::NotTaken,
        Self::ManifestNotReadable,
        Self::TooLarge,
        Self::TablesDiffer,
        Self::FilesDiffer,
        Self::OutOfTime,
        Self::StopEnded,
        Self::TooLate,
        Self::NotStopped,
        Self::NotThere,
        Self::Taken,
        Self::Over,
        Self::WrongPlace,
        Self::BackupTooOld,
        Self::BackupNotChecked,
        Self::Moved,
        Self::Refused,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::CalledOff => "called_off",
            Self::NeedsNewerRelease => "needs_newer_release",
            Self::WrongRootKey => "wrong_root_key",
            Self::NotTaken => "not_taken",
            Self::ManifestNotReadable => "manifest_not_readable",
            Self::TooLarge => "too_large",
            Self::TablesDiffer => "tables_differ",
            Self::FilesDiffer => "files_differ",
            Self::OutOfTime => "out_of_time",
            Self::StopEnded => "stop_ended",
            Self::TooLate => "too_late",
            Self::NotStopped => "not_stopped",
            Self::NotThere => "not_there",
            Self::Taken => "taken",
            Self::Over => "over",
            Self::WrongPlace => "wrong_place",
            Self::BackupTooOld => "backup_too_old",
            Self::BackupNotChecked => "backup_not_checked",
            Self::Moved => "moved",
            Self::Refused => "refused",
        }
    }

    /// One plain sentence for a person, for the installer to show.
    pub fn sentence(self) -> &'static str {
        match self {
            Self::CalledOff => "A person called off the move before it was finished.",
            Self::NeedsNewerRelease => {
                "The old instance has seen more migrations than this release knows. Put a newer release here first."
            }
            Self::WrongRootKey => {
                "The old instance has a different root key. Only the one that made the ticket can open its copies."
            }
            Self::NotTaken => "The old instance no longer has a ticket that this instance took.",
            Self::ManifestNotReadable => {
                "The manifest of the backup does not open with the root key of this instance."
            }
            Self::TooLarge => "The backup is larger than this release can hold.",
            Self::TablesDiffer => {
                "The backup was restored in an empty database, and its tables did not come back the same."
            }
            Self::FilesDiffer => {
                "A file that was copied here has another size or checksum than the one left behind."
            }
            Self::OutOfTime => "There was no time left before the old instance goes on by itself.",
            Self::StopEnded => "The stop of the old instance has already ended.",
            Self::TooLate => "The hour after the old instance stopped is over.",
            Self::NotStopped => "The old instance has not finished stopping.",
            Self::NotThere => "The old instance does not know this move any more.",
            Self::Taken => "The old instance is held by another stop.",
            Self::Over => "The ticket or its claim is over.",
            Self::WrongPlace => "The old instance has another address or another stop number.",
            Self::BackupTooOld => "The backup began before the old instance stopped.",
            Self::BackupNotChecked => "The backup is not finished and checked yet.",
            Self::Moved => "The old instance has already given over to another stop.",
            Self::Refused => "The old instance refused the request.",
        }
    }
}

/// The word an old side refusal stands for.
pub fn word_of_reason(reason: &str) -> MoveFault {
    match reason {
        "called_off" => MoveFault::CalledOff,
        "needs_newer_release" => MoveFault::NeedsNewerRelease,
        "wrong_root_key" => MoveFault::WrongRootKey,
        "not_taken" => MoveFault::NotTaken,
        "manifest_not_readable" => MoveFault::ManifestNotReadable,
        "too_large" => MoveFault::TooLarge,
        "tables_differ" => MoveFault::TablesDiffer,
        "files_differ" => MoveFault::FilesDiffer,
        "out_of_time" => MoveFault::OutOfTime,
        "stop_ended" => MoveFault::StopEnded,
        "too_late" => MoveFault::TooLate,
        "not_stopped" => MoveFault::NotStopped,
        "not_there" | "not_found" => MoveFault::NotThere,
        "taken" => MoveFault::Taken,
        "over" => MoveFault::Over,
        "wrong_place" => MoveFault::WrongPlace,
        "backup_too_old" => MoveFault::BackupTooOld,
        "backup_not_checked" => MoveFault::BackupNotChecked,
        "moved" => MoveFault::Moved,
        _ => MoveFault::Refused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_is_plain_and_has_a_sentence_for_a_person() {
        for fault in MoveFault::ALL {
            assert_ne!(fault.as_str(), "");
            assert!(fault.sentence().ends_with('.'));
            assert!(fault.sentence().len() > 20, "{fault:?}");
            let serialized = serde_json::to_value(fault).unwrap();
            assert_eq!(serialized, serde_json::json!(fault.as_str()));
            let read: MoveFault = serde_json::from_value(serialized).unwrap();
            assert_eq!(read, fault);
        }
    }
}
