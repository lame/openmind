//! Imports pass over a client who was erased here, and never bring them back.

use openmind_contract::erasing::ErasePerson;
use openmind_contract::imports::{ImportInfo, ImportWork};
use openmind_core::id::{Id, Merchant, Person, Studio};
use openmind_core::import::{ImportPart, ImportSource, Verdict};
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::{Ending, Store};
use openmind_testkit::mindbody::NEWS_KEY;

use super::super::imports::{
    Moving, brought_moving, direct_connected, notice_connection, notice_count, notice_created,
    notice_deliver, notice_put_key,
};
use super::super::office::ANA;
use super::back::Back;
use super::*;
use crate::checkout::news::News;
use crate::erasing::client_mark;

const EVE_NO: u8 = 5;
const ERASED_RECORD: &str = "INSERT INTO people
  (person_id, given_name, family_name, state, created_at, updated_at)
  VALUES ('per_00000000050000000000000000', 'Eve', 'Marsh', 'active', 0, 0);
  INSERT INTO contact_points
  (contact_point_id, person_id, kind, value, sign_in, is_primary) VALUES
  ('cnt_00000000950000000000000000', 'per_00000000050000000000000000', 'email',
   'eve@example.com', 1, 1),
  ('cnt_00000000960000000000000000', 'per_00000000050000000000000000', 'phone',
   '+12025550155', 0, 1);";

fn erase_eve(office: &Office) -> Id<Person> {
    office.studio.script(ERASED_RECORD);
    let person = id::<Person>(EVE_NO);
    let erase = ErasePerson {
        person_id: person.clone(),
        typed_name: "Eve Marsh".into(),
    };
    assert!(office.act(ANA, &erase).is_ok());
    let mark = client_mark(
        &office.studio.secrets.root,
        &id::<Merchant>(1),
        "mindbody",
        "100",
    );
    let done: Result<(), DbFault> = office.studio.store.change(&mut |repos| {
        repos.erasing().add_mark(&person, &mark)?;
        Ok(Ending::Keep)
    });
    done.unwrap();
    person
}

fn read_then_decide(moving: &Moving) -> ImportInfo {
    let view = moving.does(ImportWork::Read);
    if view.names.is_empty() {
        view
    } else {
        moving.decides()
    }
}

fn person_named(office: &Office, given: &str, family: &str) -> Id<Person> {
    let sql: &'static str =
        "SELECT person_id AS id FROM people WHERE given_name = ?1 AND family_name = ?2";
    let mut found = Vec::new();
    let read: Result<(), DbFault> = office.studio.store.0.look(|tx| {
        found = tx.rows(sql, &[given.into(), family.into()], |row| row.text("id"))?;
        Ok(())
    });
    read.unwrap();
    found.remove(0).parse().unwrap()
}

fn settle_for_erasure(office: &Office, person: &Id<Person>) {
    let id: openmind_ports::database::SqlValue = person.as_str().into();
    let done: Result<(), DbFault> = office.studio.store.0.transact(|tx| {
        tx.run(
            "UPDATE entitlements SET state = 'expired' WHERE person_id = ?",
            std::slice::from_ref(&id),
        )?;
        tx.run(
            "UPDATE bookings SET state = 'cancelled', hold_expires_at = NULL, cancelled_at = 0,
               version = version + 1 WHERE person_id = ? AND state IN
               ('held', 'waitlisted', 'offered', 'booked')",
            std::slice::from_ref(&id),
        )?;
        Ok(())
    });
    done.unwrap();
}

fn row_of(moving: &Moving, outside_id: &str) -> Option<(String, Option<String>)> {
    let import = moving.view().import_id;
    let mut found = Vec::new();
    let read: Result<(), DbFault> = moving.office.studio.store.0.look(|tx| {
        found = tx.rows(
            "SELECT verdict, our_id FROM import_rows WHERE import_id = ?1
               AND part = 'people' AND outside_id = ?2",
            &[import.as_str().into(), outside_id.into()],
            |row| Ok((row.text("verdict")?, row.maybe_text("our_id")?)),
        )?;
        Ok(())
    });
    read.unwrap();
    found.into_iter().next()
}

#[test]
fn a_file_passes_over_an_erased_client_without_trouble() {
    let moving = Moving::begin();
    erase_eve(&moving.office);
    moving.brings(
        ImportPart::People,
        "Client ID,Full Name,Email\n100,Eve Marsh,\n200,Eve Hill,eve@example.com\n",
    );
    moving.brings(
        ImportPart::Bookings,
        "Email,Class Name,Class Date,Start Time,Status\n\
         eve@example.com,Flow,1/6/2027,6:00 PM,Booked\n",
    );
    let view = read_then_decide(&moving);
    assert!(view.counts.iter().all(|count| count.troubled == 0));
    assert_eq!(moving.counts("SELECT count(*) AS n FROM import_rows"), 0);
    assert_eq!(
        moving.counts("SELECT coalesce(sum(rows_read), 0) AS n FROM import_files"),
        0
    );
    let root = &moving.office.studio.secrets.root;
    let marks = marks_of(&moving.office.studio, EVE_NO);
    assert!(marks.contains(&client_mark(root, &id::<Merchant>(1), "mindbody", "200")));
}

#[test]
fn another_client_with_the_same_address_and_another_given_name_comes_over() {
    let moving = Moving::begin();
    erase_eve(&moving.office);
    moving.brings(
        ImportPart::People,
        "Client ID,First Name,Last Name,Email\n300,Flo,Ives,eve@example.com\n",
    );
    read_then_decide(&moving);
    moving.does(ImportWork::Apply);
    assert_eq!(
        moving.counts(
            "SELECT count(*) AS n FROM people WHERE given_name = 'Flo' AND family_name = 'Ives'"
        ),
        1
    );
    assert_eq!(
        moving.counts("SELECT count(*) AS n FROM contact_points WHERE value = 'eve@example.com'"),
        1
    );
}

#[test]
fn eve_who_signed_up_anew_is_linked_as_anyone_else() {
    let moving = Moving::begin();
    erase_eve(&moving.office);
    moving.office.studio.script(
        "INSERT INTO people
           (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000090000000000000000', 'Eve', 'Marsh', 'active', 0, 0);
         INSERT INTO contact_points
           (contact_point_id, person_id, kind, value, sign_in, is_primary)
         VALUES ('cnt_00000000990000000000000000', 'per_00000000090000000000000000',
           'email', 'eve@example.com', 1, 1);",
    );
    moving.brings(
        ImportPart::People,
        "Client ID,First Name,Last Name,Email\n400,Eve,Marsh,eve@example.com\n",
    );
    read_then_decide(&moving);
    let new = id::<Person>(9);
    assert_eq!(
        row_of(&moving, "400"),
        Some(("link".to_owned(), Some(new.to_string())))
    );
    moving.does(ImportWork::Apply);
    assert_eq!(
        moving.counts(
            "SELECT count(*) AS n FROM people WHERE given_name = 'Eve'
               AND family_name = 'Marsh' AND state = 'active'"
        ),
        1
    );
    // Her address here is another one now. She is still who the import linked.
    moving.office.studio.script(
        "UPDATE contact_points SET value = 'new@example.com'
         WHERE contact_point_id = 'cnt_00000000990000000000000000';",
    );
    let root = &moving.office.studio.secrets.root;
    let night: Result<(), DbFault> = moving.office.studio.store.change(&mut |repos| {
        crate::imports::erased::forget_staged(repos, root)?;
        Ok(Ending::Keep)
    });
    night.unwrap();
    assert!(row_of(&moving, "400").is_some());
}

#[test]
fn the_direct_reading_passes_over_an_erased_client() {
    let moving = direct_connected();
    erase_eve(&moving.office);
    moving.does(ImportWork::Fetch);
    let view = moving.decides();
    assert!(
        view.counts
            .iter()
            .all(|count| count.verdict != Verdict::Problem)
    );
    assert_eq!(
        moving.counts(
            "SELECT count(*) AS n FROM import_rows
             WHERE outside_id = '100' OR who = '100'
               OR record_json LIKE '%eve@example.com%' OR record_json LIKE '%Eve%'"
        ),
        0
    );
    moving.does(ImportWork::Apply);
    assert_eq!(
        moving.counts("SELECT count(*) AS n FROM people WHERE given_name = 'Eve'"),
        0
    );
    assert_eq!(
        moving.counts("SELECT count(*) AS n FROM contact_points WHERE value = 'eve@example.com'"),
        0
    );
}

#[test]
fn a_notice_of_an_erased_client_is_taken_but_not_kept() {
    let moving = brought_moving();
    notice_put_key(&moving, NEWS_KEY);
    let eve = person_named(&moving.office, "Eve", "Hill");
    settle_for_erasure(&moving.office, &eve);
    let erase = ErasePerson {
        person_id: eve,
        typed_name: "Eve Hill".into(),
    };
    assert!(moving.office.act(ANA, &erase).is_ok());
    let name = notice_connection(&moving);
    let booking = notice_created("m1", "2027-01-05T13:00:00Z", 7, 3, "100");
    assert_eq!(notice_deliver(&moving, &name, &booking), News::Taken);
    assert_eq!(notice_count(&moving), 0);
}

#[test]
fn a_copy_from_the_middle_of_an_import_forgets_a_staged_client() {
    let back = Back::open();
    back.studio().script(
        "UPDATE import_rows
           SET our_id = NULL, other_name = 'eve@example.com',
             record_json = '{\"person_id\":\"OLD-5\",\"email\":\"eve@example.com\",\"given_name\":\"Eve\",\"family_name\":\"Marsh\"}'
         WHERE import_id = 'imp_00000000010000000000000000' AND part = 'people';
         INSERT INTO import_files (file_id, import_id, name, bytes, part_bytes, head_json,
           layout_json, read_in, rows_read, added_at)
         VALUES ('fil_00000000950000000000000000', 'imp_00000000010000000000000000',
           'clients.csv', 10, 10, '{}', '{}', 1, 1, 0);",
    );
    let old = back.back_up();
    back.scene.erased();
    assert!(matches!(
        back.try_to(&old, false).unwrap(),
        openmind_contract::upkeep::RestoreAnswer::Restored { .. }
    ));
    for table in [
        "import_rows",
        "import_files",
        "old_notices",
        "old_answers",
        "unheard_bookings",
    ] {
        let sql = format!("SELECT count(*) AS n FROM {table}");
        let sql: &'static str = Box::leak(sql.into_boxed_str());
        assert_eq!(back.studio().count(sql), 0, "{table}");
    }
    assert_eq!(
        back.studio().count(
            "SELECT count(*) AS n FROM erasure_errands
             WHERE service = 'files'
               AND reference = 'fil_00000000950000000000000000'"
        ),
        1
    );
}

#[test]
fn a_number_of_an_old_system_counts_only_at_its_merchant() {
    let office = Office::open();
    office.studio.script(
        "INSERT INTO merchants VALUES
           ('mer_00000000020000000000000000', 'Second', 'USD', 'America/New_York', 'none',
            'setup', NULL, 0);
         INSERT INTO studios VALUES
           ('stu_00000000020000000000000000', 'both', 'mer_00000000020000000000000000',
            'second', 'Second', 'America/New_York', 'en', '{}', 'open', 0, 1);",
    );
    erase_eve(&office);
    let moving = Moving::begin_at(office, ImportSource::Mindbody, id::<Studio>(2));
    moving.brings(
        ImportPart::People,
        "Client ID,First Name,Last Name,Email\n100,Flo,Ives,flo@example.com\n",
    );
    let view = read_then_decide(&moving);
    assert!(
        view.counts.iter().all(|count| count.troubled == 0),
        "{:?}",
        view.counts
    );
    assert_eq!(row_of(&moving, "100"), Some(("create".to_owned(), None)));
    moving.does(ImportWork::Apply);
    assert_eq!(
        moving.counts(
            "SELECT count(*) AS n FROM people
             WHERE given_name = 'Flo' AND family_name = 'Ives'"
        ),
        1
    );
}

#[test]
fn erasing_a_client_forgets_what_an_import_staged_for_them() {
    let moving = Moving::begin();
    let ann = id::<Person>(9);
    moving.office.studio.script(
        "INSERT INTO people
           (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000090000000000000000', 'Ann', 'Lee', 'active', 0, 0);
         INSERT INTO contact_points
           (contact_point_id, person_id, kind, value, sign_in, is_primary)
         VALUES ('cnt_00000000990000000000000000', 'per_00000000090000000000000000',
           'email', 'ann@example.com', 1, 1);",
    );
    moving.brings(
        ImportPart::People,
        "Client ID,First Name,Last Name,Email\n100,Ann,Marsh,ann@example.com\n",
    );
    read_then_decide(&moving);
    assert_eq!(row_of(&moving, "100"), Some(("create".to_owned(), None)));
    let erase = ErasePerson {
        person_id: ann,
        typed_name: "Ann Lee".into(),
    };
    assert!(moving.office.act(ANA, &erase).is_ok());
    assert_eq!(
        moving.counts(
            "SELECT count(*) AS n FROM import_rows
             WHERE who LIKE '%ann@example.com%' OR other_name LIKE '%ann@example.com%'
               OR record_json LIKE '%ann@example.com%' OR record_json LIKE '%Ann Marsh%'"
        ),
        0
    );
    assert_eq!(moving.counts("SELECT count(*) AS n FROM import_rows"), 0);
}

/// Ann, whose row of an open import has only what `changes` gives her during the search.
fn erased_while(row: &'static str, changes: &'static str) -> i64 {
    let moving = Moving::begin();
    moving.office.studio.script(
        "INSERT INTO people
           (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000090000000000000000', 'Ann', 'Lee', 'active', 0, 0),
           ('per_00000000080000000000000000', 'Ben', 'Lee', 'active', 0, 0);
         INSERT INTO contact_points
           (contact_point_id, person_id, kind, value, sign_in, is_primary)
         VALUES ('cnt_00000000990000000000000000', 'per_00000000090000000000000000',
             'email', 'ann@example.com', 1, 1),
           ('cnt_00000000980000000000000000', 'per_00000000080000000000000000',
             'phone', '+12025550188', 0, 1);",
    );
    moving.brings(ImportPart::People, row);
    read_then_decide(&moving);
    let erase = ErasePerson {
        person_id: id::<Person>(9),
        typed_name: "Ann Lee".into(),
    };
    let rounds = std::cell::Cell::new(0);
    let done = moving.office.act_between(ANA, &erase, |round| {
        rounds.set(round);
        // The rows were looked at by then, which took all eight rounds.
        if round == 8 {
            moving.office.studio.script(changes);
        }
    });
    assert!(done.is_ok());
    assert!(rounds.get() >= 8, "{}", rounds.get());
    moving.counts("SELECT count(*) AS n FROM import_rows")
}

#[test]
fn a_phone_of_the_family_given_during_the_search_finds_the_staged_row() {
    let row = "Client ID,First Name,Last Name,Mobile Phone\n100,Ann,Marsh,+12025550188\n";
    let changes = "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
         is_primary) VALUES ('cnt_00000000970000000000000000', 'per_00000000090000000000000000',
         'phone', '+12025550188', 0, 0);";
    assert_eq!(erased_while(row, "SELECT 1;"), 1);
    assert_eq!(erased_while(row, changes), 0);
}

#[test]
fn an_import_that_went_on_during_the_search_is_looked_at_again() {
    let row = "Client ID,First Name,Last Name,Email\n100,Cleo,Marsh,cleo@example.com\n";
    let changes = "UPDATE import_rows SET who = 'ann@example.com';
       UPDATE imports SET round = round + 1;";
    assert_eq!(erased_while(row, "SELECT 1;"), 1);
    assert_eq!(erased_while(row, changes), 0);
}
