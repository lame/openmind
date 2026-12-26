//! What goes into the folder of a studio at Google.

use jiff::civil::{Date, date};
use openmind_contract::books::CloseMonth;
use openmind_core::books::{self as rules, SoldAs, SourceKind};
use openmind_testkit::google::DriveFile;

use super::super::books::{about, cents};
use super::*;

const TABLE: &str = "text/csv";

impl Rig {
    /// A visit in the middle of a month brought in this much.
    fn earned(&self, month: &str, amount: i64) {
        // No pass was sold for it, so the books do not agree with the rest.
        self.classes.office.studio.is_spoiled.set(true);
        let at = format!("{month}-15T15:00:00Z");
        let source = about(SourceKind::PassUse, &format!("{month}/{amount}"));
        let posting = rules::earned(SoldAs::Classes, cents(amount));
        let written = self.classes.office.writes(&at, source, posting);
        assert_eq!(written, Ok(()));
    }

    fn closes(&self, through: Date) {
        let merchant_id = None;
        self.act(&CloseMonth {
            merchant_id,
            through,
        })
        .unwrap();
    }

    /// The first time some months with money in them. Then one more of them is closed each time.
    pub(super) fn closes_a_month(&self, number: u8) {
        if number == 1 {
            for month in ["2026-10", "2026-11", "2026-12"] {
                self.earned(month, 2_000);
            }
            return;
        }
        let month = i8::try_from(number).unwrap().saturating_add(8);
        self.closes(date(2026, month, 1).last_of_month());
    }

    fn tables(&self) -> Vec<DriveFile> {
        let mut all = self.google.files();
        all.retain(|file| file.kind == TABLE);
        all.sort_by(|one, other| one.name.cmp(&other.name));
        all
    }

    fn a_day_later(&self) {
        self.clock.pass(SignedDuration::from_hours(24));
        self.works();
    }
}

fn with_november() -> Rig {
    let rig = Rig::open();
    rig.earned("2026-11", 2_000);
    rig.connects(DRIVE);
    rig.works();
    assert_eq!(rig.tables().len(), 1);
    rig
}

#[test]
fn a_month_that_is_over_has_a_table() {
    let rig = with_november();
    // This month is not over.
    rig.earned("2027-01", 900);
    rig.a_day_later();
    let files = rig.google.files();
    assert_eq!(files[0].name, "Harbour Yoga");
    let [table] = &rig.tables()[..] else {
        panic!("{files:?}");
    };
    assert_eq!(table.name, "2026-11 Money report, Harbour.csv");
    let lines: Vec<&str> = table.content.lines().collect();
    assert_eq!(
        lines,
        [
            "\u{feff}Money report,Harbour",
            "Month,2026-11",
            "\"This month is not closed yet, so it can still change.\"",
            "",
            "Income,USD",
            "Classes and sessions,20.00",
            "Income,20.00",
            "",
            "Costs,USD",
            "Costs,0.00",
            "",
            "Income less costs,USD",
            "Income less costs,20.00",
            "",
            "What the studio has at the end of the month,USD",
            "",
            "What it owes at the end of the month,USD",
            "Paid and not used yet,-20.00",
        ]
    );
}

#[test]
fn a_month_that_changes_later_changes_there_until_it_is_closed() {
    let rig = with_november();
    rig.earned("2026-11", 500);
    rig.works_later();
    assert!(rig.tables()[0].content.contains("Income,20.00"));
    rig.a_day_later();
    assert!(rig.tables()[0].content.contains("Income,25.00"));
    rig.closes(date(2026, 11, 30));
    rig.works_later();
    assert!(rig.tables()[0].content.contains("This month is closed."));
    // All before it is closed too, and never looked at again.
    let asked = rig.google.asked();
    let open = "SELECT count(*) AS n FROM folder_files WHERE is_final = 0";
    assert_eq!(rig.classes.office.studio.count(open), 1);
    rig.works_later();
    assert_eq!(rig.google.asked(), asked);
}

#[test]
fn a_lost_answer_makes_no_second_file() {
    let rig = Rig::open();
    rig.earned("2026-11", 2_000);
    rig.connects(DRIVE);
    // An id and the folder, then whether it is there, an id, and the file itself, twice.
    let mut mishaps = [Mishap::None; 6];
    mishaps[4] = Mishap::LoseAnswer;
    mishaps[5] = Mishap::LoseAnswer;
    rig.google.meets(&mishaps);
    rig.works();
    rig.works_later();
    let tables = rig.tables();
    assert_eq!(tables.len(), 1);
    assert!(tables[0].content.contains("Income,20.00"));
    assert_eq!(rig.how(DRIVE), (LinkState::Working, None));
}

#[test]
fn a_folder_in_the_bin_stops_the_connection() {
    let rig = with_november();
    rig.google.bins("Harbour Yoga");
    rig.a_day_later();
    let paused = (LinkState::Paused, Some(LinkTrouble::PlaceGone));
    assert_eq!(rig.how(DRIVE), paused);
    // Whoever connects again wants a new one, with all in it.
    rig.connects(DRIVE);
    rig.works();
    assert_eq!(rig.how(DRIVE), (LinkState::Working, None));
    assert_eq!(rig.tables().len(), 2);
}

#[test]
fn a_file_that_a_person_removed_does_not_come_back() {
    let rig = with_november();
    rig.google.deletes("2026-11");
    rig.earned("2026-11", 500);
    rig.earned("2026-12", 700);
    for _ in 0..3 {
        rig.a_day_later();
    }
    let tables = rig.tables();
    assert_eq!(tables.len(), 1);
    assert!(tables[0].name.starts_with("2026-12"));
    assert_eq!(rig.how(DRIVE), (LinkState::Working, None));
}

#[test]
fn a_table_that_is_refused_holds_up_no_other() {
    let rig = Rig::open();
    rig.google.refuses("2026-12 Money report, Harbour.csv");
    rig.earned("2026-11", 2_000);
    rig.earned("2026-12", 2_000);
    rig.connects(DRIVE);
    rig.works();
    assert_eq!(rig.tables().len(), 1);
    let refused = (LinkState::Working, Some(LinkTrouble::Refused));
    assert_eq!(rig.how(DRIVE), refused);
    rig.google.takes_all();
    rig.a_day_later();
    assert_eq!(rig.tables().len(), 2);
    assert_eq!(rig.how(DRIVE), (LinkState::Working, None));
}

#[test]
fn a_month_that_adds_up_to_nothing_says_so() {
    for is_closed in [false, true] {
        let rig = with_november();
        rig.earned("2026-11", -2_000);
        if is_closed {
            rig.closes(date(2026, 11, 30));
        }
        rig.a_day_later();
        let table = &rig.tables()[0].content;
        assert!(table.contains("Income,0.00"), "{table}");
        assert_eq!(table.contains("This month is closed."), is_closed);
    }
}

#[test]
fn a_no_about_one_file_is_told_from_one_about_the_account() {
    for (reason, tables) in [
        ("insufficientFilePermissions", 1),
        ("storageQuotaExceeded", 0),
    ] {
        let rig = Rig::open();
        let newest = "2026-12 Money report, Harbour.csv";
        rig.google.refuses_with(newest, (403, reason));
        rig.earned("2026-11", 2_000);
        rig.earned("2026-12", 2_000);
        rig.connects(DRIVE);
        rig.works();
        assert_eq!(rig.tables().len(), tables);
        let refused = (LinkState::Working, Some(LinkTrouble::Refused));
        assert_eq!(rig.how(DRIVE), refused);
    }
}

#[test]
fn what_was_refused_is_tried_again_after_six_hours() {
    let rig = Rig::open();
    rig.google.refuses("2026-11 Money report, Harbour.csv");
    rig.earned("2026-11", 2_000);
    rig.connects(DRIVE);
    rig.works();
    rig.google.takes_all();
    rig.clock.pass(SignedDuration::from_hours(5));
    rig.works();
    assert_eq!(rig.tables().len(), 0);
    rig.clock.pass(SignedDuration::from_hours(1));
    rig.works();
    assert_eq!(rig.tables().len(), 1);
}

#[test]
fn a_month_closed_a_year_later_is_written_a_last_time() {
    let rig = with_november();
    rig.clock.pass(SignedDuration::from_hours(24 * 400));
    rig.works();
    rig.closes(date(2026, 11, 30));
    rig.works_later();
    assert!(rig.tables()[0].content.contains("This month is closed."));
}

#[test]
fn many_months_go_there_in_a_few_turns() {
    let rig = Rig::open();
    for month in 3..=12 {
        rig.earned(&format!("2026-{month:02}"), 2_000);
    }
    rig.connects(DRIVE);
    for _ in 0..3 {
        rig.works_later();
    }
    assert_eq!(rig.tables().len(), 10);
}

#[test]
fn a_lost_answer_to_the_table_changes_nothing() {
    let rig = Rig::open();
    rig.earned("2026-11", 2_000);
    rig.connects(DRIVE);
    let mut mishaps = [Mishap::None; 8];
    mishaps[5..].fill(Mishap::LoseAnswer);
    rig.google.meets(&mishaps);
    rig.works();
    rig.works_later();
    let tables = rig.tables();
    assert_eq!(tables.len(), 1);
    assert!(tables[0].content.contains("Income,20.00"));
    assert_eq!(rig.how(DRIVE), (LinkState::Working, None));
}

/// One account, two apps: the right of one must outlast the end of the other.
#[test]
fn drive_goes_on_when_the_calendar_is_disconnected() {
    let rig = with_november();
    rig.connects(CALENDAR);
    rig.works();
    rig.disconnects(CALENDAR);
    rig.works_later();
    rig.closes(date(2026, 11, 30));
    rig.works_later();
    assert!(rig.tables()[0].content.contains("This month is closed."));
}
