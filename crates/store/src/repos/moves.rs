//! Where a move stands, the "no"s it keeps, and the addresses that an instance had before.

use jiff::Timestamp;
use openmind_core::moving::{NewSide, NewState, OldSide, OldState};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::moves::{KeptNo, MOST_KEPT_NOES, MoveRepo, MovedFrom, NoKind};

use super::SqlRepos;
use crate::columns::{at, chosen, first, json, time, word};

fn facts<T: serde::Serialize>(value: &T) -> Result<String, DbFault> {
    serde_json::to_string(value).map_err(|_| DbFault::TooLarge)
}

fn side_of(tx: &impl Sql) -> Result<Option<String>, DbFault> {
    let found = tx.rows("SELECT side FROM moves WHERE only_one = 1", &[], |row| {
        row.text("side")
    })?;
    Ok(first(found))
}

fn is_other(side: Option<&str>, wanted: &str) -> bool {
    side.is_some_and(|side| side != wanted)
}

fn old_from(row: &dyn Row) -> Result<OldSide, DbFault> {
    let state: OldState = chosen(row, "state")?;
    let facts: OldSide = json(row, "facts_json")?;
    if facts.state != state {
        return Err(DbFault::Corrupt { column: "state" });
    }
    Ok(facts)
}

fn new_from(row: &dyn Row) -> Result<NewSide, DbFault> {
    let state: NewState = chosen(row, "state")?;
    let facts: NewSide = json(row, "facts_json")?;
    if facts.state != state {
        return Err(DbFault::Corrupt { column: "state" });
    }
    Ok(facts)
}

fn kept_no(row: &dyn Row) -> Result<KeptNo, DbFault> {
    Ok(KeptNo {
        kind: chosen(row, "kind")?,
        about: row.text("about")?,
        request_json: row.text("request_json")?,
        at: time(row, "at")?,
    })
}

/// Keeps one "no", unless the table is full and this one is new.
pub(crate) fn keep_no(tx: &impl Sql, no: &KeptNo) -> Result<bool, DbFault> {
    let most = i64::try_from(MOST_KEPT_NOES).map_err(|_| DbFault::TooLarge)?;
    let changed = tx.run(
        "INSERT INTO kept_noes (kind, about, request_json, at)
         SELECT ?1, ?2, ?3, ?4
         WHERE EXISTS (SELECT 1 FROM kept_noes WHERE kind = ?1 AND about = ?2)
            OR (SELECT count(*) FROM kept_noes) < ?5
         ON CONFLICT (kind, about) DO UPDATE SET
           request_json = excluded.request_json, at = excluded.at",
        &[
            word(&no.kind)?,
            no.about.as_str().into(),
            no.request_json.as_str().into(),
            at(no.at),
            most.into(),
        ],
    )?;
    Ok(changed > 0)
}

impl<S: Sql> MoveRepo for SqlRepos<'_, S> {
    fn old(&self) -> Result<Option<OldSide>, DbFault> {
        let found = self.0.rows(
            "SELECT side, state, facts_json FROM moves WHERE only_one = 1",
            &[],
            |row| {
                if row.text("side")? != "old" {
                    return Err(DbFault::Corrupt { column: "side" });
                }
                old_from(row)
            },
        )?;
        Ok(first(found))
    }

    fn set_old(&self, old: Option<&OldSide>, now: Timestamp) -> Result<(), DbFault> {
        if is_other(side_of(self.0)?.as_deref(), "old") {
            return Err(DbFault::Corrupt { column: "side" });
        }
        match old {
            None => {
                self.0.run("DELETE FROM moves WHERE only_one = 1", &[])?;
            }
            Some(old) => {
                self.0.run(
                    "INSERT INTO moves (only_one, side, state, facts_json, changed_at)
                     VALUES (1, 'old', ?, ?, ?)
                     ON CONFLICT (only_one) DO UPDATE SET side = 'old', state = excluded.state,
                       facts_json = excluded.facts_json, changed_at = excluded.changed_at",
                    &[word(&old.state)?, facts(old)?.as_str().into(), at(now)],
                )?;
            }
        }
        Ok(())
    }

    fn new_side(&self) -> Result<Option<NewSide>, DbFault> {
        let found = self.0.rows(
            "SELECT side, state, facts_json FROM moves WHERE only_one = 1",
            &[],
            |row| {
                if row.text("side")? != "new" {
                    return Err(DbFault::Corrupt { column: "side" });
                }
                new_from(row)
            },
        )?;
        Ok(first(found))
    }

    fn set_new(&self, new: &NewSide, now: Timestamp) -> Result<(), DbFault> {
        if is_other(side_of(self.0)?.as_deref(), "new") {
            return Err(DbFault::Corrupt { column: "side" });
        }
        self.0.run(
            "INSERT INTO moves (only_one, side, state, facts_json, changed_at)
             VALUES (1, 'new', ?, ?, ?)
             ON CONFLICT (only_one) DO UPDATE SET side = 'new', state = excluded.state,
               facts_json = excluded.facts_json, changed_at = excluded.changed_at",
            &[word(&new.state)?, facts(new)?.as_str().into(), at(now)],
        )?;
        Ok(())
    }

    fn keep_no(&self, no: &KeptNo) -> Result<bool, DbFault> {
        keep_no(self.0, no)
    }

    fn kept_noes(&self) -> Result<Vec<KeptNo>, DbFault> {
        self.0.rows(
            "SELECT kind, about, request_json, at FROM kept_noes ORDER BY at, kind, about",
            &[],
            kept_no,
        )
    }

    fn forget_no(&self, kind: NoKind, about: &str) -> Result<u64, DbFault> {
        self.0.run(
            "DELETE FROM kept_noes WHERE kind = ? AND about = ?",
            &[word(&kind)?, about.into()],
        )
    }

    fn came_from(&self) -> Result<Vec<MovedFrom>, DbFault> {
        self.0.rows(
            "SELECT address, at, is_told FROM moved_from ORDER BY at, address",
            &[],
            |row| {
                Ok(MovedFrom {
                    address: row.text("address")?,
                    at: time(row, "at")?,
                    is_told: row.int("is_told")? != 0,
                })
            },
        )
    }

    fn add_came_from(&self, address: &str, when: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO moved_from (address, at, is_told) VALUES (?, ?, 0)
             ON CONFLICT (address) DO UPDATE SET at = excluded.at, is_told = 0",
            &[address.into(), at(when)],
        )?;
        Ok(())
    }

    fn tell_came_from(&self, address: &str) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE moved_from SET is_told = 1 WHERE address = ?",
            &[address.into()],
        )?;
        Ok(())
    }
}
