use openmind_core::ledger::Place;
use openmind_ports::apart::{Batch, Next, Original, Range, Stands};
use openmind_ports::database::{Database, DbFault, Sql, SqlValue, Table};
use openmind_testkit::sqlite::Sqlite;

use super::source::{Source, Wanted};
use super::*;
use crate::ledger;
use crate::migrations::{ALL, migrate};

const NOW: jiff::Timestamp = jiff::Timestamp::UNIX_EPOCH;

struct Two {
    live: Sqlite,
    wanted: Wanted,
    copy: CopyStore<Sqlite>,
}

impl Two {
    fn new() -> Self {
        let live = Sqlite::new().unwrap();
        migrate(&live, ALL, NOW).unwrap();
        // One table at a time is enough here.
        live.damage(
            "INSERT INTO people (person_id, given_name, family_name, born_on, state, created_at, updated_at)
             VALUES ('per_1', 'Eve', 'Fox', '1990-02-03', 'active', 0, 0),
               ('per_2', 'Flo', 'Gil', NULL, 'active', 0, 0);",
        )
        .unwrap();
        Self {
            live,
            wanted: Wanted::default(),
            copy: CopyStore(Sqlite::new().unwrap()),
        }
    }

    fn source(&self) -> Source<'_, Sqlite> {
        Source {
            database: &self.live,
            wanted: &self.wanted,
        }
    }

    fn write(&self, sql: &'static str) {
        let write = |tx: &_| Sql::run(tx, sql, &[]);
        let done: Result<_, DbFault> = ledger::change(&self.live, write);
        done.unwrap();
    }

    fn begin(&self) -> Stands {
        let place = self.source().begin().unwrap();
        self.copy.begin(&place, NOW).unwrap()
    }

    fn step(&self, stands: &Stands) -> Option<(Batch, Stands)> {
        match self.source().next(stands).unwrap() {
            Next::Nothing => None,
            Next::Batch(batch) => {
                let now = self.copy.take(&batch).unwrap().unwrap();
                assert_eq!(now.place, batch.until);
                self.source().has_read(&now.place).unwrap();
                Some((*batch, now))
            }
            Next::BeginAnew => panic!("it can be told"),
        }
    }

    fn catch_up(&self) -> Stands {
        let mut stands = self.copy.stands().unwrap().unwrap();
        while let Some((_, next)) = self.step(&stands) {
            stands = next;
        }
        assert_eq!(stands.filling, None);
        stands
    }

    /// Every column of the copy holds what the live one does.
    fn is_same(&self) {
        for (name, columns) in TABLES {
            let live = self
                .live
                .look(|tx| Ok::<_, DbFault>(all(tx, &named(tx, name).only(columns).unwrap())));
            let copy = self
                .copy
                .0
                .look(|tx| Ok::<_, DbFault>(all(tx, &named(tx, name).numbered())));
            assert_eq!(copy, live, "{name}");
        }
    }
}

fn named(tx: &impl Sql, name: &str) -> Table {
    let mut tables = tx.tables().unwrap();
    let at = tables.iter().position(|table| table.name() == name);
    tables.swap_remove(at.unwrap())
}

fn all(tx: &impl Sql, table: &Table) -> Vec<String> {
    let mut rows = Vec::new();
    let mut after = None;
    while let Some(page) = tx.page(table, after.as_deref(), 1).unwrap() {
        rows.push(page.rows);
        after = Some(page.last);
    }
    rows
}

/// The name of each column, its kind, and its place in the key.
fn columns(tx: &impl Sql, table: &str) -> Vec<(String, String, i64)> {
    let sql = "SELECT name, type, pk FROM pragma_table_info(?)";
    tx.rows(sql, &[table.into()], |row| {
        Ok((row.text("name")?, row.text("type")?, row.int("pk")?))
    })
    .unwrap()
}

#[test]
fn the_copy_has_what_the_list_says_and_as_the_live_one_has_it() {
    let two = Two::new();
    two.begin();
    let (live, copy) = (&two.live, &two.copy.0);
    let there = copy.look(openmind_ports::database::Sql::tables).unwrap();
    assert_eq!(there.len(), TABLES.len());
    for (name, wanted) in TABLES {
        let here = live.look(|tx| Ok::<_, DbFault>(named(tx, name))).unwrap();
        let there = copy.look(|tx| Ok::<_, DbFault>(named(tx, name))).unwrap();
        assert_eq!(there.numbered().columns(), *wanted, "{name}");
        let only = here.only(wanted).unwrap();
        assert_eq!(only, there.numbered().only(wanted).unwrap(), "{name}");
        let here = live.look(|tx| Ok::<_, DbFault>(columns(tx, name))).unwrap();
        let there = copy.look(|tx| Ok::<_, DbFault>(columns(tx, name)));
        for column in there.unwrap() {
            assert!(here.contains(&column), "{name}: {column:?}");
        }
    }
    let view = |tx: &_| {
        let sql = "SELECT sql FROM sqlite_master WHERE name = 'followed'";
        Sql::rows(tx, sql, &[], |row| row.text("sql"))
    };
    let plain = |found: Result<Vec<String>, DbFault>| {
        let text = found.unwrap().remove(0);
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    assert_eq!(plain(copy.look(view)), plain(live.look(view)));
}

#[test]
fn what_is_private_is_not_even_sent() {
    let two = Two::new();
    let begun = two.begin();
    two.write(
        "UPDATE people SET born_on = '1980-01-01', given_name = 'Eva' WHERE person_id = 'per_1'",
    );
    two.write(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary)
         VALUES ('cnt_1', 'per_1', 'email', 'eve@example.com', 1, 1)",
    );
    let mut sent = String::new();
    let mut stands = begun;
    while let Some((batch, next)) = two.step(&stands) {
        sent += &serde_json::to_string(&batch).unwrap();
        stands = next;
    }
    assert!(sent.contains("Eva") && sent.contains("Flo"));
    for private in ["1990-02-03", "1980-01-01", "eve@example.com"] {
        assert!(!sent.contains(private), "{private}");
    }
    two.is_same();
}

#[test]
fn it_follows_every_change_also_while_it_is_filled() {
    let two = Two::new();
    let mut stands = two.begin();
    for sql in [
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_3', 'Gus', 'Hay', 'active', 0, 0)",
        "UPDATE people SET family_name = 'Ray', rowid = 77 WHERE person_id = 'per_2'",
        "DELETE FROM people WHERE person_id = 'per_1'",
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_1', 'New', 'One', 'active', 0, 0)",
        "INSERT INTO session_staff SELECT 'ses_1', person_id, 'assistant', NULL FROM people",
        "UPDATE session_staff SET duty = 'lead' WHERE person_id = 'per_3'",
        "DELETE FROM session_staff WHERE person_id = 'per_2'",
        "UPDATE session_staff SET session_id = 'ses_2' WHERE person_id = 'per_1'",
    ] {
        two.live.damage(sql).unwrap();
        for _ in 0..3 {
            if let Some((_, next)) = two.step(&stands) {
                stands = next;
            }
        }
    }
    two.catch_up();
    two.is_same();
    assert!(two.step(&two.copy.stands().unwrap().unwrap()).is_none());
}

#[test]
fn a_long_text_is_whole_in_the_copy() {
    let two = Two::new();
    let long = |letter: &str| letter.repeat(300_000);
    let product = |id: &str, letter: &str| {
        let sql =
            "INSERT INTO products (product_id, merchant_id, kind, copy_json, terms_json, digital,
                     on_sale, version) VALUES (?1, 'mer_1', 'pack', ?2, ?3, 'none', 0, 1)";
        let given: [SqlValue; 3] = [id.into(), long(letter).as_str().into(), "{}".into()];
        let done: Result<_, DbFault> = ledger::change(&two.live, |tx| {
            tx.script("PRAGMA defer_foreign_keys = ON")?;
            tx.script("INSERT OR IGNORE INTO merchants VALUES ('mer_1', 'X', 'USD', 'UTC', 'none', 'setup', NULL, 0)")?;
            tx.run(sql, &given)
        });
        done.unwrap();
    };
    product("prd_1", "\u{1}");
    two.begin();
    two.catch_up();
    product("prd_2", "é");
    two.catch_up();
    two.is_same();
}

#[test]
fn one_change_of_many_lines_is_taken_whole_and_a_very_long_one_is_rather_filled_anew() {
    let two = Two::new();
    two.begin();
    let full = two.catch_up();
    let many =
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         WITH RECURSIVE n(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM n WHERE n < ?1)
         SELECT 'per_many_' || n || '_' || ?1, 'Flo', 'Gil', 'active', 0, 0 FROM n";
    let write = |count: i64| {
        let done: Result<_, DbFault> =
            ledger::change(&two.live, |tx| Sql::run(tx, many, &[count.into()]));
        done.unwrap();
    };
    write(1_200);
    let (batch, _) = two.step(&full).unwrap();
    assert_eq!(batch.changes.len(), 1_200);
    two.is_same();
    let stands = two.catch_up();
    write(25_000);
    assert_eq!(two.source().next(&stands).unwrap(), Next::BeginAnew);
}

#[test]
fn it_takes_nothing_twice_and_nothing_out_of_turn() {
    let two = Two::new();
    two.begin();
    let full = two.catch_up();
    two.write("UPDATE people SET given_name = 'A' WHERE person_id = 'per_1'");
    let Next::Batch(first) = two.source().next(&full).unwrap() else {
        panic!("there is a change");
    };
    let once = two.copy.take(&first).unwrap();
    assert_eq!(two.copy.take(&first).unwrap(), once, "nothing happens");
    // The answer was lost, so the live one believes that the copy is where it was.
    let now = once.unwrap();
    assert!(two.source().goes_on_from(&now.place).unwrap());
    assert_eq!(two.source().next(&now).unwrap(), Next::Nothing);
    two.source().has_read(&now.place).unwrap();
    assert!(
        !two.source().goes_on_from(&full.place).unwrap(),
        "gone by now"
    );
    two.is_same();
}

#[test]
fn a_database_that_went_back_in_time_is_noticed() {
    let two = Two::new();
    two.begin();
    two.catch_up();
    let before = two.live.copy().unwrap();
    two.write("UPDATE people SET given_name = 'A' WHERE person_id = 'per_1'");
    let ahead = two.catch_up();
    let back = Two {
        live: before,
        wanted: Wanted::default(),
        ..two
    };
    assert!(
        !back.source().goes_on_from(&ahead.place).unwrap(),
        "no such line"
    );
    back.write("UPDATE people SET given_name = 'B' WHERE person_id = 'per_1'");
    let same_number: Result<Option<Place>, DbFault> = back.live.look(ledger::newest);
    assert_eq!(same_number.unwrap().unwrap().number, ahead.place.number);
    assert!(
        !back.source().goes_on_from(&ahead.place).unwrap(),
        "another mark"
    );
}

#[test]
fn a_restore_or_a_new_shape_begins_anew() {
    let two = Two::new();
    two.begin();
    let full = two.catch_up();
    two.live
        .transact(|tx| ledger::note_step(tx, "a_step", "hash"))
        .unwrap();
    two.write("UPDATE people SET given_name = 'A' WHERE person_id = 'per_1'");
    assert_eq!(two.source().next(&full).unwrap(), Next::BeginAnew);
    two.live.transact(ledger::begin_anew).unwrap();
    assert!(!two.source().goes_on_from(&full.place).unwrap());
    assert_eq!(two.source().waiting().unwrap(), None);
}

#[test]
fn what_it_leaves_behind_is_not_kept() {
    let two = Two::new();
    two.begin();
    two.catch_up();
    two.write("UPDATE people SET given_name = 'A'");
    assert!(two.source().waiting().unwrap() > Some(0));
    two.catch_up();
    assert_eq!(two.source().waiting().unwrap(), Some(0));
    two.source().leave().unwrap();
    two.write("UPDATE people SET given_name = 'B'");
    assert_eq!(two.source().waiting().unwrap(), None);
}

#[test]
fn ranges_say_whether_both_hold_the_same() {
    let two = Two::new();
    two.begin();
    two.catch_up();
    let range = Range {
        table: "people".into(),
        after: None,
        at_most: 10,
    };
    let (here, there) = (two.source().count(&range).unwrap(), two.copy.count(&range));
    assert_eq!(Ok(&here), there.as_ref());
    assert_eq!((here.rows, here.until.clone()), (2, None));
    two.copy
        .0
        .damage("UPDATE people SET family_name = 'Pox' WHERE person_id = 'per_1'")
        .unwrap();
    assert_ne!(Ok(here), two.copy.count(&range));
}
