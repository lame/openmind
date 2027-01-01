//! The old system is read directly, from a made-up Mindbody behind the real adapter.

use jiff::SignedDuration;
use openmind_contract::imports::{ConnectOldSystem, DirectWay, DisconnectOldSystem, ImportBusy};
use openmind_core::id::{Id, Pass};
use openmind_core::import::Verdict;
use openmind_core::pass::UsesLeft;
use openmind_core::secret::Secret;
use openmind_core::variable::{Values, Variable};
use openmind_ports::repos::imports::{ImportRow, Outside};
use openmind_testkit::mindbody::{APP_KEY, PASSWORD, SITE, Studio, USER};
use openmind_testkit::robots::MadeUpRobots;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;
use serde_json::{Value, json};

use super::super::cards::{Nobody, no_apps, no_cards};
use super::*;
use crate::before::{Services, before};
use crate::imports::job;

pub(super) fn client(id: &str, names: (&str, &str), phone: Option<&str>) -> Value {
    let email = format!("{}@example.com", names.0.to_lowercase());
    json!({
        "Id": id, "FirstName": names.0, "LastName": names.1, "Email": email,
        "MobilePhone": phone, "BirthDate": "1990-03-14T00:00:00", "Active": true,
        "SendPromotionalEmails": id == "100",
    })
}

pub(super) fn class(id: u32, day: &str, booked: u32) -> Value {
    json!({
        "Id": id, "ClassScheduleId": 1, "IsCanceled": false, "MaxCapacity": 12, "TotalBooked": booked,
        "StartDateTime": format!("{day}T18:00:00"), "EndDateTime": format!("{day}T19:00:00"),
        "ClassDescription": { "Id": 3, "Name": "Flow" }, "Staff": { "Id": 4, "Name": "Ana Diaz" },
        "Location": { "Id": 1 },
    })
}

pub(super) fn visit(id: u32, (class, day): (Option<u32>, &str), client: &str, came: bool) -> Value {
    json!({
        "Id": id, "ClassId": class, "ClientId": client, "Name": "Flow",
        "StartDateTime": format!("{day}T18:00:00"), "SignedIn": came,
        "LateCancelled": false, "Missed": false, "ServiceId": 55, "ServiceName": "Ten classes",
    })
}

pub(super) fn pass(id: u32, client: &str, left: i64) -> Value {
    json!({
        "Id": id, "ClientID": client, "ProductId": 9, "Name": "Ten classes", "Count": 10,
        "Remaining": left, "PaymentDate": "2026-12-01T00:00:00", "ActiveDate": "2026-12-01T00:00:00",
        "ExpirationDate": "2027-03-01T00:00:00", "Returned": false, "Current": true,
    })
}

pub(super) fn studio() -> Studio {
    Studio {
        clients: vec![
            client("100", ("Eve", "Hill"), Some("(305) 555-0101")),
            client("101", ("Flo", "Ives"), None),
            client("102", ("Gus", "Jay"), None),
        ],
        classes: vec![
            class(5, "2027-01-04", 1),
            class(7, "2027-01-06", 2),
            class(8, "2027-01-13", 0),
        ],
        visits: vec![
            visit(1, (None, "2026-11-02"), "100", true),
            visit(2, (Some(5), "2027-01-04"), "100", true),
            visit(3, (Some(7), "2027-01-06"), "100", false),
            visit(4, (Some(7), "2027-01-06"), "101", false),
        ],
        services: vec![pass(55, "100", 7), pass(56, "101", 3)],
        sales: vec![json!({
            "Id": 70, "ClientId": "100", "SaleDateTime": "2026-12-01T12:00:00",
            "PurchasedItems": [{ "Id": 9, "Description": "Ten classes", "TotalAmount": 200.0 }],
            "Payments": [{ "Id": 1, "Type": "Visa", "Amount": 200.0 }],
        })],
        ..Studio::default()
    }
}

/// An import of a Mindbody studio that can be read directly.
pub(super) fn opened() -> Moving {
    let mut moving = Moving::begin();
    let key = (Variable::MindbodyAppKey, Secret::new(APP_KEY.to_owned()));
    moving.office.studio.secrets.variables = Values::from_iter([key]);
    *moving.old.studio.borrow_mut() = studio();
    moving
}

pub(super) fn connected() -> Moving {
    let moving = opened();
    moving.connects(PASSWORD).unwrap();
    moving
}

impl Moving {
    pub(super) fn wish(&self, password: &str) -> ConnectOldSystem {
        ConnectOldSystem {
            import_id: self.import.clone(),
            site: SITE.to_owned().into(),
            user: USER.to_owned().into(),
            password: Token(Secret::new(password.to_owned())),
            country_code: Some("1".into()),
        }
    }

    pub(super) fn asks_to_connect(&self, by: u8, wish: &ConnectOldSystem) -> Outcome {
        let input = serde_json::to_string(wish).unwrap();
        let actor = self.office.person(by);
        let ask = Ask {
            now: self.office.now,
            ..self.office.studio.ask(&actor)
        };
        let services = Services {
            sign_in: &Nobody,
            programs: &Nobody,
            accounts: &no_cards(),
            apps: &no_apps(),
            old_systems: &self.systems,
            texting: &Phones::default(),
            videos: &VideoShelf::default(),
            rooms: &LiveHouse::default(),
            robots: &MadeUpRobots,
        };
        let store = &self.office.studio.store;
        let said = before(
            services,
            store,
            &ask,
            (ConnectOldSystem::FACTS.path, &input),
        );
        let said = said.now_or_never().unwrap()?;
        let ask = Ask {
            outside: said.as_ref(),
            ..ask
        };
        let key = self.office.studio.ids.next("press-of-a-button");
        let sent = Sent {
            input: Input::Json(&input),
            idempotency_key: Some(&key),
        };
        execute::<ConnectOldSystem>(store, &ask, sent)
    }

    pub(super) fn connects(&self, password: &str) -> Outcome {
        self.asks_to_connect(ANA, &self.wish(password))
    }

    pub(super) fn after_hours(&mut self, hours: i64) {
        let later = SignedDuration::from_hours(hours);
        self.office.now = self.office.now.checked_add(later).unwrap();
    }

    /// All is read, decided and brought over.
    pub(super) fn brought() -> Self {
        let moving = connected();
        moving.does(ImportWork::Fetch);
        moving.decides();
        moving.does(ImportWork::Apply);
        moving.old.asked();
        moving
    }

    pub(super) fn lets(&self, change: impl FnOnce(&mut Studio)) {
        change(&mut self.old.studio.borrow_mut());
    }
}

/// The visits left of the pass that an old number stands for, here. `None`: without a limit.
pub(super) fn pass_left(moving: &Moving, old_id: &str) -> Option<u32> {
    let old_id = old_id.to_owned();
    let found: Result<Option<u32>, DbFault> = job::change(&moving.office.studio.store, |repos| {
        let rows =
            repos
                .imports()
                .find(&moving.import, ImportPart::Passes, Outside::Id(&old_id))?;
        let row = rows.into_iter().next();
        let Some(our_id) = row.and_then(|row| row.our_id) else {
            return Ok(None);
        };
        let Ok(pass_id) = our_id.parse::<Id<Pass>>() else {
            return Ok(None);
        };
        let pass = repos.passes().get(&pass_id)?;
        Ok(pass.and_then(|pass| match pass.facts.left {
            UsesLeft::Unlimited => None,
            UsesLeft::Count(n) => Some(n),
        }))
    });
    found.unwrap()
}

#[test]
fn a_studio_comes_over_without_files() {
    let moving = connected();
    let account = moving.view().account.unwrap();
    assert_eq!(
        (account.site.as_str(), account.needs_sign_in),
        (SITE, false)
    );
    moving.does(ImportWork::Fetch);
    let view = moving.decides();
    let wanted = "People Create 3, Passes Create 2, Sessions Create 2, Sessions Over 1, \
        Bookings Create 2, Bookings Over 1, PastVisits Create 2, PastSales Create 1";
    assert_eq!(counted(&view), wanted);
    assert_eq!(view.fetched_at, Some(moving.office.now));
    assert_eq!((view.files.len(), view.asked), (0, None));
    let view = moving.does(ImportWork::Apply);
    assert_eq!((view.state, off(&view)), (ImportState::Applied, vec![]));
    // What it says of a client is said, in the way that all files are.
    let all = moving.all();
    let has = |table: &str, text: &str| all[table].iter().any(|row| row.contains(text));
    assert!(
        all.values()
            .flatten()
            .any(|row| row.contains("+13055550101"))
            && has("people", "1990-03-14")
    );
    // Only the one who said yes there gets news here.
    assert_eq!(
        all["consents"]
            .iter()
            .filter(|row| row.contains("granted"))
            .count(),
        1
    );
    assert!(has("past_sales", "20000"));
    // The password stands nowhere.
    let texts = all.values().flatten();
    assert!(
        texts
            .clone()
            .all(|row| !row.contains(PASSWORD) && !row.contains("token-"))
    );
}

#[test]
fn the_same_again_changes_nothing() {
    let moving = Moving::brought();
    let before = without_new_ids(of_the_studio(moving.all()));
    for work in [ImportWork::Fetch, ImportWork::FetchAll] {
        let view = moving.does(work);
        assert!(
            view.counts
                .iter()
                .all(|one| matches!(one.verdict, Verdict::Same | Verdict::Over)),
            "{}",
            counted(&view)
        );
        moving.does(ImportWork::Apply);
        assert_eq!(without_new_ids(of_the_studio(moving.all())), before);
    }
}

#[test]
fn once_a_day_what_is_new_comes_over_by_itself() {
    let mut moving = Moving::brought();
    moving.works();
    assert_eq!(moving.old.asked(), [""; 0]);
    moving.lets(|studio| {
        studio.clients.push(client("103", ("Hal", "Kay"), None));
        studio.classes[2]["TotalBooked"] = json!(1);
        studio
            .visits
            .push(visit(9, (Some(8), "2027-01-13"), "103", false));
        studio.services.push(pass(57, "103", 9));
        // Eve is not coming tomorrow.
        studio.visits.remove(2);
        studio.services[0]["Remaining"] = json!(8);
    });
    moving.after_hours(24);
    moving.works();
    let view = moving.view();
    assert_eq!(
        (view.state, view.busy, &view.fault),
        (ImportState::Applied, None, &None)
    );
    assert_eq!(view.fetched_at, Some(moving.office.now));
    assert_eq!(off(&view), []);
    let bookings = moving.all()["bookings"].len();
    assert_eq!(bookings, 2, "Flo tomorrow, and Hal next week");
    // Of the clients, only those with something new were asked about.
    let asked = moving.old.asked();
    let about = |what: &str| asked.iter().filter(|one| *one == what).count();
    assert_eq!(
        (about("client/clientvisits"), about("client/clientservices")),
        (0, 3)
    );
}

/// A connection may show at first what a person has not looked at. That is left to them.
#[test]
fn nothing_comes_over_by_itself_before_a_person_did_it_once() {
    let mut moving = connected();
    moving.does(ImportWork::Fetch);
    moving.decides();
    moving.after_hours(24);
    moving.works();
    let view = moving.view();
    assert_eq!(
        (view.state, view.fetched_at),
        (ImportState::Open, Some(moving.office.now))
    );
}

#[test]
fn a_studio_that_seems_to_be_emptied_is_left_alone() {
    let mut moving = connected();
    let first = moving.office.now;
    moving.lets(|studio| {
        let more = (0..30).map(|number| class(100 + number, "2027-02-01", 0));
        studio.classes.extend(more);
        // Each at a time of its own.
        for (number, class) in (0_i64..).zip(&mut studio.classes) {
            let day = first + SignedDuration::from_hours(48 * (number + 1));
            let day = day.to_string();
            let day = day.get(..10).unwrap();
            class["StartDateTime"] = json!(format!("{day}T18:00:00"));
            class["EndDateTime"] = json!(format!("{day}T19:00:00"));
        }
    });
    moving.does(ImportWork::Fetch);
    moving.decides();
    moving.does(ImportWork::Apply);
    let sessions = moving.all()["sessions"].len();
    assert!(sessions > 30);
    moving.lets(|studio| studio.classes.clear());
    moving.after_hours(24);
    moving.works();
    let view = moving.view();
    assert_eq!(
        (view.busy, view.fault.as_deref()),
        (None, Some("gone_much"))
    );
    assert_eq!(moving.all()["sessions"].len(), sessions);
    // It waits for a person, also on the days after.
    moving.old.asked();
    moving.after_hours(48);
    moving.works();
    assert_eq!(moving.old.asked(), [""; 0]);
    // Who looked at it may go on.
    moving.does(ImportWork::Apply);
    assert!(moving.all().get("sessions").map_or(0, Vec::len) < sessions);
}

#[test]
fn a_door_that_closed_is_opened_again() {
    let moving = connected();
    assert_eq!(moving.old.signed_in(), 1);
    moving.old.closes();
    moving.does(ImportWork::Fetch);
    assert_eq!(moving.old.signed_in(), 2);
    moving.does(ImportWork::Fetch);
    assert_eq!(moving.old.signed_in(), 2);
}

#[test]
fn a_password_that_changed_stops_it_until_someone_connects_again() {
    let mut moving = Moving::brought();
    moving.old.changes_password();
    moving.after_hours(24);
    moving.works();
    let view = moving.view();
    assert!(view.account.unwrap().needs_sign_in);
    assert_eq!(
        (view.busy, view.fault.as_deref()),
        (None, Some("signed_out_there"))
    );
    // It is tried once, not each hour, or the other company would lock the person out.
    moving.old.asked();
    moving.after_hours(30);
    moving.works();
    assert_eq!(moving.old.asked(), [""; 0]);
    assert_eq!(
        wrong(moving.runs(ImportWork::Fetch)),
        [("account".to_owned(), FieldCode::Missing)]
    );
    moving.connects("another").unwrap();
    moving.does(ImportWork::Fetch);
}

#[test]
fn what_we_do_not_understand_is_no_empty_studio() {
    let moving = Moving::brought();
    let before = without_new_ids(of_the_studio(moving.all()));
    moving.old.breaks(Some("Classes"));
    moving.runs(ImportWork::Fetch).unwrap();
    moving.works();
    assert_eq!(moving.view().fault.as_deref(), Some("not_understood"));
    assert_eq!(without_new_ids(of_the_studio(moving.all())), before);
    moving.old.breaks(None);
    moving.does(ImportWork::Fetch);
}

#[test]
fn a_system_that_is_down_is_asked_later_and_goes_on_where_it_was() {
    let mut moving = connected();
    moving.runs(ImportWork::Fetch).unwrap();
    moving.old.is_down(true);
    let actor = Actor::Job(OwnWork::TimedJobs);
    let step = |moving: &Moving| {
        let ask = Ask {
            now: moving.office.now,
            ..moving.office.studio.ask(&actor)
        };
        let next = job::run_due(moving.kept(), &moving.systems, &ask);
        next.now_or_never().unwrap().unwrap()
    };
    assert!(step(&moving) > moving.office.now);
    let view = moving.view();
    assert_eq!(
        (view.busy, view.asked),
        (Some(ImportBusy::Fetching), Some(0))
    );
    assert!(view.fault.is_some());
    moving.old.is_down(false);
    moving.after_hours(1);
    moving.works();
    let view = moving.view();
    assert_eq!((view.busy, view.fault), (None, None));
    assert!(view.fetched_at.is_some());
}

#[test]
fn a_reading_can_be_stopped() {
    let moving = connected();
    moving.runs(ImportWork::Fetch).unwrap();
    let stop = DisconnectOldSystem {
        import_id: moving.import.clone(),
    };
    moving.office.act(ANA, &stop).unwrap();
    moving.works();
    let view = moving.view();
    assert_eq!(
        (view.busy, view.account, view.fetched_at),
        (None, None, None)
    );
    assert_eq!(moving.old.asked(), ["usertoken/issue"]);

    let moving = connected();
    moving.runs(ImportWork::Fetch).unwrap();
    assert!(moving.does_undo());
}

#[test]
fn going_back_leaves_nothing_of_it() {
    let moving = opened();
    let before = of_the_studio(moving.all());
    moving.connects(PASSWORD).unwrap();
    moving.does(ImportWork::Fetch);
    moving.decides();
    moving.does(ImportWork::Apply);
    assert!(moving.does_undo());
    let mut after = of_the_studio(moving.all());
    let connections = after.remove("connections").unwrap();
    assert_eq!(connections.len(), 1);
    assert!(connections[0].contains(r#""-99",null,null,null,"key","removed""#));
    let mut before = before;
    before.remove("connections");
    assert_eq!(after, before);
    assert_eq!(moving.all().get("import_rows").map_or(0, Vec::len), 0);
}

#[test]
fn only_whoever_runs_the_company_connects_it() {
    let moving = opened();
    let refused = moving.asks_to_connect(BO, &moving.wish(PASSWORD));
    assert!(refused.is_err());
    assert_eq!(moving.old.signed_in(), 0);
    assert_eq!(
        wrong(moving.connects("guess")),
        [("password".to_owned(), FieldCode::WrongForm)]
    );
    let odd = ConnectOldSystem {
        site: "9 X: 1".into(),
        ..moving.wish(PASSWORD)
    };
    assert_eq!(
        wrong(moving.asks_to_connect(ANA, &odd)),
        [("site".to_owned(), FieldCode::WrongForm)]
    );
    assert!(moving.view().account.is_none());
}

#[test]
fn without_a_key_of_ours_only_files_work() {
    let mut moving = opened();
    assert_eq!(moving.view().direct, DirectWay::Open);
    moving.office.studio.secrets.variables = Values::default();
    assert_eq!(moving.view().direct, DirectWay::NeedsKey);
    assert!(moving.connects(PASSWORD).is_err());
    let other = Moving::begin_from(ImportSource::Csv);
    assert_eq!(other.view().direct, DirectWay::FilesOnly);
}

const WITH_VALUE: &str = "Client ID,Pass ID,Pricing Option,Remaining,Count,Purchase Date,Expiration Date,Amount Paid,Remaining Value\n\
    100,55,Ten classes,7,10,12/1/2026,3/1/2027,$200.00,$70.00\n\
    101,56,Ten classes,3,10,12/1/2026,3/1/2027,$200.00,\n";

pub(super) fn said_of(moving: &Moving, part: ImportPart, name: &'static str) -> Value {
    let sql = "SELECT record_json AS it FROM import_rows WHERE part = ? AND outside_id = ?";
    let part = serde_json::to_value(part).unwrap();
    let about = [part.as_str().unwrap().into(), name.into()];
    let store = &moving.office.studio.store.0;
    let found: Result<Vec<String>, DbFault> =
        store.look(|tx| tx.rows(sql, &about, |row| row.text("it")));
    serde_json::from_str(&found.unwrap().remove(0)).unwrap()
}

/// Mindbody does not say what a pass cost. A file does, and a later direct reading leaves it.
#[test]
fn what_only_a_file_says_stays() {
    let moving = Moving::brought();
    moving.brings(ImportPart::Passes, WITH_VALUE);
    moving.does(ImportWork::Read);
    moving.does(ImportWork::Apply);
    moving.does(ImportWork::Fetch);
    let of = |name| said_of(&moving, ImportPart::Passes, name);
    assert_eq!(
        (&of("55")["price"], &of("55")["value_left"]),
        (&json!("20000"), &json!("7000"))
    );
    // One visit of seven was used meanwhile, and a seventh of the value with it.
    moving.lets(|studio| studio.services[0]["Remaining"] = json!(6));
    moving.does(ImportWork::FetchAll);
    assert_eq!(
        (&of("55")["price"], &of("55")["value_left"]),
        (&json!("20000"), &json!("6000"))
    );
    // Nobody said what is left of this one, so it follows from the price.
    assert_eq!(
        (&of("56")["price"], &of("56")["value_left"]),
        (&json!("20000"), &Value::Null)
    );
    moving.does(ImportWork::Apply);
    // The visit of tomorrow is taken there by now, and comes back with its seventh to be taken here.
    let left = "SELECT sum(value_cents) AS n FROM entitlements";
    assert_eq!(moving.counts(left), 7_000 + 6_000);
}

#[test]
fn a_file_that_nobody_read_yet_waits_for_its_turn() {
    let moving = Moving::brought();
    moving.brings(ImportPart::Passes, WITH_VALUE);
    let view = moving.does(ImportWork::Fetch);
    assert_eq!(view.files.len(), 1);
    moving.does(ImportWork::Read);
    // The next one has all of it, so the file is of no use any more.
    let view = moving.does(ImportWork::FetchAll);
    assert_eq!(view.files.len(), 0);
}

#[test]
fn what_waits_for_a_person_does_not_come_over_with_the_daily_reading() {
    let mut moving = Moving::brought();
    let more = format!("{PEOPLE}104,Ida,Lee,ida@example.com,,,\n");
    moving.brings(ImportPart::People, &more);
    moving.does(ImportWork::Read);
    let ida = "SELECT count(*) AS n FROM people WHERE given_name = 'Ida'";
    for _ in 0..2 {
        moving.after_hours(24);
        moving.works();
        assert_eq!(moving.counts(ida), 0);
        assert_eq!(moving.view().fetched_at, Some(moving.office.now));
    }
    // From then on it goes by itself again.
    moving.does(ImportWork::Apply);
    assert_eq!(moving.counts(ida), 1);
    moving.lets(|studio| studio.clients.push(client("103", ("Hal", "Kay"), None)));
    moving.after_hours(24);
    moving.works();
    let hal = "SELECT count(*) AS n FROM people WHERE given_name = 'Hal'";
    assert_eq!(moving.counts(hal), 1);
}

#[test]
fn a_number_that_we_cannot_read_takes_none_away() {
    let phones = "SELECT count(*) AS n FROM contact_points WHERE value = '+13055550101'";
    let moving = Moving::brought();
    assert_eq!(moving.counts(phones), 1);
    let again = ConnectOldSystem {
        country_code: None,
        ..moving.wish(PASSWORD)
    };
    // Whoever only typed the password again.
    moving.asks_to_connect(ANA, &again).unwrap();
    let view = moving.does(ImportWork::Fetch);
    assert!(
        view.counts
            .iter()
            .all(|one| one.part != ImportPart::People || one.troubled == 0)
    );
    // Even if nobody says the code any more.
    let disconnect = DisconnectOldSystem {
        import_id: moving.import.clone(),
    };
    moving.office.act(ANA, &disconnect).unwrap();
    moving.asks_to_connect(ANA, &again).unwrap();
    moving.does(ImportWork::Fetch);
    moving.does(ImportWork::Apply);
    assert_eq!(moving.counts(phones), 1);
    // An empty one does.
    moving.lets(|studio| studio.clients[0]["MobilePhone"] = Value::Null);
    moving.does(ImportWork::Fetch);
    moving.does(ImportWork::Apply);
    assert_eq!(moving.counts(phones), 0);
}

#[test]
fn a_sign_in_that_does_not_open_any_more_is_asked_for() {
    let mut moving = Moving::brought();
    moving
        .office
        .studio
        .script("UPDATE connections SET credentials_sealed = 'x' || credentials_sealed WHERE credentials_sealed IS NOT NULL");
    moving.after_hours(24);
    // It ends.
    moving.works();
    let view = moving.view();
    assert_eq!(view.fault.as_deref(), Some("signed_out_there"));
    assert!(view.account.unwrap().needs_sign_in);
    moving.connects(PASSWORD).unwrap();
    moving.does(ImportWork::Fetch);
}

#[test]
fn who_came_is_put_right_days_later() {
    let mut moving = Moving::brought();
    let of = |moving: &Moving, outcome: &str| {
        let visits = moving.words("past_visits");
        visits.matches(outcome).count()
    };
    let came = of(&moving, "attended");
    // Nobody put down who came to tomorrow's class for four days.
    for _ in 0..5 {
        moving.after_hours(24);
        moving.works();
    }
    assert_eq!((of(&moving, "attended"), of(&moving, "unknown")), (came, 2));
    moving.lets(|studio| {
        studio.visits[2]["SignedIn"] = json!(true);
        studio.visits[3]["Missed"] = json!(true);
    });
    moving.after_hours(24);
    moving.works();
    let now = (
        of(&moving, "attended"),
        of(&moving, "no_show"),
        of(&moving, "unknown"),
    );
    assert_eq!(now, (came + 1, 1, 0));
    // One that was wrong is put right too.
    moving.lets(|studio| {
        studio.visits[2]["SignedIn"] = json!(false);
        studio.visits[2]["Missed"] = json!(true);
    });
    moving.after_hours(24);
    moving.works();
    assert_eq!((of(&moving, "attended"), of(&moving, "no_show")), (came, 2));
}

/// A busy day has more bookings than the days after it.
#[test]
fn what_is_simply_over_is_not_missed() {
    let mut moving = connected();
    moving.lets(|studio| {
        for number in 0..30_u32 {
            let id = format!("{}", 200 + number);
            let name = format!("Guest{number}");
            studio.clients.push(client(&id, (&name, "Many"), None));
            let mine = visit(300 + number, (Some(7), "2027-01-06"), &id, false);
            studio.visits.push(mine);
        }
        studio.classes[1]["MaxCapacity"] = json!(40);
    });
    moving.does(ImportWork::Fetch);
    moving.decides();
    moving.does(ImportWork::Apply);
    assert!(moving.all()["bookings"].len() > 30);
    moving.after_hours(48);
    moving.works();
    let view = moving.view();
    assert_eq!((view.busy, view.fault), (None, None));
    assert_eq!(moving.all().get("bookings").map_or(0, Vec::len), 0);
}

#[test]
fn a_pass_that_was_given_back_is_over() {
    let moving = Moving::brought();
    let good = "SELECT count(*) AS n FROM entitlements WHERE state = 'active'";
    assert_eq!(moving.counts(good), 2);
    moving.lets(|studio| studio.services[1]["Returned"] = json!(true));
    // Flo is booked, so this reading asks for her passes.
    moving.does(ImportWork::Fetch);
    moving.does(ImportWork::Apply);
    assert_eq!(moving.counts(good), 1);
}

/// An answer can come after a person stopped the reading and began another.
#[test]
fn an_answer_for_an_earlier_round_is_dropped() {
    let moving = connected();
    moving.runs(ImportWork::Fetch).unwrap();
    let store = &moving.office.studio.store;
    let asked = job::change(store, |repos| repos.imports().get(&moving.import));
    let asked = asked.unwrap().unwrap();
    let actor = Actor::Job(OwnWork::TimedJobs);
    let ask = moving.office.studio.ask(&actor);
    let heard = |round| {
        let mut count = 0_u32;
        let of_round = ImportRow {
            round,
            ..asked.clone()
        };
        let went = job::in_step((store, &of_round), &ask, |_| {
            count = count.saturating_add(1);
            Ok(job::Went::On)
        });
        went.unwrap();
        count
    };
    assert_eq!((heard(asked.round), heard(asked.round + 1)), (1, 0));
}
