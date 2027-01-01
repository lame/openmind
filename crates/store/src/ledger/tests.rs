use jiff::Timestamp;
use openmind_ports::database::{SqlValue, Table};
use openmind_testkit::sqlite::Sqlite;

use super::*;
use crate::migrations::{ALL, Migration, migrate, migrate_from};

const NOW: Timestamp = Timestamp::UNIX_EPOCH;
const SHAPES: Migration = Migration {
    name: "shapes",
    sql: "CREATE TABLE numbered (id TEXT PRIMARY KEY, one TEXT, two TEXT, n INTEGER) STRICT;
          CREATE TABLE keyed (a TEXT, b INTEGER, said TEXT CHECK (json_valid(said)),
            PRIMARY KEY (b, a)) STRICT, WITHOUT ROWID;
          CREATE TABLE loose (word TEXT) STRICT;",
};
const LATER: Migration = Migration {
    name: "later",
    sql: "ALTER TABLE loose ADD COLUMN more INTEGER; UPDATE loose SET more = 1;",
};

fn database() -> Sqlite {
    let database = Sqlite::new().unwrap();
    migrate_from(&database, &[SHAPES], NOW, 1).unwrap();
    database
}

fn write(database: &Sqlite, sql: &'static str, values: &[SqlValue]) {
    let done: Result<_, DbFault> = change(database, |tx| tx.run(sql, values));
    done.unwrap();
}

fn read(database: &Sqlite, after: i64) -> Vec<(i64, Said)> {
    let mut all = Vec::new();
    loop {
        let from = all.last().map_or(after, |(number, _)| *number);
        let some = database.look(|tx| lines(tx, from, 1_000)).unwrap();
        if some.is_empty() {
            return all;
        }
        all.extend(some);
    }
}

fn all_rows(tx: &impl Sql, table: &Table) -> Vec<String> {
    let mut rows = Vec::new();
    let mut after = None;
    while let Some(page) = tx.page(table, after.as_deref(), 1).unwrap() {
        rows.push(page.rows);
        after = Some(page.last);
    }
    rows
}

fn fill(tx: &impl Sql, staged: &Table, name: &str, lines: &[(i64, Said)]) -> Result<(), DbFault> {
    let of_table = lines.iter().filter_map(|(_, line)| match line {
        Said::Row { table, change } if table == name => Some(change),
        Said::Row { .. } | Said::Step { .. } | Said::Begin | Said::End(_) => None,
    });
    of_table
        .into_iter()
        .try_for_each(|change| tx.replay(staged, change))
}

/// Every table filled from the ledger alone holds what the real one does.
fn is_rebuilt(database: &Sqlite, from: i64) {
    let lines = read(database, from);
    database
        .look(|tx| {
            for table in tables(tx)? {
                let real = table.numbered();
                let staged = real.staged();
                tx.stage(&real)?;
                fill(tx, &staged, table.name(), &lines)?;
                assert_eq!(
                    all_rows(tx, &staged),
                    all_rows(tx, &real),
                    "{}",
                    table.name()
                );
            }
            Ok::<_, DbFault>(())
        })
        .unwrap();
}

#[test]
fn without_a_reader_nothing_is_written() {
    let database = database();
    write(&database, "INSERT INTO loose VALUES ('a')", &[]);
    assert_eq!(database.look(newest), Ok(None));
    assert_eq!(read(&database, 0), []);
}

#[test]
fn each_change_can_be_done_again_from_its_lines() {
    let database = database();
    let begin = database.transact(|tx| sign_up(tx, "me")).unwrap();
    for sql in [
        "INSERT INTO numbered VALUES ('a', NULL, '', 9007199254740993), ('b', 'x', 'y', NULL), ('c', 'z', 'z', -1)",
        "UPDATE numbered SET one = json_object('a', 'quote \" here') WHERE id = 'a'",
        "UPDATE numbered SET id = 'd', rowid = 77 WHERE id = 'b'",
        "INSERT OR REPLACE INTO numbered VALUES ('a', 'new', 'row', 5)",
        "INSERT INTO keyed VALUES ('a', 1, '{\"b\":[1,2]}'), ('b', 1, '[]'), ('b', 2, NULL)",
        "UPDATE keyed SET b = 3 WHERE a = 'a'",
        "DELETE FROM keyed WHERE b = 2",
        "INSERT INTO keyed VALUES ('a', 3, '\"again\"') ON CONFLICT DO UPDATE SET said = excluded.said",
        "INSERT INTO loose VALUES ('same'), ('same'), (NULL)",
        "DELETE FROM loose WHERE rowid = 1",
    ] {
        write(&database, sql, &[]);
        is_rebuilt(&database, begin.number);
    }
}

#[test]
fn a_text_as_long_as_the_platform_takes_is_kept_whole() {
    let database = database();
    let begin = database.transact(|tx| sign_up(tx, "me")).unwrap();
    for filler in ["\u{1}", "\"", "é", "🧘", "\n"] {
        let long = filler.repeat(1_900_000 / filler.len());
        write(
            &database,
            "INSERT OR REPLACE INTO numbered VALUES ('a', ?, 'short', 1)",
            &[long.as_str().into()],
        );
        let json = serde_json::to_string(&"\"".repeat(900_000)).unwrap();
        write(
            &database,
            "INSERT OR REPLACE INTO keyed VALUES ('a', 1, ?)",
            &[json.as_str().into()],
        );
        let lines = read(&database, begin.number);
        database
            .look(|tx| {
                for name in ["numbered", "keyed"] {
                    let all = tables(tx)?;
                    let table = all.iter().find(|table| table.name() == name).unwrap();
                    let staged = table.numbered().staged();
                    tx.stage(&table.numbered())?;
                    fill(tx, &staged, name, &lines)?;
                }
                let same = tx.rows(
                    "SELECT (SELECT one FROM _staged_numbered) = (SELECT one FROM numbered)
                       AND (SELECT said FROM _staged_keyed) = (SELECT said FROM keyed) AS n",
                    &[],
                    |row| row.int("n"),
                )?;
                assert_eq!(same, [1], "{filler:?}");
                Ok::<_, DbFault>(())
            })
            .unwrap();
        let newest = database.look(newest).unwrap().unwrap();
        database
            .transact(|tx| read_until(tx, "me", newest.number))
            .unwrap();
    }
}

#[test]
fn what_someone_changes_by_hand_gets_an_end_of_its_own() {
    let database = database();
    let begin = database.transact(|tx| sign_up(tx, "me")).unwrap();
    let hand: Result<_, DbFault> =
        database.transact(|tx| tx.script("INSERT INTO loose VALUES ('by hand')"));
    hand.unwrap();
    assert_eq!(read(&database, begin.number), []);
    write(&database, "INSERT INTO loose VALUES ('ours')", &[]);
    let lines = read(&database, begin.number);
    let ends: Vec<_> = lines
        .iter()
        .filter_map(|(_, line)| match line {
            Said::End(mark) => Some(mark),
            Said::Row { .. } | Said::Step { .. } | Said::Begin => None,
        })
        .collect();
    assert_eq!(lines.len(), 4);
    assert!(ends[0].is_by_hand && !ends[1].is_by_hand);
    assert!(ends[1].at_ms > 1_700_000_000_000 && ends[0].mark != ends[1].mark);
}

#[test]
fn a_change_that_is_undone_leaves_no_line() {
    let database = database();
    let begin = database.transact(|tx| sign_up(tx, "me")).unwrap();
    let undone: Result<(), DbFault> = change(&database, |tx| {
        tx.script("INSERT INTO loose VALUES ('a')")?;
        Err(DbFault::Unavailable)
    });
    assert!(undone.is_err());
    assert_eq!(database.look(newest), Ok(Some(begin.clone())));
    write(&database, "DELETE FROM loose", &[]);
    assert_eq!(database.look(newest), Ok(Some(begin)));
}

#[test]
fn many_lines_go_in_steps_whoever_lets_them_go() {
    let database = database();
    let count = || read(&database, 0).len();
    for reader in ["slow", "quick"] {
        database.transact(|tx| sign_up(tx, reader)).unwrap();
    }
    write(
        &database,
        "WITH RECURSIVE many (n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM many WHERE n < 12000)
         INSERT INTO loose SELECT n FROM many",
        &[],
    );
    let end = database.look(newest).unwrap().unwrap();
    database.transact(|tx| leave(tx, "slow")).unwrap();
    let all = count();
    database
        .transact(|tx| read_until(tx, "quick", end.number))
        .unwrap();
    assert!(count() > 5_000 && count() < all);
    let before = count();
    database.transact(|tx| sign_off(tx, "quick")).unwrap();
    assert!(count() > 1 && count() < before);
    while database.transact(clear_some).unwrap() {}
    assert_eq!(count(), 1);
}

#[test]
fn a_line_goes_when_everyone_has_read_it_and_its_number_never_comes_again() {
    let database = database();
    let count = || read(&database, 0).len();
    for reader in ["one", "two"] {
        database.transact(|tx| sign_up(tx, reader)).unwrap();
    }
    write(&database, "INSERT INTO loose VALUES ('a')", &[]);
    let end = database.look(newest).unwrap().unwrap();
    database
        .transact(|tx| read_until(tx, "one", end.number))
        .unwrap();
    assert!(count() > 1);
    database.transact(|tx| sign_off(tx, "two")).unwrap();
    assert_eq!(count(), 1);
    database.transact(|tx| sign_off(tx, "one")).unwrap();
    assert_eq!(database.look(newest), Ok(Some(end.clone())));
    let again = database.transact(|tx| sign_up(tx, "one")).unwrap();
    assert!(
        again.number > end.number && again.mark != end.mark,
        "nobody wrote down what changed in between"
    );
    write(&database, "INSERT INTO loose VALUES ('b')", &[]);
    assert!(database.look(newest).unwrap().unwrap().number > again.number);
}

#[test]
fn a_step_is_told_by_its_name_and_not_by_its_rows() {
    let database = database();
    write(&database, "INSERT INTO loose VALUES ('a')", &[]);
    let begin = database.transact(|tx| sign_up(tx, "me")).unwrap();
    migrate_from(&database, &[SHAPES, LATER], NOW, 1).unwrap();
    let lines = read(&database, begin.number);
    assert!(
        matches!(&lines[0].1, Said::Step { name, sha256 } if name == "later" && sha256.len() == 64)
    );
    assert!(matches!(lines[1].1, Said::End(_)));
    assert_eq!(lines.len(), 2);
    write(&database, "INSERT INTO loose VALUES ('b', 2)", &[]);
    let (_, line) = &read(&database, lines[1].0)[0];
    let Said::Row {
        change: Change::Put { row, .. },
        ..
    } = line
    else {
        panic!("{line:?}");
    };
    assert_eq!(row, "[[2,\"b\",2]]");
}

#[test]
fn starting_again_changes_nothing() {
    let database = database();
    let version = || {
        database.look(|tx| {
            tx.rows(
                "SELECT schema_version AS n FROM pragma_schema_version",
                &[],
                |row| row.int("n"),
            )
        })
    };
    let before = version();
    migrate_from(&database, &[SHAPES], NOW, 1).unwrap();
    assert_eq!(version(), before);
}

#[test]
fn every_table_of_this_release_is_recorded() {
    let database = Sqlite::new().unwrap();
    migrate(&database, ALL, NOW).unwrap();
    let (tables, recorders) = database
        .look(|tx| Ok::<_, DbFault>((tables(tx)?.len(), tx.recorders()?.len())))
        .unwrap();
    assert!(tables > 200);
    assert_eq!(recorders, 3 * tables);
}

/// Another text of the triggers needs another [`FORM`], or databases that have them keep the old.
#[test]
fn the_triggers_are_those_of_this_form() {
    let database = database();
    let texts = database.look(|tx| {
        let all = tables(tx)?;
        Ok::<_, DbFault>(all.iter().flat_map(Table::recorders).collect::<String>())
    });
    let texts = texts.unwrap();
    let sum = texts.bytes().fold(0_u32, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(u32::from(byte))
    });
    assert_eq!((FORM, sum), (1, 3_782_517_924));
}

#[test]
fn a_step_does_not_hide_that_a_trigger_was_missing() {
    for (hand, is_on) in [
        ("DROP TRIGGER _ledger_INSERT_loose", false),
        ("DROP TRIGGER IF EXISTS no_such_one", true),
    ] {
        let database = database();
        database
            .transact(|tx| sign_up(tx, "one").map(drop))
            .unwrap();
        database.transact(|tx| tx.run(hand, &[])).unwrap();
        migrate_from(&database, &[SHAPES, LATER], NOW, 1).unwrap();
        let readers = database.look(|tx| {
            tx.rows("SELECT reader FROM _ledger_readers", &[], |row| {
                row.text("reader")
            })
        });
        assert_eq!(readers.unwrap().len(), usize::from(is_on), "{hand}");
    }
}
