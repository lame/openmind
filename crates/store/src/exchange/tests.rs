//! Large tables that change hands by name, in every case that a restore can meet.

use openmind_core::backup::Line;
use openmind_ports::backups::Copier;
use openmind_testkit::sqlite::Sqlite;

use super::*;
use crate::backup::begin_staging;
use crate::migrations::{ALL, migrate};
use crate::repos::SqlStore;

const NOW: Timestamp = Timestamp::UNIX_EPOCH;

fn empty(steps: usize) -> SqlStore<Sqlite> {
    let database = Sqlite::new().unwrap();
    migrate(&database, &ALL[..steps], NOW).unwrap();
    SqlStore(database)
}

/// Many people, some of whom were joined into one who comes later, with an address each.
fn studio(steps: usize, people: i64, name: &str) -> SqlStore<Sqlite> {
    let store = empty(steps);
    let filled = store.0.transact(|tx| {
        check_later(tx)?;
        tx.run(
            "WITH RECURSIVE c(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM c WHERE n < ?1)
             INSERT INTO people (person_id, given_name, family_name, state, merged_into, created_at,
               updated_at)
             SELECT printf('per_%06d', n), ?2, 'Diaz',
               iif(n % 1000 = 1 AND n < ?1, 'merged', 'active'),
               iif(n % 1000 = 1 AND n < ?1, printf('per_%06d', ?1), NULL), 0, 0 FROM c",
            &[people.into(), name.into()],
        )?;
        tx.script(
            "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary)
             SELECT 'con' || person_id, person_id, 'email', person_id || '@example.com', 1, 1
             FROM people;
             INSERT INTO passwords (person_id, hash, changed_at) SELECT min(person_id), 'h', 0
             FROM people;",
        )
    });
    filled.unwrap();
    store
}

fn lines(store: &SqlStore<Sqlite>) -> Vec<String> {
    let mut lines = Vec::new();
    let done = store.copy_out(&mut |line| {
        lines.push(line.text().unwrap().into_owned());
        Ok(())
    });
    done.unwrap();
    lines
}

fn gather(store: &SqlStore<Sqlite>, lines: &[String]) {
    let mut staging = begin_staging(&store.0).unwrap();
    for some in lines.chunks(500) {
        let taken = staging.take(&mut |each| {
            some.iter()
                .try_for_each(|line| Line::read(line, &mut *each).unwrap())
        });
        taken.unwrap();
    }
}

fn shape_of(steps: usize) -> Shape {
    empty(steps).0.look(shape).unwrap()
}

/// Gathers, builds and exchanges. Answers in how many steps it was built.
fn restore(live: &SqlStore<Sqlite>, lines: &[String], steps: usize) -> usize {
    gather(live, lines);
    let shape = shape_of(steps);
    let mut building = begin(&live.0, &shape).unwrap();
    let count = std::iter::from_fn(|| building.go_on().unwrap().then_some(())).count();
    swap(live, &shape, steps).unwrap();
    count
}

fn swap(live: &SqlStore<Sqlite>, shape: &Shape, steps: usize) -> Result<(), MigrateFault> {
    live.0.transact(|tx| {
        ledger::begin_anew(tx)?;
        check_later(tx)?;
        let version = u32::try_from(steps).unwrap();
        exchange(&live.0, tx, (version, shape), (ALL, NOW))
    })
}

fn clear(store: &SqlStore<Sqlite>) {
    while clear_one(&store.0).unwrap() {}
    assert_eq!(is_cleared(&store.0), Ok(true));
}

/// Everything in the list of the database, without the quotes that another name brings.
fn all_made(store: &SqlStore<Sqlite>) -> Vec<(String, String)> {
    let made = store.0.look(|tx| {
        tx.rows(
            "SELECT name, replace(coalesce(sql, ''), '\"', '') AS sql FROM sqlite_master
             ORDER BY name",
            &[],
            |row| Ok((row.text("name")?, row.text("sql")?)),
        )
    });
    made.unwrap()
}

fn is_whole(store: &SqlStore<Sqlite>) {
    let broken = store.0.look(|tx| {
        tx.rows(
            "SELECT \"table\" AS t FROM pragma_foreign_key_check",
            &[],
            |row| row.text("t"),
        )
    });
    assert_eq!(broken, Ok(vec![]));
    clear(store);
    let fresh = empty(ALL.len());
    assert_eq!(all_made(store), all_made(&fresh));
}

#[test]
fn large_tables_change_hands_by_name() {
    let steps = ALL.len();
    let then = lines(&studio(steps, 6_000, "Ana"));
    for today in [0, 3, 2_500, 7_000] {
        let live = match today {
            0 => empty(steps),
            people => studio(steps, people, "Bo"),
        };
        let taken = restore(&live, &then, steps);
        assert!(taken > 5, "{today}: built in {taken} steps");
        assert_eq!(lines(&live), then, "{today} today, before it was cleared");
        is_whole(&live);
        assert_eq!(lines(&live), then, "{today} today");
    }
}

#[test]
fn a_small_backup_takes_the_place_of_a_large_studio() {
    let steps = ALL.len();
    let then = lines(&studio(steps, 5, "Ana"));
    let live = studio(steps, 4_000, "Bo");
    restore(&live, &then, steps);
    assert_eq!(lines(&live), then);
    is_whole(&live);
}

/// A step may make an index, take one away, or give a table another name.
#[test]
fn a_large_backup_of_an_older_release_gets_all_steps_since() {
    let place = |name: &str| ALL.iter().position(|step| step.name == name).unwrap();
    for steps in [
        3,
        place("import_speed"),
        place("referrals"),
        place("accounts"),
        ALL.len() - 1,
    ] {
        let old = studio(steps, 3_000, "Ana");
        let then = lines(&old);
        let live = studio(ALL.len(), 2_500, "Bo");
        restore(&live, &then, steps);
        is_whole(&live);
        let count = |store: &SqlStore<Sqlite>| {
            store
                .0
                .look(|tx| {
                    tx.rows(
                        "SELECT count(*) AS n FROM people WHERE given_name = 'Ana'",
                        &[],
                        |row| row.int("n"),
                    )
                })
                .unwrap()
        };
        assert_eq!(count(&live), [3_000], "{steps}");
    }
}

/// The loss that a restore is for.
#[test]
fn it_takes_the_place_of_a_database_that_lost_tables() {
    let steps = ALL.len();
    let then = lines(&studio(steps, 3_000, "Ana"));
    let live = studio(steps, 3_000, "Bo");
    let lost: Result<(), DbFault> = live.0.transact(|tx| {
        // Rows go before what they point to. A view that speaks of them stays.
        let tables = tables(tx)?;
        let lost = tables.iter().rev().filter(|one| one.name() != "company");
        lost.into_iter()
            .try_for_each(|table| tx.drop_one(Dropped::Table(table)))
    });
    lost.unwrap();
    restore(&live, &then, steps);
    assert_eq!(lines(&live), then);
    is_whole(&live);
}

#[test]
fn a_restore_that_stops_anywhere_leaves_the_live_data() {
    let steps = ALL.len();
    let then = lines(&studio(steps, 6_000, "Ana"));
    let live = studio(steps, 2_500, "Bo");
    let before = (lines(&live), all_made(&live));
    let shape = shape_of(steps);
    for stop in [0, 1, 2, 3, 4, 7, 9, 12] {
        gather(&live, &then);
        let mut building = begin(&live.0, &shape).unwrap();
        for _ in 0..stop {
            building.go_on().unwrap();
        }
        drop(building);
        clear(&live);
        assert_eq!((lines(&live), all_made(&live)), before, "after {stop}");
    }
    // Something is missing.
    gather(&live, &then);
    live.0
        .transact(|tx| tx.drop_one(Dropped::Staged("_staged_passwords")))
        .unwrap();
    assert!(begin(&live.0, &shape).is_err());
    assert!(swap(&live, &shape, steps).is_err());
    clear(&live);
    assert_eq!((lines(&live), all_made(&live)), before);
}

/// An A/B test and its versions point to each other: to what it compares, and to which one won.
fn decide(store: &SqlStore<Sqlite>) {
    let decided = store.0.transact(|tx| {
        check_later(tx)?;
        tx.script(
            "INSERT INTO experiments (experiment_id, name, place, place_ref, goal, goal_days, state,
               winner_id, version)
             VALUES ('exp_1', 'Door', 'page', 'home', 'clicked', 7, 'decided', 'ver_1', 1);
             INSERT INTO experiment_versions (experiment_version_id, experiment_id, name, is_present,
               content_json, share_bps) VALUES ('ver_1', 'exp_1', 'Blue', 1, '{}', 10000);
             INSERT INTO experiment_units (experiment_id, unit_hash, experiment_version_id, seen_at)
             SELECT 'exp_1', person_id, 'ver_1', 0 FROM people;",
        )
    });
    decided.unwrap();
}

#[test]
fn tables_that_point_to_each_other_are_cleared_together() {
    let steps = ALL.len();
    let (then, live) = (studio(steps, 2_500, "Ana"), studio(steps, 2_600, "Bo"));
    decide(&then);
    decide(&live);
    let (then, today) = (lines(&then), lines(&live));
    // It stops when all is built.
    gather(&live, &then);
    let mut building = begin(&live.0, &shape_of(steps)).unwrap();
    while building.go_on().unwrap() {}
    drop(building);
    clear(&live);
    assert_eq!(lines(&live), today);
    restore(&live, &then, steps);
    is_whole(&live);
    assert_eq!(lines(&live), then);
}

/// Statements that ask for an index by its name fail until it has it again.
#[test]
fn what_is_asked_for_by_name_gets_it_first() {
    let steps = ALL.len();
    let live = studio(steps, 2_500, "Bo");
    restore(&live, &lines(&studio(steps, 2_500, "Ana")), steps);
    let ask = || {
        live.0.look(|tx| {
            tx.rows(
                "SELECT count(*) AS n FROM contact_points INDEXED BY contact_value
                 WHERE kind = 'email' AND value = 'per_000007@example.com'",
                &[],
                |row| row.int("n"),
            )
        })
    };
    assert!(ask().is_err());
    assert_eq!(clear_one(&live.0), Ok(true));
    assert_eq!(ask(), Ok(vec![1]));
}

fn asked_for_in(folder: &std::path::Path, names: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            asked_for_in(&path, names);
        } else if !path.ends_with("exchange/tests.rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            let is_part = |letter: char| letter.is_alphanumeric() || letter == '_';
            let after = text.split("INDEXED BY ").skip(1);
            names.extend(after.filter_map(|rest| {
                rest.split(|letter| !is_part(letter))
                    .next()
                    .map(str::to_owned)
            }));
        }
    }
}

#[test]
fn the_list_of_what_is_asked_for_by_name_is_whole() {
    let mut names = BTreeSet::new();
    let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    asked_for_in(&sources, &mut names);
    assert_eq!(names, ASKED_FOR.into_iter().map(str::to_owned).collect());
}

/// Put away, it would point to the people who came back.
#[test]
fn a_table_that_lost_what_it_points_to_does_not_hold_what_comes_back() {
    let steps = ALL.len();
    let live = studio(steps, 3_000, "Bo");
    live.0.damage("DROP TABLE people").unwrap();
    restore(&live, &lines(&studio(steps, 3_000, "Ana")), steps);
    let gone = live.0.transact(|tx| {
        tx.script(
            "DELETE FROM contact_points WHERE person_id = 'per_000007';
             DELETE FROM people WHERE person_id = 'per_000007';",
        )
    });
    assert_eq!(gone, Ok(()));
    is_whole(&live);
}

#[test]
fn what_is_left_is_cleared_in_one_go_too() {
    let steps = ALL.len();
    let live = studio(steps, 2_500, "Bo");
    restore(&live, &lines(&studio(steps, 2_500, "Ana")), steps);
    live.0
        .transact(|tx| {
            while clear_next(tx)? {}
            Ok::<_, DbFault>(())
        })
        .unwrap();
    is_whole(&live);
}

/// Rows that point to others of their own table are looked for at each one that goes.
#[test]
fn clearing_takes_no_longer_for_each_row_when_there_are_more() {
    let steps = ALL.len();
    let took = |people| {
        let live = studio(steps, people, "Bo");
        restore(&live, &lines(&studio(steps, people, "Ana")), steps);
        let before = live.0.steps();
        clear(&live);
        live.0.steps() - before
    };
    let (few, many) = (took(2_500), took(10_000));
    assert!(many < few * 5, "{few} steps, and then {many}");
}
