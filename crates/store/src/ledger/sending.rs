//! What the sender remembers, so that after any stop it goes on where it was.

use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use jiff::Timestamp;
use openmind_core::id::{Generation, Id, Person};
use openmind_ports::database::{Database, DbFault, Row, Sql};
use openmind_ports::ledger::{Care, LedgerBook, Pack, Sending};
use openmind_ports::repos::watch::LedgerLook;

use super::{lines, look_over, read_until, sign_off, sign_up};
use crate::columns::{as_json, at, first, json, maybe_time, number, parsed, time};
use openmind_ports::repos::erasing::KeptNote;

use crate::repos::SqlStore;

/// Who reads the ledger to send it on.
const READER: &str = "sender";
/// Lines in one file. Large ones are fewer.
const AT_ONCE: u16 = 2_000;
/// Letters in one row. The platform takes no more than 2 MB.
const PART: usize = 1_000_000;

fn read(row: &dyn Row) -> Result<Sending, DbFault> {
    Ok(Sending {
        generation: parsed(row, "generation")?,
        begun_at: time(row, "begun_at")?,
        begins_after: row.int("begins_after")?,
        next_place: number(row, "next_place")?,
        before_sha256: row.maybe_text("before_sha256")?,
        arrived_at: maybe_time(row, "arrived_at")?,
        tries: number(row, "tries")?,
        next_try_at: time(row, "next_try_at")?,
        copied_at: maybe_time(row, "copied_at")?,
        copy_next_at: time(row, "copy_next_at")?,
        copy_asked_at: maybe_time(row, "copy_asked_at")?,
        looked_over_at: maybe_time(row, "looked_over_at")?,
    })
}

fn sending(tx: &impl Sql) -> Result<Option<Sending>, DbFault> {
    let found = tx.rows(
        "SELECT * FROM _ledger_sender WHERE off_at IS NULL
           AND EXISTS (SELECT 1 FROM _ledger_readers WHERE reader = ?)",
        &[READER.into()],
        read,
    )?;
    Ok(first(found))
}

fn place_of(tx: &impl Sql) -> Result<Option<String>, DbFault> {
    let found = tx.rows("SELECT name FROM _ledger_place", &[], |row| {
        row.text("name")
    })?;
    Ok(first(found))
}

fn write_place(tx: &impl Sql, place: &str) -> Result<(), DbFault> {
    tx.run("DELETE FROM _ledger_place", &[])?;
    tx.run(
        "INSERT INTO _ledger_place (only_one, name) VALUES (1, ?)",
        &[place.into()],
    )?;
    Ok(())
}

fn has_come_to(tx: &impl Sql) -> Result<i64, DbFault> {
    let found = tx.rows(
        "SELECT read_until FROM _ledger_readers WHERE reader = ?",
        &[READER.into()],
        |row| row.int("read_until"),
    )?;
    first(found).ok_or(DbFault::Unavailable)
}

/// What a person has to know of it. `None` if it was never on.
pub(crate) fn look(tx: &impl Sql) -> Result<Option<LedgerLook>, DbFault> {
    // The lines have no holes between them, so two numbers say how many wait.
    let found = tx.rows(
        "SELECT coalesce(begun_at, since) AS begun_at, arrived_at, copied_at, off_at, care_json,
           since IS NOT NULL AS is_wrong,
           (SELECT max(n) FROM _ledger) - read_until AS waits,
           (SELECT at FROM _ledger WHERE n > read_until AND kind IN ('end', 'by_hand')
            ORDER BY n LIMIT 1) AS waits_since
         FROM (SELECT 1 AS only_one) AS one
         LEFT JOIN _ledger_sender AS sender ON sender.only_one = one.only_one
         LEFT JOIN _ledger_wrong AS wrong ON wrong.only_one = one.only_one
         LEFT JOIN _ledger_care AS care ON care.only_one = one.only_one
         LEFT JOIN _ledger_readers ON reader = ?
         WHERE begun_at IS NOT NULL OR since IS NOT NULL",
        &[READER.into()],
        |row| {
            let waits = row.maybe_int("waits")?;
            let care = row.maybe_text("care_json")?;
            let care: Option<Care> = care.map(|_| json(row, "care_json")).transpose()?;
            let base = care.as_ref().and_then(|care| care.base.as_ref());
            let base = base.and_then(|base| i64::try_from(base.made_at_ms()).ok());
            Ok(LedgerLook {
                begun_at: time(row, "begun_at")?,
                arrived_at: maybe_time(row, "arrived_at")?,
                copied_at: maybe_time(row, "copied_at")?,
                off_at: maybe_time(row, "off_at")?,
                waits: waits.and_then(|waits| waits.try_into().ok()).unwrap_or(0),
                waits_since: maybe_time(row, "waits_since")?,
                is_wrong: row.int("is_wrong")? == 1,
                proven_at: base.and_then(|ms| Timestamp::from_millisecond(ms).ok()),
                stuck_since: care.as_ref().and_then(|care| {
                    let all = [care.marks_since, care.notes_since, care.files_since];
                    all.into_iter().flatten().min()
                }),
                is_unfit: care.is_some_and(|care| care.failed.is_some()),
            })
        },
    )?;
    Ok(first(found))
}

/// The file that is on its way, in rows that the platform takes.
fn keep(tx: &impl Sql, bytes: &[u8]) -> Result<(), DbFault> {
    let body = STANDARD_NO_PAD.encode(bytes);
    let mut rest = body.as_str();
    while !rest.is_empty() {
        let (part, next) = rest.split_at(PART.min(rest.len()));
        tx.run(
            "INSERT INTO _ledger_packed (part, body)
             SELECT coalesce(max(part), 0) + 1, ? FROM _ledger_packed",
            &[part.into()],
        )?;
        rest = next;
    }
    Ok(())
}

fn forget_packed(tx: &impl Sql) -> Result<(), DbFault> {
    tx.run("DELETE FROM _ledger_packed", &[]).map(drop)
}

impl<D: Database> LedgerBook for SqlStore<D> {
    fn sending(&self) -> Result<Option<Sending>, DbFault> {
        self.0.look(sending)
    }

    fn begin(
        &self,
        generation: &Id<Generation>,
        place: &str,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.transact(|tx| {
            forget_packed(tx)?;
            if place_of(tx)?.is_none_or(|before| before != place) {
                tx.run("DELETE FROM _ledger_care", &[])?;
            }
            write_place(tx, place)?;
            let line = sign_up(tx, READER)?;
            tx.run("DELETE FROM _ledger_sender", &[])?;
            // It may be another bucket now.
            tx.run("DELETE FROM _ledger_notes", &[])?;
            tx.run(
                "INSERT INTO _ledger_sender
                   (only_one, generation, begun_at, begins_after, next_try_at, copy_next_at)
                 VALUES (1, ?1, ?2, ?3, ?2, ?2)",
                &[generation.as_str().into(), at(now), line.number.into()],
            )?;
            Ok(())
        })
    }

    fn place(&self) -> Result<Option<String>, DbFault> {
        self.0.look(place_of)
    }

    fn turn_off(&self, now: Timestamp) -> Result<(), DbFault> {
        self.0.transact(|tx| {
            forget_packed(tx)?;
            tx.run(
                "UPDATE _ledger_sender SET off_at = ?, packed_until = NULL WHERE off_at IS NULL",
                &[at(now)],
            )?;
            sign_off(tx, READER)
        })
    }

    fn pack(&self, also_empty: bool, pack: Pack<'_>) -> Result<bool, DbFault> {
        self.0.transact(|tx| {
            let sending = sending(tx)?.ok_or(DbFault::Unavailable)?;
            let after = has_come_to(tx)?;
            let lines = lines(tx, after, AT_ONCE)?;
            if lines.is_empty() && !also_empty {
                return Ok(false);
            }
            forget_packed(tx)?;
            keep(tx, &pack(&sending, &lines)?)?;
            let until = lines.last().map_or(after, |(number, _)| *number);
            tx.run(
                "UPDATE _ledger_sender SET packed_until = ?",
                &[until.into()],
            )?;
            Ok(true)
        })
    }

    fn packed(&self) -> Result<Option<Vec<u8>>, DbFault> {
        let parts = self.0.look(|tx| {
            tx.rows(
                "SELECT body FROM _ledger_packed ORDER BY part",
                &[],
                |row| row.text("body"),
            )
        })?;
        if parts.is_empty() {
            return Ok(None);
        }
        let bytes = STANDARD_NO_PAD.decode(parts.concat());
        bytes
            .map(Some)
            .map_err(|_| DbFault::Corrupt { column: "body" })
    }

    fn arrived(&self, sha256: &str, now: Timestamp) -> Result<(), DbFault> {
        self.0.transact(|tx| {
            let until = tx.rows(
                "SELECT packed_until FROM _ledger_sender WHERE packed_until IS NOT NULL",
                &[],
                |row| row.int("packed_until"),
            )?;
            // If a restore came between, the file belongs to what was there before.
            let (Some(until), Some(_)) = (first(until), sending(tx)?) else {
                return Ok(());
            };
            forget_packed(tx)?;
            tx.run(
                "UPDATE _ledger_sender SET next_place = next_place + 1, before_sha256 = ?1,
                   arrived_at = ?2, packed_until = NULL, tries = 0",
                &[sha256.into(), at(now)],
            )?;
            read_until(tx, READER, until)
        })
    }

    fn failed(&self, next_try_at: Timestamp) -> Result<(), DbFault> {
        self.0.transact(|tx| {
            tx.run(
                "UPDATE _ledger_sender SET tries = tries + 1, next_try_at = ?",
                &[at(next_try_at)],
            )
            .map(drop)
        })
    }

    fn look_over(&self, now: Timestamp) -> Result<bool, DbFault> {
        self.0.transact(|tx| {
            tx.run("UPDATE _ledger_sender SET looked_over_at = ?", &[at(now)])?;
            look_over(tx)
        })
    }

    fn settings_are(&self, wrong_since: Option<Timestamp>) -> Result<(), DbFault> {
        self.0.transact(|tx| {
            match wrong_since {
                Some(since) => tx.run(
                    "INSERT INTO _ledger_wrong (only_one, since) VALUES (1, ?)
                     ON CONFLICT (only_one) DO NOTHING",
                    &[at(since)],
                ),
                None => tx.run("DELETE FROM _ledger_wrong", &[]),
            }
            .map(drop)
        })
    }

    fn copied(&self, shows: Timestamp, next_at: Timestamp) -> Result<(), DbFault> {
        self.0.transact(|tx| {
            tx.run(
                "UPDATE _ledger_sender SET copied_at = ?, copy_next_at = ?, copy_asked_at = NULL",
                &[at(shows), at(next_at)],
            )
            .map(drop)
        })
    }

    fn copy_later(&self, next_at: Timestamp, asked_at: Option<Timestamp>) -> Result<(), DbFault> {
        self.0.transact(|tx| {
            tx.run(
                "UPDATE _ledger_sender SET copy_next_at = ?, copy_asked_at = ?",
                &[at(next_at), asked_at.map(at).into()],
            )
            .map(drop)
        })
    }

    fn care(&self) -> Result<Option<Care>, DbFault> {
        let found = self.0.look(|tx| {
            tx.rows("SELECT care_json FROM _ledger_care", &[], |row| {
                json(row, "care_json")
            })
        })?;
        Ok(first(found))
    }

    fn keep_care(&self, care: &Care) -> Result<bool, DbFault> {
        let kept = self.0.transact(|tx| {
            tx.run(
                "INSERT INTO _ledger_care (only_one, care_json)
                 SELECT 1, ?1 FROM _ledger_sender WHERE generation = ?2
                 ON CONFLICT (only_one) DO UPDATE SET care_json = excluded.care_json",
                &[as_json(care)?, care.generation.as_str().into()],
            )
        })?;
        Ok(kept > 0)
    }

    fn unsent_notes(
        &self,
        after: Option<&Id<Person>>,
        most: u32,
    ) -> Result<Vec<KeptNote>, DbFault> {
        self.0.look(|tx| {
            tx.rows(
                "SELECT person_id, kept_at FROM erasures
                 WHERE kept_at IS NOT NULL AND person_id > ?1
                   AND NOT EXISTS (SELECT 1 FROM _ledger_notes AS sent
                     WHERE sent.person_id = erasures.person_id AND sent.kept_at = erasures.kept_at)
                 ORDER BY person_id LIMIT ?2",
                &[
                    after.map_or("", |id| id.as_str()).into(),
                    i64::from(most).into(),
                ],
                |row| Ok((time(row, "kept_at")?, parsed(row, "person_id")?)),
            )
        })
    }

    fn note_sent(&self, (kept_at, person): &KeptNote) -> Result<(), DbFault> {
        self.0.transact(|tx| {
            tx.run(
                "INSERT INTO _ledger_notes (person_id, kept_at) VALUES (?1, ?2)
                 ON CONFLICT (person_id) DO UPDATE SET kept_at = excluded.kept_at",
                &[person.as_str().into(), at(*kept_at)],
            )
            .map(drop)
        })
    }

    fn forget_care(&self) -> Result<(), DbFault> {
        self.0
            .transact(|tx| tx.run("DELETE FROM _ledger_care", &[]).map(drop))
    }
}
