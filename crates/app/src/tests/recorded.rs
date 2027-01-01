//! At the end of every test the ledger alone brings its database back, row by row.

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};

use jiff::Timestamp;
use openmind_core::ledger::Said;
use openmind_ports::database::{Change, Database, DbFault, Sql, Table};
use openmind_store::ledger;
use openmind_store::migrations;
use openmind_testkit::sqlite::Sqlite;

const READER: &str = "test";

type Rows = Vec<String>;

/// What a new database holds before anything happens, which the ledger does not tell.
static NEW: LazyLock<BTreeMap<String, Rows>> = LazyLock::new(|| {
    let rows = new_database().look(|tx| {
        let tables = tx.tables()?.into_iter();
        let rows = tables.map(|table| Ok((table.name().to_owned(), rows(tx, &table.numbered())?)));
        rows.collect::<Result<_, DbFault>>()
    });
    rows.unwrap()
});

fn rows(tx: &impl Sql, table: &Table) -> Result<Rows, DbFault> {
    let mut all = Vec::new();
    let mut after = None;
    while let Some(page) = tx.page(table, after.as_deref(), 200)? {
        all.extend(page.rows.lines().map(str::to_owned));
        after = Some(page.last);
    }
    Ok(all)
}

/// All steps take longer than most tests, so they run once and each test gets a copy.
pub fn new_database() -> Sqlite {
    static FIRST: LazyLock<Mutex<Sqlite>> = LazyLock::new(|| {
        let database = Sqlite::new().unwrap();
        migrations::migrate(&database, migrations::ALL, Timestamp::UNIX_EPOCH).unwrap();
        database.transact(|tx| ledger::sign_up(tx, READER)).unwrap();
        Mutex::new(database)
    });
    FIRST.lock().unwrap().copy().unwrap()
}

fn changes(tx: &impl Sql) -> Result<BTreeMap<String, Vec<Change>>, DbFault> {
    let mut changes: BTreeMap<_, Vec<_>> = BTreeMap::new();
    let mut number = 0;
    loop {
        let lines = ledger::lines(tx, number, 1_000)?;
        let Some((last, _)) = lines.last() else {
            return Ok(changes);
        };
        number = *last;
        for (_, said) in lines {
            if let Said::Row { table, change } = said {
                changes.entry(table).or_default().push(change);
            }
        }
    }
}

pub fn check(database: &Sqlite) {
    // What a test wrote past our code has no end yet.
    let closed: Result<(), DbFault> = ledger::change(database, |_| Ok(()));
    closed.unwrap();
    let checked: Result<(), DbFault> = database.look(|tx| {
        let signed_up = "SELECT 1 AS n FROM _ledger_readers WHERE reader = 'test'";
        if tx.rows(signed_up, &[], |row| row.int("n"))?.is_empty() {
            // Everything was exchanged, so this ledger began anew.
            return Ok(());
        }
        let changes = changes(tx)?;
        for table in tx.tables()? {
            // The steps write their own list, and a test may make a table that no step knows.
            let before = NEW.get(table.name());
            let Some(before) = before.filter(|_| !table.name().starts_with("schema_")) else {
                continue;
            };
            let real = table.numbered();
            let now = rows(tx, &real)?;
            let rebuilt = match changes.get(table.name()) {
                None => before.clone(),
                Some(changes) => rebuilt(tx, &real, before, changes)?,
            };
            assert_eq!(rebuilt, now, "{}", table.name());
        }
        Ok(())
    });
    checked.unwrap();
}

fn rebuilt(
    tx: &impl Sql,
    table: &Table,
    before: &Rows,
    changes: &[Change],
) -> Result<Rows, DbFault> {
    tx.stage(table)?;
    let staged = &table.staged();
    tx.fill(staged, &format!("[{}]", before.join(",")))?;
    for change in changes {
        tx.replay(staged, change)?;
    }
    rows(tx, staged)
}
