//! When something about an installation needs a person. The health page and the alerts both go by
//! this, so they never say different things.

use std::collections::{BTreeMap, BTreeSet};

use jiff::{SignedDuration, Timestamp};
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

/// What is over sooner than this needed nobody. An end counts only after this time too.
pub const LASTS: SignedDuration = SignedDuration::from_hours(1);
/// Much longer than between two looks.
const SLEPT: SignedDuration = SignedDuration::from_mins(90);
/// Between two emails to the same owner.
pub const TELLS_EVERY: SignedDuration = SignedDuration::from_hours(24);

/// Nothing is lost while changes wait, so this is no sooner.
pub const LATE_LEDGER: SignedDuration = SignedDuration::from_mins(5);
/// After a week is over. A night or two can go wrong.
pub const LATE_COPY: SignedDuration = SignedDuration::from_hours(48);
/// Without its first full copy nothing could be brought back from the ledger alone.
pub const LATE_FIRST_COPY: SignedDuration = SignedDuration::from_hours(2);

/// A full copy comes each week, and is proven within hours. So one week more went by than should.
pub const LATE_PROOF: SignedDuration = SignedDuration::from_hours(15 * 24);

/// What was replaced is marked within an hour of the proof, or else a deleted client stays there. And
/// notes of deleted clients arrive within an hour, or else a rebuild could bring them back.
pub const LATE_CARE: SignedDuration = SignedDuration::from_hours(72);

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
    /// A backup was put back, and bills, reminders and old messages wait for a word.
    WorkHeld,
    /// Changes do not reach the ledger at the other company. They wait here.
    LedgerLate,
    /// The ledger has no full copy yet, or no new one.
    LedgerCopyLate,
    /// The weekly proof found a difference, or none came to an end for a long time.
    LedgerUnproven,
    /// The settings of the ledger were taken away or can't be right, so nothing is sent.
    LedgerOff,
}

impl Trouble {
    pub const ALL: [Self; 11] = [
        Self::BackupOld,
        Self::WorkLate,
        Self::WorkFails,
        Self::SendingStuck,
        Self::SendingFailed,
        Self::DatabaseFills,
        Self::WorkHeld,
        Self::LedgerLate,
        Self::LedgerCopyLate,
        Self::LedgerUnproven,
        Self::LedgerOff,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::BackupOld => "backup_old",
            Self::WorkLate => "work_late",
            Self::WorkFails => "work_fails",
            Self::SendingStuck => "sending_stuck",
            Self::SendingFailed => "sending_failed",
            Self::DatabaseFills => "database_fills",
            Self::WorkHeld => "work_held",
            Self::LedgerLate => "ledger_late",
            Self::LedgerCopyLate => "ledger_copy_late",
            Self::LedgerUnproven => "ledger_unproven",
            Self::LedgerOff => "ledger_off",
        }
    }
}

/// What kind of thing goes out to another service. What matters most comes first.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Outgoing {
    /// Payments, refunds and saved cards.
    Cards,
    /// Emails that people asked for or wait for.
    Mail,
    Texts,
    /// News and offers.
    Marketing,
    /// Changes in connected apps.
    Apps,
    /// News for a website of the studio's own.
    Websites,
    /// Files, videos, live rooms and the rest.
    Others,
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
    /// Timed work stands still until a person lets it go on, as after a restore.
    pub work_held: bool,
    /// `None` without a ledger at another company.
    pub ledger: Option<LedgerSeen>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedgerSeen {
    /// How long the oldest change waits, or the sign of life is missing.
    pub late: SignedDuration,
    /// How long a full copy is missing.
    pub copy_late: SignedDuration,
    pub has_copy: bool,
    /// Since the last copy that was proven. Nothing without a copy.
    pub proof_age: SignedDuration,
    pub is_unfit: bool,
    /// It was on not long ago and is not any more, or someone meant to turn it on.
    pub is_off: bool,
}

impl LedgerSeen {
    fn is_late(self) -> bool {
        !self.is_off && self.late > LATE_LEDGER
    }

    fn is_unproven(self) -> bool {
        !self.is_off && (self.is_unfit || self.proof_age > LATE_PROOF)
    }

    fn lacks_copy(self) -> bool {
        let limit = if self.has_copy {
            LATE_COPY
        } else {
            LATE_FIRST_COPY
        };
        !self.is_off && self.copy_late > limit
    }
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
        Trouble::WorkHeld => seen.work_held,
        Trouble::LedgerLate => seen.ledger.is_some_and(LedgerSeen::is_late),
        Trouble::LedgerCopyLate => seen.ledger.is_some_and(LedgerSeen::lacks_copy),
        Trouble::LedgerUnproven => seen.ledger.is_some_and(LedgerSeen::is_unproven),
        Trouble::LedgerOff => seen.ledger.is_some_and(|ledger| ledger.is_off),
    };
    Trouble::ALL.into_iter().filter(is).collect()
}

/// What the owners were told last.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    pub at: Timestamp,
    pub troubles: Vec<Trouble>,
    /// When the first of them began. For an end, when they were told of them.
    pub since: Timestamp,
    pub is_over: bool,
}

/// What is remembered from one look to the next, so that the owners hear of a trouble once, and of
/// its end once.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vigil {
    /// What is wrong, and when that was first seen.
    since: BTreeMap<Trouble, Timestamp>,
    /// They were told of these. With the time since when one is gone, if it is.
    known: BTreeMap<Trouble, Option<Timestamp>>,
    /// An email about these arrived, and they have not heard of an end.
    owed: BTreeSet<Trouble>,
    /// Whether the last email arrived, as far as anyone can know.
    has_arrived: bool,
    /// When the last email about a trouble went out that arrived.
    told_at: Option<Timestamp>,
    looked_at: Option<Timestamp>,
    pub last: Option<Told>,
}

fn lasts(since: Timestamp, now: Timestamp) -> bool {
    now.duration_since(since) >= LASTS
}

impl Vigil {
    /// Whether nothing is on, so that the next look has time.
    pub fn is_calm(&self) -> bool {
        self.since.is_empty() && self.known.is_empty() && self.owed.is_empty() && self.is_settled()
    }

    fn is_settled(&self) -> bool {
        self.has_arrived || self.last.is_none()
    }

    /// The last email, while nobody knows whether it arrived.
    pub fn unsure(&self) -> Option<&Told> {
        self.last.as_ref().filter(|_| !self.has_arrived)
    }

    /// At least one owner got the last email.
    pub fn arrived(&mut self) {
        self.has_arrived = true;
        if let Some(last) = &self.last {
            if last.is_over {
                self.owed.clear();
            } else {
                self.owed.extend(&last.troubles);
                self.told_at = Some(last.at);
            }
        }
    }

    fn take(&mut self, here: &[Trouble], now: Timestamp) {
        let before = self.looked_at.replace(now);
        if before.is_some_and(|before| now.duration_since(before) > SLEPT) {
            // Nobody knows how it was meanwhile, and what was late is about to be done.
            self.since.remove(&Trouble::WorkLate);
            self.since.remove(&Trouble::SendingStuck);
        }
        self.since.retain(|trouble, _| here.contains(trouble));
        for trouble in here {
            self.since.entry(*trouble).or_insert(now);
        }
        for (trouble, gone) in &mut self.known {
            *gone = (!here.contains(trouble)).then_some(gone.unwrap_or(now));
        }
        self.known
            .retain(|_, gone| !gone.is_some_and(|gone| lasts(gone, now)));
    }

    /// Takes what is wrong now, and says what the owners have to hear.
    pub fn look(&mut self, here: &[Trouble], now: Timestamp) -> Option<&Told> {
        self.take(here, now);
        // A time still to come is from a clock that was wrong.
        let day = SignedDuration::ZERO..TELLS_EVERY;
        let last = self.last.as_ref();
        if last.is_some_and(|last| day.contains(&now.duration_since(last.at))) {
            return None;
        }
        if let Some(lost) = self.unsure().cloned() {
            // It was given up by now, so they don't know.
            self.known
                .retain(|trouble, _| !lost.troubles.contains(trouble));
        }
        let told = self.trouble(now).or_else(|| self.end(now))?;
        self.has_arrived = false;
        Some(self.last.insert(told))
    }

    fn trouble(&mut self, now: Timestamp) -> Option<Told> {
        let long = self.since.iter().filter(|(_, since)| lasts(**since, now));
        let long: BTreeMap<_, _> = long.map(|(trouble, since)| (*trouble, *since)).collect();
        if long.keys().all(|trouble| self.known.contains_key(trouble)) {
            return None;
        }
        self.known
            .extend(long.keys().map(|trouble| (*trouble, None)));
        Some(Told {
            at: now,
            since: long.values().min().copied()?,
            troubles: long.into_keys().collect(),
            is_over: false,
        })
    }

    fn end(&self, now: Timestamp) -> Option<Told> {
        let is_well = self.since.is_empty() && self.known.is_empty();
        if !is_well || self.owed.is_empty() {
            return None;
        }
        Some(Told {
            at: now,
            troubles: self.owed.iter().copied().collect(),
            since: self.told_at?,
            is_over: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Heard = (i64, Vec<Trouble>, bool);

    const HOUR: i64 = 4;
    const DAY: i64 = 24 * HOUR;

    fn at(quarter: i64) -> Timestamp {
        Timestamp::from_second(quarter.saturating_mul(900)).unwrap()
    }

    /// Looks each quarter of an hour for a month, and answers what was told in which quarter.
    fn told(here: impl Fn(i64) -> Vec<Trouble>) -> Vec<Heard> {
        told_if(here, |_| true)
    }

    /// The same where emails go through only in some quarters.
    fn told_if(here: impl Fn(i64) -> Vec<Trouble>, works: impl Fn(i64) -> bool) -> Vec<Heard> {
        let mut kept = serde_json::to_string(&Vigil::default()).unwrap();
        let mut all = Vec::new();
        for quarter in 0..30 * DAY {
            let mut vigil: Vigil = serde_json::from_str(&kept).unwrap();
            let told = vigil.look(&here(quarter), at(quarter));
            all.extend(told.map(|told| (quarter, told.troubles.clone(), told.is_over)));
            if vigil.unsure().is_some() && works(quarter) {
                vigil.arrived();
            }
            kept = serde_json::to_string(&vigil).unwrap();
        }
        all
    }

    /// What is wrong if this holds.
    fn only_if(holds: bool, trouble: Trouble) -> Vec<Trouble> {
        holds.then_some(trouble).into_iter().collect()
    }

    #[test]
    fn a_trouble_is_told_once_however_long_it_stays() {
        let old = vec![Trouble::BackupOld];
        assert_eq!(told(|_| old.clone()), [(HOUR, old, false)]);
    }

    #[test]
    fn its_end_is_told_once_and_not_on_the_same_day() {
        let old = vec![Trouble::BackupOld];
        for (ends, end_told) in [(2 * HOUR, HOUR + DAY), (5 * DAY, 5 * DAY + HOUR)] {
            let found = told(|quarter| only_if(quarter < ends, Trouble::BackupOld));
            let expected = [(HOUR, old.clone(), false), (end_told, old.clone(), true)];
            assert_eq!(found, expected);
        }
    }

    #[test]
    fn what_comes_and_goes_within_an_hour_is_not_told() {
        let stuck = Trouble::SendingStuck;
        assert_eq!(told(|quarter| only_if(quarter % 4 != 3, stuck)), []);
        // Nor is a short good time in between an end.
        let found = told(|quarter| only_if(quarter % 20 < 17, stuck));
        assert_eq!(found, [(HOUR, vec![stuck], false)]);
    }

    #[test]
    fn another_trouble_is_told_too_but_not_on_the_same_day() {
        let (old, fills) = (Trouble::BackupOld, Trouble::DatabaseFills);
        let found = told(|quarter| {
            let later = only_if(quarter >= 3 * HOUR, fills);
            [vec![old], later].concat()
        });
        let expected = [
            (HOUR, vec![old], false),
            (HOUR + DAY, vec![old, fills], false),
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn one_that_comes_back_is_told_again_while_another_stays() {
        let (old, fills) = (Trouble::BackupOld, Trouble::DatabaseFills);
        let is_old = |quarter| !(2 * DAY..10 * DAY).contains(&quarter);
        let found = told(|quarter| [vec![fills], only_if(is_old(quarter), old)].concat());
        let both = vec![old, fills];
        let expected = [(HOUR, both.clone(), false), (10 * DAY + HOUR, both, false)];
        assert_eq!(found, expected);
    }

    #[test]
    fn what_did_not_arrive_is_told_again_and_has_no_end() {
        let old = vec![Trouble::BackupOld];
        let found = told_if(|_| old.clone(), |quarter| quarter > DAY + 2 * HOUR);
        let again = |days: i64| (HOUR + days * DAY, old.clone(), false);
        assert_eq!(found, [again(0), again(1)]);
        // Nobody heard of it, so nobody hears that it is over.
        let gone = |quarter| only_if(quarter < 2 * HOUR, Trouble::BackupOld);
        assert_eq!(told_if(gone, |_| false), [again(0)]);
        // An end that got lost comes again too.
        let found = told_if(gone, |quarter| !(2 * HOUR..2 * DAY).contains(&quarter));
        let over = |days: i64| (HOUR + days * DAY, old.clone(), true);
        assert_eq!(found, [again(0), over(1)]);
    }

    #[test]
    fn what_was_late_after_a_long_sleep_has_an_hour_to_be_done() {
        let mut vigil = Vigil::default();
        let late = [Trouble::WorkLate, Trouble::BackupOld];
        assert_eq!(vigil.look(&late, at(0)), None);
        let told = vigil.look(&late, at(6 * HOUR)).unwrap();
        assert_eq!(told.troubles, [Trouble::BackupOld]);
    }

    #[test]
    fn a_clock_that_was_wrong_silences_nobody() {
        let mut vigil = Vigil::default();
        let old = [Trouble::BackupOld];
        for quarter in [30 * DAY, 31 * DAY] {
            vigil.look(&old, at(quarter));
        }
        vigil.look(&[], at(HOUR));
        vigil.look(&[], at(2 * HOUR));
        vigil.look(&old, at(3 * HOUR));
        assert!(vigil.look(&old, at(4 * HOUR)).is_some());
    }

    #[test]
    fn it_looks_again_soon_while_something_is_on() {
        let mut vigil = Vigil::default();
        assert!(vigil.is_calm());
        vigil.look(&[Trouble::WorkLate], at(0));
        assert!(!vigil.is_calm());
        vigil.look(&[], at(1));
        assert!(vigil.is_calm());
    }

    const WELL: Seen = Seen {
        backup_age: SignedDuration::from_hours(25),
        work_late: SignedDuration::from_secs(50),
        most_faults: 1,
        sending_late: SignedDuration::from_mins(2),
        many_tries: 0,
        failed: 2,
        needs_person: 0,
        database_bytes: 3_000_000_000,
        work_held: false,
        ledger: Some(GOOD_LEDGER),
    };
    const GOOD_LEDGER: LedgerSeen = LedgerSeen {
        late: SignedDuration::from_mins(5),
        copy_late: SignedDuration::from_hours(48),
        has_copy: true,
        proof_age: SignedDuration::from_hours(15 * 24),
        is_unfit: false,
        is_off: false,
    };

    #[test]
    fn a_usual_day_needs_nobody() {
        assert_eq!(troubles(&WELL), []);
    }

    #[test]
    fn each_fault_is_told_by_itself() {
        type Happens = fn(&mut Seen);
        const LONG: SignedDuration = SignedDuration::from_hours(37);
        const LATE: LedgerSeen = LedgerSeen {
            late: SignedDuration::from_mins(6),
            ..GOOD_LEDGER
        };
        const NO_COPY: LedgerSeen = LedgerSeen {
            copy_late: SignedDuration::from_hours(49),
            ..GOOD_LEDGER
        };
        const NO_FIRST: LedgerSeen = LedgerSeen {
            copy_late: SignedDuration::from_hours(3),
            has_copy: false,
            ..GOOD_LEDGER
        };
        const UNFIT: LedgerSeen = LedgerSeen {
            is_unfit: true,
            ..GOOD_LEDGER
        };
        const NO_PROOF: LedgerSeen = LedgerSeen {
            proof_age: SignedDuration::from_hours(15 * 24 + 1),
            ..GOOD_LEDGER
        };
        const OFF: LedgerSeen = LedgerSeen {
            is_off: true,
            is_unfit: true,
            ..NO_COPY
        };
        let faults: [(Happens, Trouble); 15] = [
            (|seen| seen.ledger = Some(UNFIT), Trouble::LedgerUnproven),
            (|seen| seen.ledger = Some(NO_PROOF), Trouble::LedgerUnproven),
            (|seen| seen.ledger = Some(LATE), Trouble::LedgerLate),
            (|seen| seen.ledger = Some(OFF), Trouble::LedgerOff),
            (|seen| seen.ledger = Some(NO_FIRST), Trouble::LedgerCopyLate),
            (|seen| seen.ledger = Some(NO_COPY), Trouble::LedgerCopyLate),
            (|seen| seen.backup_age = LONG, Trouble::BackupOld),
            (|seen| seen.work_late = LONG, Trouble::WorkLate),
            (|seen| seen.most_faults = 3, Trouble::WorkFails),
            (|seen| seen.sending_late = LONG, Trouble::SendingStuck),
            (|seen| seen.many_tries = 1, Trouble::SendingStuck),
            (|seen| seen.failed = 5, Trouble::SendingFailed),
            (|seen| seen.needs_person = 1, Trouble::SendingFailed),
            (
                |seen| seen.database_bytes = 7_000_000_000,
                Trouble::DatabaseFills,
            ),
            (|seen| seen.work_held = true, Trouble::WorkHeld),
        ];
        for (happens, trouble) in faults {
            let mut seen = WELL;
            happens(&mut seen);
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
