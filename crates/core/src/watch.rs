//! When something about an installation needs a person. The health page and the alerts both go by
//! this, so they never say different things.

use jiff::SignedDuration;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One is made each night, so a night was missed.
pub const OLD_BACKUP: SignedDuration = SignedDuration::from_hours(36);
/// Timed work looks at least each minute while there is something to do.
pub const LATE_WORK: SignedDuration = SignedDuration::from_mins(15);
/// One minute, two and four lie between them. What fails once often goes well the next time.
pub const FAILED_TRIES: u32 = 3;
/// After so many tries of one message or payment, more than ten minutes have gone by, or four while
/// its service is down and is asked each minute. The alert waits 15 minutes more.
pub const MANY_TRIES: u32 = 7;
/// An address that does not exist fails too, and needs nobody.
pub const FAILED_IN_A_DAY: u64 = 5;
/// What Cloudflare allows one database.
pub const MOST_BYTES: u64 = 10_000_000_000;
/// Time enough to act before it is full.
const FULL_ABOVE_PERCENT: u64 = 70;

/// What a person has to look at.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "HealthTrouble")]
pub enum Trouble {
    /// The newest good backup is too old, or there never was one.
    BackupOld,
    /// Timed work has not begun when it should have.
    WorkLate,
    /// Timed work fails again and again.
    WorkFails,
    /// Messages, payments or changes at other services wait, and do not get through.
    SendingStuck,
    /// Some of them were given up, or need a person to sign in to the service again.
    SendingFailed,
    DatabaseFills,
}

impl Trouble {
    pub const ALL: [Self; 6] = [
        Self::BackupOld,
        Self::WorkLate,
        Self::WorkFails,
        Self::SendingStuck,
        Self::SendingFailed,
        Self::DatabaseFills,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::BackupOld => "backup_old",
            Self::WorkLate => "work_late",
            Self::WorkFails => "work_fails",
            Self::SendingStuck => "sending_stuck",
            Self::SendingFailed => "sending_failed",
            Self::DatabaseFills => "database_fills",
        }
    }
}

/// What is known of an installation now. Only numbers, so nothing about a person fits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    /// Since the newest good one, or since the set-up if there is none.
    pub backup_age: SignedDuration,
    /// How long the timed work waits that is due the longest.
    pub work_late: SignedDuration,
    /// Of the timed work that failed most often without a success in between.
    pub most_faults: u32,
    /// How long the outgoing work waits that is due the longest.
    pub sending_late: SignedDuration,
    /// Outgoing work with [`MANY_TRIES`] or more behind it.
    pub many_tries: u64,
    /// Within a day.
    pub failed: u64,
    /// Within a day.
    pub needs_person: u64,
    pub database_bytes: u64,
}

pub fn percent_full(bytes: u64) -> u64 {
    bytes
        .saturating_mul(100)
        .checked_div(MOST_BYTES)
        .unwrap_or(0)
}

/// What needs a person, in the order of [`Trouble::ALL`].
pub fn troubles(seen: &Seen) -> Vec<Trouble> {
    let is = |trouble: &Trouble| match trouble {
        Trouble::BackupOld => seen.backup_age > OLD_BACKUP,
        Trouble::WorkLate => seen.work_late > LATE_WORK,
        Trouble::WorkFails => seen.most_faults >= FAILED_TRIES,
        Trouble::SendingStuck => seen.sending_late > LATE_WORK || seen.many_tries > 0,
        Trouble::SendingFailed => seen.needs_person > 0 || seen.failed >= FAILED_IN_A_DAY,
        Trouble::DatabaseFills => percent_full(seen.database_bytes) >= FULL_ABOVE_PERCENT,
    };
    Trouble::ALL.into_iter().filter(is).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WELL: Seen = Seen {
        backup_age: SignedDuration::from_hours(25),
        work_late: SignedDuration::from_secs(50),
        most_faults: 1,
        sending_late: SignedDuration::from_mins(2),
        many_tries: 0,
        failed: 2,
        needs_person: 0,
        database_bytes: 3_000_000_000,
    };

    #[test]
    fn a_usual_day_needs_nobody() {
        assert_eq!(troubles(&WELL), []);
    }

    #[test]
    fn each_fault_is_told_by_itself() {
        let long = SignedDuration::from_hours(37);
        for (seen, trouble) in [
            (
                Seen {
                    backup_age: long,
                    ..WELL
                },
                Trouble::BackupOld,
            ),
            (
                Seen {
                    work_late: long,
                    ..WELL
                },
                Trouble::WorkLate,
            ),
            (
                Seen {
                    most_faults: 3,
                    ..WELL
                },
                Trouble::WorkFails,
            ),
            (
                Seen {
                    sending_late: long,
                    ..WELL
                },
                Trouble::SendingStuck,
            ),
            (
                Seen {
                    many_tries: 1,
                    ..WELL
                },
                Trouble::SendingStuck,
            ),
            (Seen { failed: 5, ..WELL }, Trouble::SendingFailed),
            (
                Seen {
                    needs_person: 1,
                    ..WELL
                },
                Trouble::SendingFailed,
            ),
            (
                Seen {
                    database_bytes: 7_000_000_000,
                    ..WELL
                },
                Trouble::DatabaseFills,
            ),
        ] {
            assert_eq!(troubles(&seen), [trouble], "{seen:?}");
        }
    }

    #[test]
    fn a_trouble_has_the_same_name_everywhere() {
        for trouble in Trouble::ALL {
            let word = serde_json::to_string(&trouble).unwrap();
            assert_eq!(word, format!("\"{}\"", trouble.as_str()));
        }
    }
}
