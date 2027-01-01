//! While the studio follows, our rules answer what the old system answered, and differences show.

use openmind_contract::imports::{ExplainDifference, GetPractice, Practice};
use openmind_core::business::Business;
use openmind_core::practice::{PracticeAnswer, PracticeQuestion, WhyNot};

use super::*;

const HEADS: &str = "Client ID,Class Name,Class Date,Start Time,Status,Booked At,Cancelled At\n";
const FIRST: &str = "100,Flow,1/6/2027,6:00 PM,Booked,,\n101,Flow,1/6/2027,6:00 PM,Booked,,\n";

impl Moving {
    fn practice(&self) -> Practice {
        let asked = format!("import_id={}", self.import);
        read(self.office.ask::<GetPractice>(ANA, pairs(&asked)))
    }

    /// The old system has these bookings now.
    fn next_day(&self, rows: &str) -> Practice {
        self.catches_up(ImportPart::Bookings, &format!("{HEADS}{rows}"));
        self.practice()
    }

    /// Eve cancelled late there, and in time by our rules. With what a person says about it.
    fn with_late_cancel() -> (Self, ExplainDifference) {
        let moving = Self::applied();
        let late = FIRST.replace("Booked,,\n101", "Late Cancelled,,1/5/2027 8:00 AM\n101");
        let one = moving.next_day(&late).differences.remove(0);
        let says = ExplainDifference {
            import_id: moving.import.clone(),
            question: one.question,
            part: one.part,
            outside_id: one.outside_id.into(),
            note: Some("Our rule is kinder".into()),
        };
        (moving, says)
    }

    fn answers(&self) -> Vec<(PracticeQuestion, PracticeAnswer, PracticeAnswer)> {
        let all = self.practice().differences.into_iter();
        all.map(|one| (one.question, one.theirs, one.ours))
            .collect()
    }

    /// How many were answered, how many differ, and how many of those are open.
    fn sums(&self) -> Vec<(Business, u32, u32, u32)> {
        let lines = self.practice().lines.into_iter();
        lines
            .map(|one| (one.line, one.asked, one.differ, one.unexplained))
            .collect()
    }
}

const NO_DIFFERENCE: [(Business, u32, u32, u32); 1] = [(Business::Classes, 1, 0, 0)];

#[test]
fn the_first_reading_asks_nothing_and_the_same_answer_is_no_difference() {
    let moving = Moving::applied();
    assert_eq!(moving.practice().lines, []);
    let more = "100,Flow,1/13/2027,6:00 PM,Booked,1/5/2027 8:15 AM,\n";
    moving.next_day(&format!("{FIRST}{more}"));
    assert_eq!(moving.sums(), NO_DIFFERENCE);
    // Reading it again asks nothing new, and all is as it was.
    moving.next_day(&format!("{FIRST}{more}"));
    assert_eq!(moving.sums(), NO_DIFFERENCE);
    let bookings = "SELECT count(*) AS n FROM bookings";
    assert_eq!(moving.counts(bookings), 3);
}

#[test]
fn a_booking_that_we_would_not_take_shows_with_the_reason() {
    let moving = Moving::applied();
    // Gus has no pass that still runs.
    let more = "102,Flow,1/13/2027,6:00 PM,Booked,1/5/2027 8:15 AM,\n\
        100,Flow,1/13/2027,6:00 PM,Booked,1/5/2027 8:20 AM,\n";
    moving.next_day(&format!("{FIRST}{more}"));
    let theirs = PracticeAnswer::Booked { paid_with: None };
    let ours = PracticeAnswer::Refused {
        why: WhyNot::NoPass,
    };
    assert_eq!(
        moving.answers(),
        [(PracticeQuestion::Booking, theirs, ours)]
    );
    assert_eq!(moving.sums(), [(Business::Classes, 2, 1, 1)]);
}

#[test]
fn who_came_first_is_asked_first() {
    let moving = Moving::applied();
    let small = CLASSES.replace(
        "Flow,1/13/2027,6:00 PM,7:00 PM,Ana Diaz,12",
        "Flow,1/13/2027,6:00 PM,7:00 PM,Ana Diaz,1",
    );
    moving.brings(ImportPart::Sessions, &small);
    // Both sides give the only place to Flo, who booked before Eve.
    let more = "100,Flow,1/13/2027,6:00 PM,Waitlist,1/5/2027 8:20 AM,\n\
        101,Flow,1/13/2027,6:00 PM,Booked,1/5/2027 8:15 AM,\n";
    moving.next_day(&format!("{FIRST}{more}"));
    assert_eq!(moving.sums(), [(Business::Classes, 2, 0, 0)]);
}

#[test]
fn a_cancel_that_was_late_there_and_in_time_here_is_explained_by_a_person() {
    let moving = Moving::applied();
    let late = FIRST.replace("Booked,,\n101", "Late Cancelled,,1/5/2027 8:00 AM\n101");
    moving.next_day(&late);
    let found = moving.practice().differences;
    let [one] = &found[..] else {
        panic!("{found:?}");
    };
    assert_eq!(
        (&one.theirs, &one.ours),
        (
            &PracticeAnswer::CancelledLate,
            &PracticeAnswer::CancelledInTime
        )
    );
    assert_eq!(
        (&*one.person_name, one.service_name.as_deref()),
        ("Eve Hill", Some("Flow"))
    );
    let mut says = ExplainDifference {
        import_id: moving.import.clone(),
        question: one.question,
        part: one.part,
        outside_id: one.outside_id.clone().into(),
        note: Some("Our rule is kinder".into()),
    };
    assert!(moving.office.act(ANA, &says).is_ok());
    assert_eq!(moving.sums(), [(Business::Classes, 1, 1, 0)]);
    says.note = None;
    assert!(moving.office.act(ANA, &says).is_ok());
    assert_eq!(moving.sums(), [(Business::Classes, 1, 1, 1)]);
    says.outside_id = "another".into();
    let unknown = moving.office.act(ANA, &says);
    assert_eq!(code(unknown), Some(ProblemCode::NotFound));
    // Going back needs none of it.
    assert!(moving.does_undo());
}

#[test]
fn whoever_changes_over_says_why_a_difference_may_stay() {
    let files = [
        (ImportPart::People, PEOPLE),
        (ImportPart::Passes, PASSES),
        (ImportPart::Sessions, CLASSES),
        (ImportPart::Bookings, BOOKINGS),
    ];
    let (moving, _) = Moving::with(&files);
    moving.does(ImportWork::Apply);
    moving.next_day("100,Flow,1/6/2027,6:00 PM,Late Cancelled,,1/5/2027 8:00 AM\n");
    let note = ("note".to_owned(), FieldCode::WrongForm);
    assert_eq!(wrong(moving.cuts_over(None, None)), [note]);
    let found = moving.practice().differences.remove(0);
    let says = ExplainDifference {
        import_id: moving.import.clone(),
        question: found.question,
        part: found.part,
        outside_id: found.outside_id.into(),
        note: Some("Our rule is kinder".into()),
    };
    assert!(moving.office.act(ANA, &says).is_ok());
    assert!(moving.cuts_over(None, None).is_ok());
}

#[test]
fn a_bill_on_another_day_than_ours_shows() {
    let mut moving = Moving::applied();
    moving.office.now = "2027-01-20T14:00:00Z".parse().unwrap();
    moving.catches_up(
        ImportPart::Memberships,
        &MEMBERS.replace("1/20/2027", "2/20/2027"),
    );
    assert_eq!(moving.sums(), NO_DIFFERENCE);
    moving.office.now = "2027-02-20T14:00:00Z".parse().unwrap();
    let odd = MEMBERS.replace("1/20/2027", "3/18/2027");
    moving.catches_up(ImportPart::Memberships, &odd);
    let found = moving.answers();
    let [
        (
            PracticeQuestion::Bill,
            PracticeAnswer::NextBill { on: theirs, .. },
            PracticeAnswer::NextBill { on: ours, .. },
        ),
    ] = &found[..]
    else {
        panic!("{found:?}");
    };
    let days = (theirs.to_string(), ours.to_string());
    assert_eq!(days, ("2027-03-18".to_owned(), "2027-03-20".to_owned()));
}

#[test]
fn a_bill_that_is_moved_or_a_longer_break_is_no_bill() {
    let moving = Moving::applied();
    let later = MEMBERS.replace("1/20/2027", "2/11/2027");
    moving.catches_up(ImportPart::Memberships, &later);
    assert_eq!(moving.sums(), []);
}

#[test]
fn a_place_that_was_given_up_later_counts_as_taken() {
    let moving = Moving::applied();
    let small = CLASSES.replace("Ana Diaz,12", "Ana Diaz,1");
    let flo = "101,Flow,1/13/2027,6:00 PM,Booked,,\n";
    moving.brings(ImportPart::Sessions, &small);
    moving.next_day(flo);
    let gone = flo.replace("Booked,,", "Cancelled,,1/5/2027 8:30 AM");
    let waits = "100,Flow,1/13/2027,6:00 PM,Waitlist,1/5/2027 8:00 AM,\n";
    moving.next_day(&format!("{gone}{waits}"));
    assert_eq!(moving.sums(), [(Business::Classes, 2, 0, 0)]);
}

#[test]
fn a_class_that_the_studio_calls_off_is_no_cancel_of_its_clients() {
    let moving = Moving::applied();
    let first = CLASSES.replace("    Flow,1/6/2027,6:00 PM,7:00 PM,Ana Diaz,12\n", "");
    let first = first.replace("Flow,1/6/2027,6:00 PM,7:00 PM,Ana Diaz,12\n", "");
    moving.brings(ImportPart::Sessions, &first);
    moving.next_day(&FIRST.replace("Booked,,", "Late Cancelled,,1/5/2027 8:00 AM"));
    assert_eq!(moving.sums(), []);
}

#[test]
fn what_was_booked_before_the_last_reading_is_not_asked() {
    let moving = Moving::applied();
    let more = "100,Flow,1/13/2027,6:00 PM,Booked,11/1/2026 8:15 AM,\n";
    moving.next_day(&format!("{FIRST}{more}"));
    assert_eq!(moving.sums(), []);
}

#[test]
fn a_note_stays_when_the_same_is_asked_again() {
    let (moving, says) = Moving::with_late_cancel();
    assert!(moving.office.act(ANA, &says).is_ok());
    let store = &moving.office.studio.store;
    let asked = crate::imports::job::change(store, |repos| {
        let rows = repos.practice().differences(&moving.import, None, 1)?;
        repos.practice().put(&moving.import, &rows[0])
    });
    assert_eq!(asked, Ok(()));
    assert_eq!(moving.sums(), [(Business::Classes, 1, 1, 0)]);
    assert_eq!(
        moving.practice().differences[0].noted_by.as_deref(),
        Some("Ana Diaz")
    );
}
