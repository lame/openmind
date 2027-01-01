//! Clients who had two numbers in the old system, and are one here.

use openmind_contract::joining::JoinRecords;
use openmind_core::import::plan::Compared;

use super::*;

impl Moving {
    pub fn called(&self, name: &str) -> Id<Person> {
        let find = "SELECT person_id AS id FROM people WHERE given_name = ?";
        let store = &self.office.studio.store.0;
        let found: Result<Vec<String>, DbFault> =
            store.look(|tx| tx.rows(find, &[name.into()], |row| row.text("id")));
        found.unwrap().remove(0).parse().unwrap()
    }

    /// The second goes into the first.
    pub fn joins(&self, keep: &str, other: &str) -> Outcome {
        let join = JoinRecords {
            keep_id: self.called(keep),
            other_id: self.called(other),
        };
        self.office.act(ANA, &join)
    }
}

const GONE: &str = "SELECT count(*) AS n FROM people WHERE state = 'merged'";
const COMING: &str = "SELECT count(*) AS n FROM bookings AS b JOIN people AS p USING (person_id)
    WHERE p.state = 'merged'";

#[test]
fn a_later_reading_finds_the_one_that_stayed() {
    let moving = Moving::applied();
    let before = moving.view().compared;
    let credit = moving.holds("client_credit");
    let joined = moving.joins("Eve", "Gus");
    assert!(joined.is_ok(), "{joined:?}");
    let view = moving.catches_up(ImportPart::People, PEOPLE);
    assert_eq!(view.state, ImportState::Applied);
    assert_eq!(moving.holds("client_credit"), credit);
    // Two numbers there are one person here. All else is as it was.
    let others = |all: &[Compared]| -> Vec<Compared> {
        let kept = all.iter().filter(|one| one.measure != Measure::People);
        kept.copied().collect()
    };
    assert_eq!(others(&view.compared), others(&before));
    assert_eq!((moving.counts(GONE), moving.counts(COMING)), (1, 0));
}

#[test]
fn an_undo_leaves_whom_staff_joined() {
    let moving = Moving::applied();
    assert!(moving.joins("Eve", "Gus").is_ok());
    assert!(moving.does_undo());
    let people = moving.words("people");
    assert!(
        people.contains("Eve") && !people.contains("Flo"),
        "{people}"
    );
    assert_eq!(moving.counts("SELECT count(*) AS n FROM entitlements"), 0);
}
