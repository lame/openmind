//! The numbers by email.

use openmind_contract::reports::{GetMyReportEmail, GetSalesReport, ReportEmail, SetMyReportEmail};
use openmind_core::report::Every;
use openmind_ports::messages::OutgoingMessage;

use super::super::apart::Asking;
use super::super::telling::mail_at;
use super::*;

impl Desk {
    fn with_an_address() -> Self {
        let desk = Self::open();
        super::super::telling::give_addresses(desk.office());
        desk.office().studio.script(
            "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
             VALUES ('cnt_00000000010000000000000000', 'per_00000000010000000000000000', 'email', 'ana@example.com', 1);
             INSERT INTO authenticators (person_id, secret_sealed, last_step, confirmed_at)
             VALUES ('per_00000000010000000000000000', 'sealed', 0, 0);",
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
        let is_about =
            |one: &OutgoingMessage| ["numbers", "números"].map(|word| one.subject.contains(word));
        mail.filter(|one| is_about(one).contains(&true)).collect()
    }
}

#[test]
fn the_numbers_go_only_to_someone_who_has_a_second_factor() {
    let desk = Desk::with_an_address();
    desk.office().studio.script("DELETE FROM authenticators");
    assert_eq!(desk.wants(ANA, Some(Every::Week)), None);
    assert_eq!(desk.numbers_by("2027-01-12T12:05:00Z").len(), 0);

    let desk = Desk::with_an_address();
    assert_eq!(desk.wants(ANA, Some(Every::Week)), None);
    assert_eq!(desk.numbers_by("2027-01-12T12:05:00Z").len(), 1);
}

#[test]
fn the_week_comes_once_all_its_visits_are_known() {
    for has_copy in [false, true] {
        the_week_comes(has_copy);
    }
}

fn the_week_comes(has_copy: bool) {
    let mut desk = Desk::with_an_address();
    if has_copy {
        Asking::at(&desk.office().studio, desk.office().now).fill();
    }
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
    says_the_week(&desk.numbers_by("2027-01-12T12:05:00Z"));
    assert_eq!(desk.numbers_by("2027-01-12T18:00:00Z").len(), 0, "once");
    let asked = desk.office().studio.beside.asked.get();
    assert_eq!(asked > 0, has_copy);
}

fn says_the_week(mail: &[OutgoingMessage]) {
    let [mail] = mail else {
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

/// The one email there is by then.
fn only(desk: &Desk, now: &str) -> String {
    let mut mail = desk.numbers_by(now);
    assert_eq!(mail.len(), 1);
    mail.remove(0).text
}

/// Studio 1 takes dollars, and this other one too until `sql` changes it.
fn with_another_studio(sql: &'static str) -> Desk {
    let desk = Desk::with_an_address();
    desk.office().studio.script(
        "INSERT INTO studios (studio_id, style, merchant_id, slug, name, time_zone, locale, policy_json, state, created_at, version)
         SELECT 'stu_00000000020000000000000000', style, merchant_id, 'y', 'Y', time_zone, locale, policy_json, state, created_at, version
         FROM studios WHERE studio_id = 'stu_00000000010000000000000000';",
    );
    desk.office().studio.script(sql);
    desk
}

#[test]
fn the_month_of_one_studio_comes_in_their_language() {
    let desk = Desk::with_an_address();
    desk.office().studio.script(
        "UPDATE people SET locale = 'es-US' WHERE person_id = 'per_00000000010000000000000000';",
    );
    let wish = SetMyReportEmail {
        every: Some(Every::Month),
        studio_id: Some(id(1)),
    };
    assert_eq!(code(desk.act(ANA, &wish)), None);
    assert_eq!(desk.numbers_by("2027-02-01T15:00:00Z").len(), 0);
    let text = only(&desk, "2027-02-02T12:05:00Z");
    for wanted in [
        "Tu mes en números",
        "1 de enero de 2027",
        "31 de enero",
        "Vendido",
        "\nX\n",
    ] {
        assert!(text.contains(wanted), "{wanted} in {text}");
    }
}

#[test]
fn studios_with_different_currencies_have_no_sum() {
    let desk = with_another_studio(
        "INSERT INTO merchants SELECT 'mer_00000000020000000000000000', 'Bay', 'EUR', time_zone, tax_mode, state, live_from_at, created_at
         FROM merchants LIMIT 1;
         UPDATE studios SET merchant_id = 'mer_00000000020000000000000000' WHERE slug = 'y';",
    );
    let month = asked("2027-01-01", "2027-01-31");
    let look = |more: &str| {
        let asked = format!("{month}{more}");
        code(desk.office().ask::<GetSalesReport>(ANA, pairs(&asked)))
    };
    assert_eq!(look(""), Some(ProblemCode::TwoCurrencies));
    assert_eq!(look("&studio_id=stu_00000000020000000000000000"), None);
    assert_eq!(desk.wants(ANA, Some(Every::Week)), None);
    assert_eq!(desk.numbers_by("2027-01-11T15:00:00Z").len(), 0);
    let text = only(&desk, "2027-01-12T12:05:00Z");
    assert!(text.contains("different currencies"), "{text}");
    assert!(text.contains("Visits to classes: 0"), "{text}");
}
