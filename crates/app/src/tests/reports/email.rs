//! The numbers by email.

use openmind_contract::reports::{GetMyReportEmail, ReportEmail, SetMyReportEmail};
use openmind_core::report::Every;
use openmind_ports::messages::OutgoingMessage;

use super::super::telling::mail_at;
use super::*;

impl Desk {
    fn with_an_address() -> Self {
        let desk = Self::open();
        super::super::telling::give_addresses(desk.office());
        desk.office().studio.script(
            "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
             VALUES ('cnt_00000000010000000000000000', 'per_00000000010000000000000000', 'email', 'ana@example.com', 1);",
        );
        desk
    }

    fn wants(&self, person: u8, every: Option<Every>) -> Option<ProblemCode> {
        let studio_id = None;
        code(self.act(person, &SetMyReportEmail { every, studio_id }))
    }

    /// The emails with numbers that came by then.
    fn numbers_by(&self, now: &str) -> Vec<OutgoingMessage> {
        self.office().studio.script("UPDATE jobs SET next_at = 0;");
        let mail = mail_at(self.office(), now).into_iter();
        mail.filter(|one| one.subject.contains("numbers")).collect()
    }
}

#[test]
fn the_week_comes_once_all_its_visits_are_known() {
    let mut desk = Desk::with_an_address();
    desk.give_pass(EVE, 1);
    let class = desk.class("2027-01-05", 4);
    let eve = desk.has(EVE, &class);
    desk.at("2027-01-05T23:10:00Z");
    desk.came(eve);
    assert_eq!(desk.wants(ANA, Some(Every::Week)), None);
    let wish: ReportEmail = read(desk.office().look::<GetMyReportEmail>(ANA));
    assert_eq!((wish.every, wish.studio_id), (Some(Every::Week), None));

    // The week ends on Sunday, the 10th. It comes on Tuesday at seven, in New York.
    assert_eq!(desk.numbers_by("2027-01-11T15:00:00Z").len(), 0);
    assert_eq!(desk.numbers_by("2027-01-12T11:50:00Z").len(), 0);
    let mail = desk.numbers_by("2027-01-12T12:05:00Z");
    let [mail] = mail.as_slice() else {
        panic!("one email, not {}", mail.len());
    };
    assert_eq!(mail.to.as_str(), "ana@example.com");
    for wanted in [
        "Monday, January 4, 2027 to Sunday, January 10, 2027",
        "Visits to classes: 1 (before: 0)",
        "Places used: 25% (before: none)",
        "New clients: 1 (before: 0)",
        "What the visits were worth: $100.00 (before: $0.00)",
    ] {
        assert!(mail.text.contains(wanted), "{wanted} in {}", mail.text);
    }
    assert!(!mail.text.contains("Eve"), "no client is named");
    assert_eq!(desk.numbers_by("2027-01-12T18:00:00Z").len(), 0, "once");
}

#[test]
fn whoever_stops_it_or_may_not_see_it_any_more_gets_none() {
    let desk = Desk::with_an_address();
    assert_eq!(
        desk.wants(BO, Some(Every::Week)),
        Some(ProblemCode::NotAllowed)
    );
    assert!(desk.office().give(ANA, BO, Role::Manager, Some(1)).is_ok());
    assert_eq!(desk.wants(BO, Some(Every::Week)), None);
    assert_eq!(desk.wants(ANA, Some(Every::Week)), None);
    assert_eq!(desk.numbers_by("2027-01-11T15:00:00Z").len(), 0);
    desk.office()
        .studio
        .script("UPDATE role_grants SET revoked_at = 1 WHERE role = 'manager';");
    assert_eq!(desk.wants(ANA, None), None);
    assert_eq!(desk.numbers_by("2027-01-12T15:00:00Z").len(), 0);
}
