//! A studio takes everything along, and another Openmind takes it in.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use jiff::SignedDuration;
use openmind_contract::exports::{
    ExportLines, ExportRows, ExportStarted, Exports, ListExports, ReadAllTables, ReadExport,
    StartExport,
};
use openmind_contract::imports::ImportWork;
use openmind_core::export::{Column, column, has_table};
use openmind_core::id::Export;
use openmind_core::import::csv::line;
use openmind_core::import::{ImportPart, ImportSource};
use openmind_core::sign_in::after;
use openmind_ports::repos::Store as _;

use super::imports::Moving;
use super::office::{ANA, BO, Office};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;

pub fn begins(office: &Office) -> Id<Export> {
    let started: ExportStarted = read(office.act(ANA, &StartExport::example()));
    started.export_id
}

fn word(part: ImportPart) -> String {
    let word = serde_json::to_string(&part).unwrap();
    word.trim_matches('"').to_owned()
}

/// All pages of one list, as the page of the app puts them together.
pub fn list(office: &Office, export: &Id<Export>, part: ImportPart) -> ExportRows {
    let mut whole = ExportRows {
        headers: Vec::new(),
        rows: Vec::new(),
        next: None,
    };
    loop {
        let mut asked = format!("export_id={export}&part={}", word(part));
        if let Some(next) = whole.next.take() {
            asked.push_str("&after=");
            asked.push_str(&next);
        }
        let page: ExportRows = read(office.ask::<ReadExport>(ANA, pairs(&asked)));
        whole.headers = page.headers;
        whole.rows.extend(page.rows);
        whole.next = page.next;
        if whole.next.is_none() {
            return whole;
        }
    }
}

/// Rows by the names of their columns, without numbers that every instance makes for itself, and
/// with clients by their address.
type Said = Vec<BTreeMap<String, String>>;

fn said(office: &Office, export: &Id<Export>, part: ImportPart) -> Said {
    let named = |list: ExportRows| -> Said {
        let names = field_names(&list);
        let rows = list.rows.into_iter();
        let rows = rows.map(|row| names.iter().cloned().zip(row).collect());
        rows.collect()
    };
    let people = named(list(office, export, ImportPart::People));
    let address = |id: &str| {
        let person = people.iter().find(|person| person["person_id"] == id);
        person.map(|person| person["email"].clone()).unwrap()
    };
    let mut rows = named(list(office, export, part));
    for row in &mut rows {
        if let Some(person) = row.get_mut("person_id") {
            *person = address(person);
        }
        row.retain(|name, value| {
            let is_ours = [
                "pass_id",
                "membership_id",
                "session_id",
                "booking_id",
                "sale_id",
            ];
            !value.is_empty() && !is_ours.contains(&name.as_str())
        });
    }
    rows.sort();
    rows
}

/// Everyone of the office has an address of their own, so that they are known in both.
fn with_addresses(moving: Moving) -> Moving {
    moving.office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
           is_primary, verified_at)
         SELECT 'cnt_' || substr(person_id, 5), person_id, 'email',
           lower(given_name) || '@example.org', 0, 1, NULL
         FROM people WHERE NOT EXISTS (SELECT 1 FROM contact_points AS c
           WHERE c.person_id = people.person_id AND kind = 'email');",
    );
    moving
}

const PARTS: [ImportPart; 9] = [
    ImportPart::People,
    ImportPart::Credit,
    ImportPart::GiftCards,
    ImportPart::Passes,
    ImportPart::Memberships,
    ImportPart::Sessions,
    ImportPart::Bookings,
    ImportPart::PastVisits,
    ImportPart::PastSales,
];

pub fn field_names(list: &ExportRows) -> Vec<String> {
    let names = list.headers.iter().map(|field| {
        let name = serde_json::to_string(field).unwrap();
        name.trim_matches('"').to_owned()
    });
    names.collect()
}

/// Takes the lists out of one Openmind and into another, and compares what both say then.
fn carries(from: &Moving, to: &Moving, parts: &[ImportPart]) {
    let export = begins(&from.office);
    for part in parts {
        let whole = list(&from.office, &export, *part);
        let mut text = line(&field_names(&whole));
        for row in &whole.rows {
            text.push_str(&line(row));
        }
        to.brings(*part, &text);
    }
    to.does(ImportWork::Read);
    let view = to.decides();
    assert!(!super::imports::counted(&view).contains("Problem"));
    let view = to.does(ImportWork::Apply);
    assert_eq!(super::imports::off(&view), []);
    let again = begins(&to.office);
    for part in parts {
        let theirs = said(&from.office, &export, *part);
        assert!(!theirs.is_empty(), "{part:?}");
        assert_eq!(theirs, said(&to.office, &again, *part), "{part:?}");
    }
}

#[test]
fn what_one_takes_along_another_takes_in_and_both_say_the_same() {
    let from = with_addresses(Moving::applied());
    from.moves("Gus pays.");
    // One class is only on the web.
    from.office.studio.script(
        "UPDATE sessions SET capacity = 0, online_capacity = 12 WHERE local_on = '2027-01-13'",
    );
    let to = with_addresses(Moving::begin_from(ImportSource::Openmind));
    carries(&from, &to, &PARTS);
}

/// Eve has two passes that begin with their first use, and used one for a class that is over, where
/// nobody noted whether she came.
fn begins_with_use(moving: &Moving) {
    moving.office.studio.script(
        r#"INSERT INTO products VALUES ('prd_00000000080000000000000000',
             'mer_00000000010000000000000000', 'pack', '{"en":{"name":"Five"}}',
             '{"type":"pack","uses":5,"valid":{"starts":"first_use","lasts":{"type":"days","count":30}}}',
             'none', NULL, NULL, 1, 1, NULL);
           INSERT INTO entitlements SELECT 'pas_0000000008000000000000000' || n, person_id,
             'prd_00000000080000000000000000', 'mer_00000000010000000000000000', 'courtesy', NULL, 5, 0,
             NULL, NULL, 'active', 0 FROM people, (SELECT 0 AS n UNION SELECT 1) WHERE given_name = 'Eve';
           UPDATE sessions SET state = 'finished', local_on = '2027-01-04' WHERE local_on = '2027-01-06';
           INSERT INTO entitlement_uses SELECT 'use_00000000080000000000000000',
             'pas_00000000080000000000000001', booking_id, 1, 'booking', 0, 0, NULL, 0
             FROM bookings JOIN people USING (person_id) WHERE given_name = 'Eve';"#,
    );
}

#[test]
fn a_pass_that_began_with_its_first_use_has_its_days_and_an_unmarked_visit_is_there() {
    let from = with_addresses(Moving::applied());
    begins_with_use(&from);
    let export = begins(&from.office);
    let passes = said(&from.office, &export, ImportPart::Passes);
    let mut days: Vec<_> = passes
        .iter()
        .filter(|pass| pass["product"] == "Five")
        .map(|pass| (pass.get("starts_on"), pass.get("expires_on")))
        .collect();
    days.sort();
    let (first, last) = ("2027-01-04".to_owned(), "2027-02-03".to_owned());
    assert_eq!(days, [(None, None), (Some(&first), Some(&last))]);
    let visits = said(&from.office, &export, ImportPart::PastVisits);
    let unmarked = visits.iter().filter(|visit| visit["day"] == first);
    let states: Vec<_> = unmarked.map(|visit| visit.get("booking_state")).collect();
    assert_eq!(states, [None, None]);
}

#[test]
fn a_private_session_comes_along_too() {
    let from = with_addresses(Moving::begin());
    from.brings(
        ImportPart::People,
        "Client ID,First Name,Last Name,Email\n100,Cara,Cole,cara@example.com\n",
    );
    from.brings(
        ImportPart::Appointments,
        "Client ID,Booking ID,Service,Staff,Date,Start Time\n\
         100,7,Private,Ana Diaz,1/8/2027,10:00 AM\n",
    );
    from.has_private_sessions();
    from.does(ImportWork::Read);
    from.decides();
    from.does(ImportWork::Apply);
    let to = with_addresses(Moving::begin_from(ImportSource::Openmind));
    to.has_private_sessions();
    carries(&from, &to, &[ImportPart::People, ImportPart::Appointments]);
}

/// All rows of a table, as whoever takes every table along gets them.
pub(super) fn table(office: &Office, name: &str, with_sensitive: bool) -> Vec<serde_json::Value> {
    let lines = all_lines(office, &begins(office), with_sensitive).into_iter();
    let lines = lines.filter(|line| line["table"] == name);
    lines.map(|line| line["row"].clone()).collect()
}

fn all_lines(office: &Office, export: &Id<Export>, with_sensitive: bool) -> Vec<serde_json::Value> {
    let mut lines = Vec::new();
    let mut after = String::new();
    loop {
        let asked = format!("export_id={export}&with_sensitive={with_sensitive}{after}");
        let page: ExportLines = read(office.ask::<ReadAllTables>(ANA, pairs(&asked)));
        let read = page.lines.iter().map(|line| serde_json::from_str(line));
        lines.extend(read.map(Result::unwrap));
        match page.next {
            Some(next) => after = format!("&after={next}"),
            None => return lines,
        }
    }
}

#[test]
fn every_table_comes_along_without_what_only_opens_doors() {
    let moving = Moving::applied();
    let export = begins(&moving.office);
    let lines = all_lines(&moving.office, &export, false);
    let of = |table: &str| -> Vec<_> {
        let rows = lines.iter().filter(|line| line["table"] == table);
        rows.map(|line| line["row"].clone()).collect()
    };
    assert_eq!(of("people").len(), 7);
    assert_eq!(of("bookings").len(), 2);
    let [card] = &of("gift_cards")[..] else {
        panic!("{lines:?}");
    };
    assert_eq!(card["code"], "ABC123");
    assert!(card.get("code_hash").is_none());
    for table in ["import_rows", "jobs", "auth_sessions"] {
        assert_eq!(of(table).len(), 0, "{table}");
    }
}

/// Everything in the database whose name sounds like a secret, and what becomes of it. Whoever adds
/// one sees here whether it leaves the studio.
#[test]
fn nothing_that_sounds_like_a_secret_leaves_by_accident() {
    let office = Office::open();
    let mut shapes = Vec::new();
    let store = &office.studio.store;
    let looked = store.look(&mut |repos| {
        shapes = repos.exports().shapes()?;
        Ok(())
    });
    looked.unwrap();
    let mut found = String::new();
    for shape in shapes.iter().filter(|shape| has_table(&shape.name)) {
        for name in &shape.columns {
            let sounds = [
                "seal", "hash", "token", "secret", "code", "key", "sha", "pass", "sign",
            ];
            if sounds.iter().any(|sound| name.contains(sound)) {
                let what = match column(&shape.name, name) {
                    Column::Shown => "shown",
                    Column::Opened { .. } => "opened",
                    Column::LeftOut => "left out",
                };
                writeln!(found, "{}.{name}: {what}", shape.name).unwrap();
            }
        }
    }
    let known = include_str!("exported_secrets.txt");
    assert!(found == known, "exported_secrets.txt should be:\n{found}");
}

#[test]
fn only_the_one_who_asked_reads_it_and_only_for_a_day() {
    let mut office = Office::open();
    let refused = office.act(BO, &StartExport::example());
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    let export = begins(&office);
    let exports: Exports = read(office.look::<ListExports>(ANA));
    let [one] = &exports.items[..] else {
        panic!("{exports:?}");
    };
    assert_eq!((&one.export_id, &*one.by_name), (&export, "Ana Diaz"));
    let asks = |office: &Office| {
        let rows = format!("export_id={export}&part=people");
        let tables = format!("export_id={export}");
        [
            code(office.ask::<ReadExport>(ANA, pairs(&rows))),
            code(office.ask::<ReadAllTables>(ANA, pairs(&tables))),
        ]
    };
    assert_eq!(asks(&office), [None, None]);
    office.now = after(office.now, SignedDuration::from_hours(24));
    assert_eq!(asks(&office), [Some(ProblemCode::NotFound); 2]);
}
