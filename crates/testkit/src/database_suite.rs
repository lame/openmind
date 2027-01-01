//! What every [`Database`] must do. The same tests run on rusqlite and in the Durable Object, so
//! a test on rusqlite says something about the real one.

use std::fmt::Debug;

use openmind_ports::database::{
    Database, DbFault, Dropped, MAX_INT, MAX_VALUES, Row, Sql, SqlValue, Stock, Table,
};

mod recorded;

/// Why a case failed, in words.
pub type Outcome = Result<(), String>;
pub type Case<D> = fn(&D) -> Outcome;

/// Each case, with its name. A case needs an empty database.
pub fn cases<D: Database>() -> Vec<(&'static str, Case<D>)> {
    vec![
        ("keeps what a transaction wrote", keeps),
        (
            "undoes everything after our own error",
            undoes_after_our_error,
        ),
        (
            "undoes everything after a refused write",
            undoes_after_a_refusal,
        ),
        ("a look leaves nothing behind", look_leaves_nothing),
        ("what is written aside goes, and the rest stays", aside),
        ("one inside another undoes only its own part", nested),
        ("everything can be taken away and made again", made_anew),
        ("names the rule that refused", names_the_rule),
        ("counts changed rows, not index entries", counts_rows),
        (
            "keeps whole numbers exactly, up to the limit",
            keeps_whole_numbers,
        ),
        ("refuses more than the platform takes", refuses_too_much),
        ("text stays text, and nothing stays nothing", keeps_text),
        ("a wrong column or type is named", names_a_wrong_column),
        ("a list goes in as one JSON array", takes_a_list),
        ("a failed script leaves nothing", failed_script),
        ("whole tables come out and go in again", whole_tables),
        ("rows that are long together come one by one", long_rows),
        ("the ledger alone tells every row", recorded::tells),
    ]
}

const TABLES: &str = "
CREATE TABLE parents (name TEXT PRIMARY KEY, amount INTEGER CHECK (amount >= 0)) STRICT;
CREATE TABLE children (parent TEXT NOT NULL REFERENCES parents) STRICT;
CREATE INDEX parents_by_amount ON parents (amount);
CREATE TABLE numbers (n INTEGER) STRICT;
";

fn long_rows<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let pages = settle(db.look(|tx| {
        let long = "x".repeat(900_000);
        for start in ["a", "b", "c"] {
            let name = format!("{start}{long}");
            tx.run("INSERT INTO parents VALUES (?, 1)", &[name.as_str().into()])?;
        }
        let tables = tx.tables()?;
        let parents = tables.iter().find(|table| table.name() == "parents");
        let parents = parents.ok_or(DbFault::Unavailable)?;
        let first = tx.page(parents, None, 1)?.ok_or(DbFault::Unavailable)?;
        Ok::<_, DbFault>((
            // Where the limit lies differs. But too long a page fails, and is never cut short.
            tx.page(parents, None, 3)
                .map_or(3, |page| page.map_or(0, |page| page.rows.lines().count())),
            tx.page(parents, Some(&first.last), 1)?
                .map(|page| page.rows.starts_with("[[\"b")),
        ))
    }))?;
    expect("pages", &pages, &(3, Some(true)))
}

/// Whether it has so many rows, and two parts of it make the whole.
fn sums_up(tx: &impl Sql, table: &Table, rows: usize) -> Result<bool, DbFault> {
    let (one, all) = (tx.count(table, None, 1)?, tx.count(table, None, 9)?);
    let rest = match &one.until {
        Some(until) => tx.count(table, Some(until), 9)?,
        None => Stock::default(),
    };
    let both = (
        one.rows.saturating_add(rest.rows),
        one.sum.saturating_add(rest.sum),
    );
    Ok(both == (all.rows, all.sum)
        && all.until.is_none()
        && u32::try_from(rows) == Ok(all.rows)
        && u64::try_from(rows) == Ok(tx.size(table)?))
}

/// Odd names and texts, a row before its parent, and an index that holds every column.
fn whole_tables<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let odd = "CREATE TABLE \"order\" (\"group\" TEXT, b INTEGER, PRIMARY KEY (b, \"group\"))
               STRICT, WITHOUT ROWID;
               CREATE INDEX backwards ON \"order\" (\"group\", b);
               INSERT INTO \"order\" VALUES ('z', 1), ('\"a\"', 2), ('é\n', 9007199254740991);
               CREATE TABLE lines (of TEXT, line INTEGER, place TEXT, PRIMARY KEY (of, line)) STRICT;
               INSERT INTO lines VALUES ('x', 1, 'b'), ('x', 2, 'a'), ('x', 10, 'c'), ('x', 11, 'a');
               INSERT INTO parents VALUES ('ana', 1), ('bo', NULL);
               INSERT INTO children VALUES ('bo'), ('ana');";
    let copy = |tx: &D::Tx| {
        let mut rows = Vec::new();
        for table in tx.tables()? {
            let mut after = None;
            // Two at once, so that a table takes more than one page.
            while let Some(page) = tx.page(&table, after.as_deref(), 2)? {
                let lines = page.rows.lines();
                rows.extend(lines.map(|row| (table.name().to_owned(), row.to_owned())));
                after = Some(page.last);
            }
        }
        Ok::<_, DbFault>(rows)
    };
    let before = settle(db.look(|tx| {
        tx.script(odd)?;
        copy(tx)
    }))?;
    let wanted = [
        ("children", r#"[["bo"]]"#),
        ("children", r#"[["ana"]]"#),
        // In the order of the numbers, though the columns have the names that the reading uses.
        ("lines", r#"[["x",1,"b"]]"#),
        ("lines", r#"[["x",2,"a"]]"#),
        ("lines", r#"[["x",10,"c"]]"#),
        ("lines", r#"[["x",11,"a"]]"#),
        ("order", r#"[["z",1]]"#),
        ("order", r#"[["\"a\"",2]]"#),
        ("order", r#"[["é\n",9007199254740991]]"#),
        ("parents", r#"[["ana",1]]"#),
        ("parents", r#"[["bo",null]]"#),
    ];
    let wanted: Vec<_> = wanted
        .map(|(name, row)| (name.to_owned(), row.to_owned()))
        .into();
    expect("copied", &before, &wanted)?;
    let after = settle(db.look(|tx| {
        tx.script(odd)?;
        tx.script(
            "DELETE FROM children; DELETE FROM parents; DELETE FROM lines; DELETE FROM \"order\"",
        )?;
        tx.script("PRAGMA defer_foreign_keys = ON")?;
        for table in tx.tables()? {
            let rows = before.iter().filter(|(name, _)| name == table.name());
            let rows: Vec<_> = rows.map(|(_, row)| row.as_str()).collect();
            tx.fill(&table, &format!("[{}]", rows.join(",")))?;
            if !sums_up(tx, &table, rows.len())? {
                return Err(DbFault::Unavailable);
            }
        }
        copy(tx)
    }))?;
    expect("filled again", &after, &before)
}

fn set_up<D: Database>(db: &D) -> Outcome {
    settle(db.transact(|tx| tx.script(TABLES)))
}

fn settle<T, E: Debug>(result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{error:?}"))
}

fn expect<T: PartialEq + Debug>(what: &str, found: &T, wanted: &T) -> Outcome {
    if found == wanted {
        return Ok(());
    }
    Err(format!("{what}: found {found:?}, wanted {wanted:?}"))
}

fn add(tx: &impl Sql, name: &str, amount: Option<i64>) -> Result<u64, DbFault> {
    tx.run(
        "INSERT INTO parents (name, amount) VALUES (?, ?)",
        &[name.into(), amount.into()],
    )
}

fn names<D: Database>(db: &D) -> Result<Vec<String>, String> {
    settle(db.look(|tx| {
        tx.rows("SELECT name FROM parents ORDER BY name", &[], |row| {
            row.text("name")
        })
    }))
}

fn keeps<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let changed = settle(db.transact(|tx| add(tx, "a", Some(1))))?;
    expect("changed", &changed, &1)?;
    expect("names", &names(db)?, &vec!["a".to_owned()])
}

#[derive(Debug, PartialEq, Eq)]
enum Ours {
    Refused(u8),
    Db(DbFault),
}

impl From<DbFault> for Ours {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

fn undoes_after_our_error<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let result: Result<(), Ours> = db.transact(|tx| {
        add(tx, "a", None)?;
        Err(Ours::Refused(7))
    });
    expect("our error comes back", &result, &Err(Ours::Refused(7)))?;
    expect("names", &names(db)?, &Vec::new())
}

fn undoes_after_a_refusal<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let result = db.transact(|tx| {
        add(tx, "a", None)?;
        add(tx, "a", None)
    });
    expect("refused", &result.is_err(), &true)?;
    expect("names", &names(db)?, &Vec::new())?;
    settle(db.transact(|tx| add(tx, "b", None)))?;
    expect("still works", &names(db)?, &vec!["b".to_owned()])
}

fn look_leaves_nothing<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let changed = settle(db.look(|tx| add(tx, "a", None)))?;
    expect("the answer comes back", &changed, &1)?;
    expect("names", &names(db)?, &Vec::new())
}

fn aside<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let result = db.transact(|tx| {
        add(tx, "a", None)?;
        let seen = tx.aside(|tx| {
            add(tx, "b", None)?;
            tx.rows("SELECT name FROM parents", &[], |row| row.text("name"))
        })?;
        let refused: Result<(), DbFault> = tx.aside(|tx| {
            add(tx, "c", None)?;
            add(tx, "c", None).map(drop)
        });
        add(tx, "d", None)?;
        Ok::<_, DbFault>((seen.len(), refused.is_err()))
    });
    expect("the answers come back", &settle(result)?, &(2, true))?;
    let left = vec!["a".to_owned(), "d".to_owned()];
    expect("names", &names(db)?, &left)
}

fn nested<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let result = db.transact(|tx| {
        add(tx, "a", None)?;
        db.transact(|tx| add(tx, "b", None))?;
        db.look(|tx| add(tx, "c", None))?;
        let refused: Result<(), Ours> = db.transact(|tx| {
            add(tx, "d", None)?;
            Err(Ours::Refused(1))
        });
        add(tx, "e", None)?;
        Ok::<_, DbFault>(refused)
    });
    expect("the inner error", &settle(result)?, &Err(Ours::Refused(1)))?;
    let left = ["a", "b", "e"].map(str::to_owned).to_vec();
    expect("names", &names(db)?, &left)?;
    let undone: Result<(), Ours> = db.transact(|_| {
        db.transact(|tx| add(tx, "f", None))?;
        Err(Ours::Refused(2))
    });
    expect("the outer error", &undone, &Err(Ours::Refused(2)))?;
    expect("names after it", &names(db)?, &left)
}

/// With rows that point to each other, a trigger that keeps rows, and a view.
fn made_anew<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let more = "CREATE VIEW first_ones AS SELECT name FROM parents;
        CREATE TRIGGER kept BEFORE DELETE ON children BEGIN SELECT raise(ABORT, 'kept'); END;
        CREATE TABLE hens (hen TEXT PRIMARY KEY, egg TEXT REFERENCES eggs) STRICT;
        CREATE TABLE eggs (egg TEXT PRIMARY KEY, hen TEXT REFERENCES hens) STRICT;
        INSERT INTO parents VALUES ('a', 1); INSERT INTO children VALUES ('a');";
    settle(db.transact(|tx| {
        tx.script("PRAGMA defer_foreign_keys = ON")?;
        tx.script(more)?;
        tx.script("INSERT INTO hens VALUES ('h', 'e'); INSERT INTO eggs VALUES ('e', 'h')")
    }))?;
    let emptied = db.transact(|tx| {
        tx.script("PRAGMA defer_foreign_keys = ON")?;
        for view in tx.views()? {
            tx.drop_one(Dropped::View(&view))?;
        }
        for table in tx.tables()? {
            tx.drop_one(Dropped::Table(&table))?;
        }
        let left = (tx.views()?.len(), tx.tables()?.len());
        tx.script(TABLES)?;
        add(tx, "b", None)?;
        Ok::<_, DbFault>(left)
    });
    expect("left", &settle(emptied)?, &(0, 0))?;
    expect("names", &names(db)?, &vec!["b".to_owned()])
}

fn refusal<T>(result: Result<T, DbFault>) -> String {
    match result {
        Ok(_) => "not refused".to_owned(),
        Err(DbFault::Constraint(rule)) => rule.as_str().to_owned(),
        Err(other) => format!("{other:?}"),
    }
}

fn names_the_rule<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    settle(db.transact(|tx| add(tx, "a", None)))?;
    let twice = refusal(db.transact(|tx| add(tx, "a", None)));
    expect("twice", &twice, &"UNIQUE: parents.name".to_owned())?;
    let below = refusal(db.transact(|tx| add(tx, "b", Some(-1))));
    expect("below", &below, &"CHECK: amount >= 0".to_owned())?;
    let orphan = refusal(
        db.transact(|tx| tx.run("INSERT INTO children (parent) VALUES (?)", &["x".into()])),
    );
    expect("orphan", &orphan, &"FOREIGN KEY".to_owned())?;
    let empty = refusal(db.transact(|tx| {
        tx.run(
            "INSERT INTO children (parent) VALUES (?)",
            &[SqlValue::Null],
        )
    }));
    expect("empty", &empty, &"NOT NULL: children.parent".to_owned())
}

fn counts_rows<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let changed = settle(db.transact(|tx| {
        add(tx, "a", Some(1))?;
        add(tx, "b", Some(2))?;
        let changed = tx.run("UPDATE parents SET amount = amount + 1", &[])?;
        let none = tx.run("DELETE FROM parents WHERE name = ?", &["z".into()])?;
        Ok::<_, DbFault>((changed, none))
    }))?;
    expect("changed", &changed, &(2, 0))
}

fn keeps_whole_numbers<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let numbers = [-MAX_INT, -1, 0, 1, 1_798_761_600_000, MAX_INT];
    let found = settle(db.transact(|tx| {
        for number in numbers {
            tx.run("INSERT INTO numbers (n) VALUES (?)", &[number.into()])?;
        }
        tx.rows("SELECT n FROM numbers ORDER BY n", &[], |row| row.int("n"))
    }))?;
    expect("numbers", &found, &numbers.to_vec())?;
    let types = settle(db.look(|tx| {
        tx.rows("SELECT DISTINCT typeof(n) AS t FROM numbers", &[], |row| {
            row.text("t")
        })
    }))?;
    expect("stored as", &types, &vec!["integer".to_owned()])
}

fn refuses_too_much<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let number = db.transact(|tx| tx.run("INSERT INTO numbers (n) VALUES (?)", &[i64::MAX.into()]));
    expect("number", &number, &Err(DbFault::TooLarge))?;
    let many = vec![SqlValue::Int(1); MAX_VALUES.saturating_add(1)];
    let values = db.transact(|tx| tx.run("INSERT INTO numbers (n) VALUES (?)", &many));
    expect("values", &values, &Err(DbFault::TooLarge))?;
    let read = db.look(|tx| tx.rows("SELECT 9007199254740993 AS n", &[], |row| row.int("n")));
    expect("read", &read, &Err(DbFault::Corrupt { column: "n" }))
}

fn keeps_text<D: Database>(db: &D) -> Outcome {
    set_up(db)?;
    let name = "Zoë 🧘 'quoted' 123";
    settle(db.transact(|tx| add(tx, name, None)))?;
    let read = |row: &dyn Row| Ok((row.text("name")?, row.maybe_int("amount")?));
    let found = settle(db.look(|tx| tx.rows("SELECT name, amount FROM parents", &[], read)))?;
    expect("row", &found, &vec![(name.to_owned(), None)])
}

fn names_a_wrong_column<D: Database>(db: &D) -> Outcome {
    let one = |read: fn(&dyn Row) -> Result<(), DbFault>| {
        db.look(|tx| tx.rows("SELECT 'x' AS word, NULL AS empty, 1.5 AS part", &[], read))
    };
    let corrupt = |column| Err(DbFault::Corrupt { column });
    expect(
        "text",
        &one(|row| row.int("word").map(drop)),
        &corrupt("word"),
    )?;
    expect(
        "null",
        &one(|row| row.text("empty").map(drop)),
        &corrupt("empty"),
    )?;
    expect(
        "part",
        &one(|row| row.int("part").map(drop)),
        &corrupt("part"),
    )?;
    expect(
        "missing",
        &one(|row| row.maybe_int("other").map(drop)),
        &corrupt("other"),
    )
}

fn takes_a_list<D: Database>(db: &D) -> Outcome {
    let found = settle(db.look(|tx| {
        tx.rows(
            "SELECT value FROM json_each(?) ORDER BY value",
            &["[\"b\",\"a\"]".into()],
            |row| row.text("value"),
        )
    }))?;
    expect("list", &found, &vec!["a".to_owned(), "b".to_owned()])
}

fn failed_script<D: Database>(db: &D) -> Outcome {
    let failed = db.transact(|tx| {
        tx.script("CREATE TABLE half (a INTEGER) STRICT; CREATE TABLE half (a INTEGER) STRICT;")
    });
    expect("failed", &failed, &Err(DbFault::Unavailable))?;
    settle(db.transact(|tx| tx.script("CREATE TABLE half (a INTEGER) STRICT;")))
}
