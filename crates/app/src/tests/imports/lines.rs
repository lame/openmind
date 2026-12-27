//! A studio changes over one line of its business at a time, and the rest goes on following.

use openmind_contract::bookings::{BookForClient, WhenFull};
use openmind_contract::passes::GivePass;
use openmind_core::business::Business;
use openmind_core::id::{Product, Session};

use super::*;

/// A workshop of ours, and passes that are only for it.
pub const WORKSHOP: &str = "INSERT INTO services VALUES ('svc_00000000900000000000000000', 'workshop',
       'sound-bath', '{\"en\":{\"name\":\"Sound bath\",\"summary\":\"\",\"description\":\"\"}}', 90, 10,
       'in_person', NULL, NULL, 1);
     INSERT INTO products VALUES ('prd_00000000900000000000000000', 'mer_00000000010000000000000000',
       'pack', '{\"en\":{\"name\":\"Two baths\",\"summary\":\"\"}}',
       '{\"type\":\"pack\",\"uses\":2,\"valid\":{\"starts\":\"purchase\",\"lasts\":{\"type\":\"forever\"}}}',
       'none', NULL, NULL, 0, 1, NULL);
     INSERT INTO product_coverage (product_id, line, service_id)
     VALUES ('prd_00000000900000000000000000', 1, 'svc_00000000900000000000000000');";
pub const BATH_PASS: &str = "100,Two baths,2,2,12/1/2026,3/1/2027,$60.00\n";
pub const BATH: &str = "Sound bath,1/9/2027,6:00 PM,7:30 PM,Ana Diaz,10\n";
pub const IN_BATH: &str = "102,Sound bath,1/9/2027,6:00 PM,Booked\n";
const USES: &str = "SELECT coalesce(sum(uses), 0) AS n FROM entitlement_uses
    JOIN entitlements USING (entitlement_id) WHERE product_id = 'prd_00000000900000000000000000'";
const OTHER_USES: &str = "SELECT coalesce(sum(uses), 0) AS n FROM entitlement_uses
    JOIN entitlements USING (entitlement_id) WHERE product_id <> 'prd_00000000900000000000000000'";

impl Moving {
    /// Everything is here, and follows. `passes` are those of the workshop.
    pub fn with_workshop(passes: &str) -> Self {
        let moving = Self::read_with(passes, IN_BATH);
        moving.does(ImportWork::Apply);
        moving
    }

    /// Read, and not brought over yet.
    pub fn read_with(passes: &str, bookings: &str) -> Self {
        let moving = Self::begin();
        moving.office.studio.script(WORKSHOP);
        for (part, text) in ALL {
            let more = [
                (ImportPart::Passes, passes),
                (ImportPart::Sessions, BATH),
                (ImportPart::Bookings, bookings),
            ];
            let more = more.iter().find(|(one, _)| one == part);
            let more = more.map_or("", |(_, more)| *more);
            moving.brings(*part, &format!("{text}{more}"));
        }
        moving.does(ImportWork::Read);
        moving.decides();
        moving
    }

    pub fn cuts(&self, lines: &[Business], off: Option<&str>) -> Outcome {
        let cut_over = CutOver {
            import_id: self.import.clone(),
            autopay_off_on: off.map(|day| day.parse().unwrap()),
            note: Some("Gus pays.".to_owned()),
            lines: Some(lines.to_vec()),
        };
        self.office.act(ANA, &cut_over)
    }

    pub fn starts(&self, lines: &[Business], off: Option<&str>) -> ImportInfo {
        let started = self.cuts(lines, off);
        assert!(started.is_ok(), "{started:?}");
        self.works();
        self.view()
    }

    fn session(&self, day: &str) -> Id<Session> {
        let mut found = Vec::new();
        let read: Result<_, DbFault> = self.office.studio.store.0.look(|tx| {
            found = tx.rows(
                "SELECT session_id AS id FROM sessions WHERE local_on = ?",
                &[day.into()],
                |row| row.text("id"),
            )?;
            Ok(())
        });
        read.unwrap();
        found.remove(0).parse().unwrap()
    }

    fn ten_classes(&self) -> Id<Product> {
        let mut found = Vec::new();
        let read: Result<_, DbFault> = self.office.studio.store.0.look(|tx| {
            let sql = "SELECT product_id AS id FROM products WHERE copy_json LIKE '%Ten classes%'";
            found = tx.rows(sql, &[], |row| row.text("id"))?;
            Ok(())
        });
        read.unwrap();
        found.remove(0).parse().unwrap()
    }

    fn gives_eve(&self, product_id: Id<Product>) -> Outcome {
        let person_id = self.eve();
        self.office.act(
            ANA,
            &GivePass {
                person_id,
                product_id,
            },
        )
    }

    pub fn books_eve(&self, day: &str) -> Outcome {
        self.office.act(
            ANA,
            &BookForClient {
                session_id: self.session(day),
                person_id: self.eve(),
                when_full: WhenFull::Refuse,
                ..BookForClient::example()
            },
        )
    }

    /// Whether the books say what clients still have to get of what runs here.
    pub fn books_are_right(&self) -> bool {
        let mut all = Vec::new();
        let compared = self.office.studio.store.look(&mut |repos| {
            all = repos.books().compare(&id(1))?;
            Ok(())
        });
        compared.unwrap();
        all.iter().all(|one| one.books == one.counted)
    }
}

pub const BATH_DAY: &str = "2027-01-09";
const CLASS_DAY: &str = "2027-01-13";
pub const BOTH_OTHERS: [Business; 2] = [Business::PrivateSessions, Business::Classes];

#[test]
fn workshops_run_here_while_classes_go_on_following() {
    let moving = Moving::with_workshop(BATH_PASS);
    assert_eq!(moving.view().follows, Business::ALL);
    let early = moving.books_eve(BATH_DAY);
    assert_eq!(code(early), Some(ProblemCode::NotLive));
    let view = moving.starts(&[Business::Workshops], None);
    assert_eq!((view.state, view.live), (ImportState::Applied, true));
    assert_eq!(view.follows, BOTH_OTHERS);
    // Only the two baths are in the books, and not the ten classes, the card or the credit.
    assert_eq!(moving.holds("deferred_revenue"), -6_000);
    assert_eq!(moving.holds("gift_card_liability"), 0);
    assert_eq!(moving.holds("client_credit"), 0);
    assert!(moving.books_are_right());
}

#[test]
fn only_what_runs_here_can_be_booked_and_nothing_is_taken_back() {
    let moving = Moving::with_workshop(BATH_PASS);
    moving.starts(&[Business::Workshops], None);
    let other = moving.books_eve(CLASS_DAY);
    assert_eq!(code(other), Some(ProblemCode::NotLive));
    let booked = moving.books_eve(BATH_DAY);
    assert!(booked.is_ok(), "{booked:?}");
    assert_eq!(moving.counts(USES), 1);
    let refused = moving.runs(ImportWork::Undo);
    assert_eq!(code(refused), Some(ProblemCode::NotOpen));
}

#[test]
fn a_later_round_leaves_what_runs_here_as_it_is() {
    let moving = Moving::with_workshop(BATH_PASS);
    moving.starts(&[Business::Workshops], None);
    assert!(moving.books_eve(BATH_DAY).is_ok());
    let bookings = "Client ID,Class Name,Class Date,Start Time,Status\n\
        100,Flow,1/6/2027,6:00 PM,Booked\n101,Flow,1/13/2027,6:00 PM,Booked\n\
        101,Sound bath,1/9/2027,6:00 PM,Booked\n";
    let view = moving.catches_up(ImportPart::Bookings, bookings);
    assert!(counted(&view).contains("Bookings Same 3, Bookings Problem 1"));
    let new = moving.rows(ImportPart::Bookings);
    assert!(found(&new).contains(&(TroubleKind::RunsHere, Field::BookingId)));
    let here = "SELECT count(*) AS n FROM bookings JOIN sessions USING (session_id)
        WHERE service_id = 'svc_00000000900000000000000000'";
    assert_eq!((moving.counts(here), moving.counts(USES)), (2, 1));
    let view = moving.catches_up(
        ImportPart::Passes,
        &PASSES.replace("classes,7", "classes,6"),
    );
    assert!(counted(&view).contains("Passes Same 3"));
    assert_eq!(moving.counts(USES), 1);
    assert!(moving.books_are_right());
}

#[test]
fn the_rest_comes_later_and_the_books_are_the_same_as_after_one_day() {
    let at_once = Moving::with_workshop(BATH_PASS);
    at_once.moves("Gus pays.");
    let moving = Moving::with_workshop(BATH_PASS);
    moving.starts(&[Business::Workshops], None);
    let missing = ("autopay_off_on".to_owned(), FieldCode::WrongForm);
    assert_eq!(wrong(moving.cuts(&[Business::Classes], None)), [missing]);
    let again = moving.cuts(&[Business::Workshops], None);
    assert_eq!(wrong(again), [("lines".to_owned(), FieldCode::WrongForm)]);
    let view = moving.starts(&[Business::Classes], Some("2027-01-05"));
    assert_eq!(view.follows, [Business::PrivateSessions]);
    // Nobody is billed before a person says so, though not all has moved.
    assert_eq!((view.state, view.bills_wait), (ImportState::Applied, true));
    assert!(moving.runs(ImportWork::StartBilling).is_ok());
    let view = moving.starts(&[Business::PrivateSessions], None);
    assert_eq!((view.state, view.follows.len()), (ImportState::Moved, 0));
    for account in [
        "deferred_revenue",
        "gift_card_liability",
        "client_credit",
        "opening_equity",
    ] {
        assert_eq!(moving.holds(account), at_once.holds(account), "{account}");
    }
    assert!(moving.books_are_right() && at_once.books_are_right());
}

#[test]
fn a_pass_that_the_old_system_keeps_pays_for_nothing_here() {
    let moving = Moving::with_workshop("");
    moving.starts(&[Business::Workshops], None);
    let before = moving.counts(OTHER_USES);
    let booked = moving.books_eve(BATH_DAY);
    assert!(booked.is_ok(), "{booked:?}");
    assert_eq!(moving.counts(OTHER_USES), before);
    // Nor does staff change what is only followed, or give more of it.
    let ours = "prd_00000000900000000000000000".parse().unwrap();
    assert!(moving.gives_eve(ours).is_ok());
    let theirs = moving.gives_eve(moving.ten_classes());
    assert_eq!(code(theirs), Some(ProblemCode::NotLive));
}

#[test]
fn time_passes_only_for_what_runs_here() {
    let mut moving = Moving::with_workshop(BATH_PASS);
    moving.starts(&[Business::Workshops], None);
    moving.at("2027-01-08T23:30:00Z");
    let reminded = "SELECT count(*) AS n FROM effects WHERE once_key LIKE 'remind_of_visit:%'";
    // Gus is in the workshop. Eve and Flo were in a class, and the old system reminds them.
    assert_eq!(moving.counts(reminded), 1);
    let settled = "SELECT count(*) AS n FROM bookings WHERE state NOT IN ('booked')";
    assert_eq!(moving.counts(settled), 0);
    let billed = "SELECT count(*) AS n FROM billing_periods WHERE earned_cents > 0";
    assert_eq!(moving.counts(billed), 0);
    moving.at("2027-03-10T14:00:00Z");
    let over = "SELECT count(*) AS n FROM entitlements WHERE state = 'expired'";
    assert_eq!(moving.counts(over), 1);
    assert!(moving.books_are_right());
}

#[test]
fn a_studio_can_begin_with_what_hangs_on_no_line() {
    let moving = Moving::with_workshop(BATH_PASS);
    let view = moving.starts(&[], None);
    assert_eq!((view.live, view.follows.len()), (true, 3));
    assert_eq!(moving.holds("deferred_revenue"), 0);
    for day in [BATH_DAY, CLASS_DAY] {
        let refused = moving.books_eve(day);
        assert_eq!(code(refused), Some(ProblemCode::NotLive), "{day}");
    }
    let nothing_new = moving.cuts(&[], None);
    assert_eq!(
        wrong(nothing_new),
        [("lines".to_owned(), FieldCode::WrongForm)]
    );
}
