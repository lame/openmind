//! What another system said about a studio, and what became of it here.

use jiff::Timestamp;
use openmind_core::business::Business;
use openmind_core::contact::Email;
use openmind_core::id::{Id, Import, Membership, Pass, Person, StoredFile};
use openmind_core::import::plan::{Compared, Count, Measure};
use openmind_core::import::{ImportPart, NameKind, Trouble, TroubleKind, Verdict, columns::Field};
use openmind_core::money::Cents;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::imports::{
    Across, Again, ImportFileRow, ImportRepo, ImportRow, KeptRow, Known, NameRow, Outside,
    PastVisitRow, ReadRow, StagedRow, Taken,
};
use openmind_ports::repos::people::PersonName;

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_json, maybe_time, number, parsed, time, word,
};

/// At most one row for each part and verdict that waits to be brought over.
const WAITING: &str = "SELECT 1 AS n FROM import_rows INDEXED BY import_rows_verdict
    WHERE import_id = ? AND part = ? AND verdict IN ('unchecked','create','link','update','gone')
    LIMIT 1";
/// Like `WAITING`, but leaves out the unchecked rows of a quick reading that stopped.
const WAITING_APART: &str = "SELECT 1 AS n FROM import_rows INDEXED BY import_rows_verdict
    WHERE import_id = ?1 AND part = ?2
      AND verdict IN ('unchecked','create','link','update','gone')
      AND (verdict <> 'unchecked' OR round <> ?3)
    LIMIT 1";
/// The classes of booking rows that could not come over.
const LOST_BOOKINGS: &str = "SELECT DISTINCT json_extract(record_json, '$.session_id') AS class_id
    FROM import_rows INDEXED BY import_rows_verdict
    WHERE import_id = ? AND part = 'bookings' AND verdict IN ('problem', 'left_out')
      AND json_extract(record_json, '$.session_id') IS NOT NULL";

fn import(row: &dyn Row) -> Result<ImportRow, DbFault> {
    Ok(ImportRow {
        id: parsed(row, "import_id")?,
        merchant: parsed(row, "merchant_id")?,
        studio: parsed(row, "studio_id")?,
        source: chosen(row, "source")?,
        future_uses: chosen(row, "future_uses")?,
        state: chosen(row, "state")?,
        round: number(row, "round")?,
        step: maybe_json(row, "step_json")?,
        fault: row.maybe_text("fault")?,
        signed: maybe_json(row, "signed_json")?,
        started_by: parsed(row, "started_by")?,
        started_at: time(row, "started_at")?,
        moved_at: maybe_time(row, "moved_at")?,
        bills_from: maybe_time(row, "bills_from")?,
        counts: maybe_json(row, "counts_json")?.unwrap_or_default(),
        cards_asked_at: maybe_time(row, "cards_asked_at")?,
        fetched: maybe_json(row, "fetched_json")?,
    })
}

fn file(row: &dyn Row) -> Result<ImportFileRow, DbFault> {
    let read_in = row.maybe_int("read_in")?;
    let read_in = read_in.map(u32::try_from).transpose();
    Ok(ImportFileRow {
        id: parsed(row, "file_id")?,
        import: parsed(row, "import_id")?,
        name: row.text("name")?,
        bytes: number(row, "bytes")?,
        part_bytes: number(row, "part_bytes")?,
        parts_here: number(row, "parts_here")?,
        layout: maybe_json(row, "layout_json")?,
        head: maybe_json(row, "head_json")?,
        read_in: read_in.map_err(|_| DbFault::Corrupt { column: "read_in" })?,
        rows_read: number(row, "rows_read")?,
        added_at: time(row, "added_at")?,
    })
}

fn staged(row: &dyn Row) -> Result<StagedRow, DbFault> {
    Ok(StagedRow {
        part: chosen(row, "part")?,
        outside_id: row.text("outside_id")?,
        who: row.maybe_text("who")?,
        record: json(row, "record_json")?,
        troubles: json(row, "troubles_json")?,
        verdict: chosen(row, "verdict")?,
        sort: row.text("sort")?,
        our_id: row.maybe_text("our_id")?,
        made: row.int("made")? == 1,
        applied: maybe_json(row, "applied_json")?,
        is_ours: row.maybe_int("ours_since")?.is_some(),
    })
}

fn name(row: &dyn Row) -> Result<NameRow, DbFault> {
    Ok(NameRow {
        kind: chosen(row, "kind")?,
        plain: row.text("plain")?,
        name: row.text("name")?,
        decision: chosen(row, "decision")?,
        our_id: row.maybe_text("our_id")?,
        made: row.int("made")? == 1,
    })
}

fn maybe_as_json<T: serde::Serialize>(value: Option<&T>) -> Result<SqlValue, DbFault> {
    value.map_or(Ok(SqlValue::Null), |value| as_json(value))
}

/// Both sides of each measure: what the files say, and what is here. Without what is ours by now,
/// because it has gone on by itself.
const COMPARED: [(Measure, &str); 7] = [
    (
        Measure::People,
        "SELECT count(*) AS theirs, count(person_id) AS ours
         FROM import_rows LEFT JOIN people ON person_id = our_id
           AND people.state IN ('active', 'archived')
         WHERE import_id = ? AND part = 'people' AND verdict NOT IN ('over', 'gone')",
    ),
    (
        Measure::Credit,
        "SELECT coalesce(sum(CAST(json_extract(record_json, '$.amount') AS INTEGER)), 0) AS theirs,
           (SELECT coalesce(sum(amount_cents), 0) FROM credit_moves
            WHERE move_id IN (SELECT our_id FROM followed)
              AND merchant_id = (SELECT merchant_id FROM imports WHERE import_id = ?1)) AS ours
         FROM import_rows
         WHERE import_id = ?1 AND part = 'credit' AND ours_since IS NULL AND troubles_json NOT LIKE '%runs_here%'
           AND verdict NOT IN ('over', 'gone')",
    ),
    (
        Measure::GiftCards,
        "SELECT coalesce(sum(CAST(json_extract(record_json, '$.amount') AS INTEGER)), 0) AS theirs,
           coalesce(sum(amount_cents), 0) AS ours
         FROM import_rows LEFT JOIN gift_cards ON gift_card_id = our_id
         WHERE import_id = ? AND ours_since IS NULL AND troubles_json NOT LIKE '%runs_here%'
           AND part = 'gift_cards' AND verdict NOT IN ('over', 'gone')",
    ),
    (
        Measure::PassVisits,
        "SELECT coalesce(sum(CAST(json_extract(record_json, '$.visits_left') AS INTEGER)), 0)
             AS theirs,
           coalesce(sum(uses_granted - iif(future_uses = 'not_yet', 0, (SELECT coalesce(sum(uses), 0)
             FROM entitlement_uses WHERE entitlement_id = our_id))), 0) AS ours
         FROM import_rows JOIN imports USING (import_id)
           LEFT JOIN entitlements ON entitlement_id = our_id
         WHERE import_id = ? AND ours_since IS NULL AND troubles_json NOT LIKE '%runs_here%'
           AND part = 'passes' AND verdict NOT IN ('over', 'gone')",
    ),
    (
        Measure::Memberships,
        "SELECT count(*) AS theirs, count(membership_id) AS ours
         FROM import_rows LEFT JOIN memberships ON membership_id = our_id
         WHERE import_id = ? AND ours_since IS NULL AND troubles_json NOT LIKE '%runs_here%'
           AND part = 'memberships' AND verdict NOT IN ('over', 'gone')",
    ),
    (
        Measure::NextBills,
        "SELECT coalesce(sum(CAST(json_extract(record_json, '$.price') AS INTEGER)), 0) AS theirs,
           coalesce(sum(json_extract(terms_json, '$.price')), 0) AS ours
         FROM import_rows LEFT JOIN memberships ON membership_id = our_id
         WHERE import_id = ? AND ours_since IS NULL AND troubles_json NOT LIKE '%runs_here%'
           AND part = 'memberships' AND verdict NOT IN ('over', 'gone')",
    ),
    (
        Measure::Bookings,
        "SELECT count(*) AS theirs, count(booking_id) AS ours
         FROM import_rows LEFT JOIN bookings ON booking_id = our_id
           AND bookings.state IN ('booked', 'waitlisted')
         WHERE import_id = ? AND ours_since IS NULL AND troubles_json NOT LIKE '%runs_here%'
           AND part IN ('bookings', 'appointments')
           AND verdict NOT IN ('over', 'gone')",
    ),
];

impl<S: Sql> SqlRepos<'_, S> {
    fn each(&self, statements: &[&'static str], id: &str) -> Result<(), DbFault> {
        for sql in statements {
            self.0.run(sql, &[id.into()])?;
        }
        Ok(())
    }
}

/// The client that a row of the past is about. An address that two of them have names neither.
macro_rules! client_of_past {
    () => {
        "coalesce(
           (SELECT our_id FROM import_rows WHERE import_id = r.import_id AND part = 'people'
              AND outside_id = r.who),
           (SELECT max(our_id) FROM (SELECT our_id FROM import_rows INDEXED BY import_rows_other
              WHERE import_id = r.import_id AND part = 'people' AND verdict <> 'problem'
                AND other_name = r.who LIMIT 2) HAVING count(*) = 1))"
    };
}

/// Why a row of the past has no client: nobody is called so, or two clients have the address and it
/// does not say which of them came.
fn not_known() -> Result<[SqlValue; 2], DbFault> {
    Ok([
        as_json(&Trouble::unknown(Field::PersonId))?,
        as_json(&Trouble::of(TroubleKind::Conflict, Field::PersonId))?,
    ])
}

impl<S: Sql> SqlRepos<'_, S> {
    /// The next of these that were to come over have no client here after all.
    fn lose_past(&self, id: &Id<Import>, part: ImportPart, most: u64) -> Result<u64, DbFault> {
        let [unknown, shared] = not_known()?;
        self.0.run(
            "UPDATE import_rows AS r SET verdict = 'problem', troubles_json =
               json_insert(troubles_json, '$[#]', json((
                 SELECT iif(count(*) > 1, ?5, ?4) FROM (
                   SELECT 1 FROM import_rows INDEXED BY import_rows_other
                   WHERE import_id = r.import_id AND part = 'people' AND verdict <> 'problem'
                     AND other_name = r.who LIMIT 2))))
             WHERE import_id = ?1 AND part = ?2 AND outside_id IN (
               SELECT outside_id FROM import_rows WHERE import_id = ?1 AND part = ?2
                 AND verdict = 'create' ORDER BY sort, outside_id LIMIT ?3)",
            &[
                id.as_str().into(),
                word(&part)?,
                i64::try_from(most).unwrap_or(i64::MAX).into(),
                unknown,
                shared,
            ],
        )
    }
}

impl<S: Sql> ImportRepo for SqlRepos<'_, S> {
    fn all(&self) -> Result<Vec<ImportRow>, DbFault> {
        let sql = "SELECT * FROM imports ORDER BY started_at DESC, import_id DESC";
        self.0.rows(sql, &[], import)
    }

    fn get(&self, id: &Id<Import>) -> Result<Option<ImportRow>, DbFault> {
        let sql = "SELECT * FROM imports WHERE import_id = ?";
        Ok(first(self.0.rows(sql, &[id.as_str().into()], import)?))
    }

    fn add(&self, new: &ImportRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO imports (import_id, merchant_id, studio_id, source, future_uses, state,
               round, started_by, started_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                new.merchant.as_str().into(),
                new.studio.as_str().into(),
                word(&new.source)?,
                word(&new.future_uses)?,
                word(&new.state)?,
                i64::from(new.round).into(),
                new.started_by.as_str().into(),
                at(new.started_at),
            ],
        )?;
        Ok(())
    }

    fn change(&self, row: &ImportRow) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE imports SET future_uses = ?, state = ?, round = ?, step_json = ?, fault = ?,
               signed_json = ?, moved_at = ?, bills_from = ?, counts_json = ?,
               cards_asked_at = ?, fetched_json = ?
             WHERE import_id = ?",
            &[
                word(&row.future_uses)?,
                word(&row.state)?,
                i64::from(row.round).into(),
                maybe_as_json(row.step.as_ref())?,
                row.fault.as_deref().into(),
                maybe_as_json(row.signed.as_ref())?,
                maybe_at(row.moved_at),
                maybe_at(row.bills_from),
                as_json(&row.counts)?,
                maybe_at(row.cards_asked_at),
                maybe_as_json(row.fetched.as_ref())?,
                row.id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn files(&self, id: &Id<Import>) -> Result<Vec<ImportFileRow>, DbFault> {
        let sql = "SELECT * FROM import_files WHERE import_id = ? ORDER BY added_at, file_id";
        self.0.rows(sql, &[id.as_str().into()], file)
    }

    fn file(&self, id: &Id<StoredFile>) -> Result<Option<ImportFileRow>, DbFault> {
        let sql = "SELECT * FROM import_files WHERE file_id = ?";
        Ok(first(self.0.rows(sql, &[id.as_str().into()], file)?))
    }

    fn put_file(&self, row: &ImportFileRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO import_files (file_id, import_id, name, bytes, part_bytes, parts_here,
               layout_json, head_json, read_in, rows_read, added_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT DO UPDATE SET parts_here = excluded.parts_here,
               layout_json = excluded.layout_json, head_json = excluded.head_json,
               read_in = excluded.read_in, rows_read = excluded.rows_read",
            &[
                row.id.as_str().into(),
                row.import.as_str().into(),
                row.name.as_str().into(),
                i64::from(row.bytes).into(),
                i64::from(row.part_bytes).into(),
                i64::from(row.parts_here).into(),
                maybe_as_json(row.layout.as_ref())?,
                maybe_as_json(row.head.as_ref())?,
                row.read_in.map(i64::from).into(),
                i64::from(row.rows_read).into(),
                at(row.added_at),
            ],
        )?;
        Ok(())
    }

    fn remove_file(&self, id: &Id<StoredFile>) -> Result<(), DbFault> {
        let sql = "DELETE FROM import_files WHERE file_id = ?";
        self.0.run(sql, &[id.as_str().into()])?;
        Ok(())
    }

    fn keep(&self, id: &Id<Import>, row: &ReadRow, round: u32) -> Result<KeptRow, DbFault> {
        let part = word(&row.part)?;
        let key: [SqlValue; 3] = [
            id.as_str().into(),
            part.clone(),
            row.outside_id.as_str().into(),
        ];
        let before = self.0.rows(
            "SELECT round, record_hash FROM import_rows
             WHERE import_id = ? AND part = ? AND outside_id = ?",
            &key,
            |found| Ok((number::<u32>(found, "round")?, found.text("record_hash")?)),
        )?;
        let kept = match first(before) {
            Some((last, hash)) if last == round => {
                let same = hash == row.hash;
                return Ok(KeptRow::Twice { same });
            }
            Some(_) => KeptRow::Again,
            None => KeptRow::New,
        };
        let [import, part, outside_id] = key;
        self.0.run(
            "INSERT INTO import_rows (import_id, part, outside_id, other_name, who, record_json,
               record_hash, troubles_json, verdict, sort, round)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT DO UPDATE SET
               verdict = iif(record_hash = excluded.record_hash AND verdict = 'same', 'same',
                 excluded.verdict),
               other_name = excluded.other_name, who = excluded.who,
               troubles_json = iif(record_hash = excluded.record_hash AND verdict = 'same',
                 troubles_json, excluded.troubles_json),
               record_json = excluded.record_json, record_hash = excluded.record_hash, sort = excluded.sort,
               round = excluded.round",
            &[
                import,
                part,
                outside_id,
                row.other_name.as_deref().into(),
                row.who.as_deref().into(),
                as_json(&row.record)?,
                row.hash.as_str().into(),
                as_json(&row.troubles)?,
                word(&row.verdict)?,
                row.sort.as_str().into(),
                i64::from(round).into(),
            ],
        )?;
        Ok(kept)
    }

    fn rows(
        &self,
        id: &Id<Import>,
        (part, verdict): (ImportPart, Verdict),
        after: Option<(&str, &str)>,
        most: u32,
    ) -> Result<Vec<StagedRow>, DbFault> {
        let (sort, outside_id) = after.unwrap_or_default();
        self.0.rows(
            "SELECT * FROM import_rows WHERE import_id = ? AND part = ? AND verdict = ?
               AND (sort, outside_id) > (?, ?)
             ORDER BY sort, outside_id LIMIT ?",
            &[
                id.as_str().into(),
                word(&part)?,
                word(&verdict)?,
                sort.into(),
                outside_id.into(),
                i64::from(most).into(),
            ],
            staged,
        )
    }

    fn find(
        &self,
        id: &Id<Import>,
        part: ImportPart,
        name: Outside<'_>,
    ) -> Result<Vec<StagedRow>, DbFault> {
        let (sql, name) = match name {
            Outside::Id(name) => (
                "SELECT * FROM import_rows WHERE import_id = ? AND part = ? AND outside_id = ?",
                name,
            ),
            Outside::OtherName(name) => (
                "SELECT * FROM import_rows INDEXED BY import_rows_other
                 WHERE import_id = ? AND part = ? AND other_name = ? LIMIT 2",
                name,
            ),
        };
        let about = [id.as_str().into(), word(&part)?, name.into()];
        self.0.rows(sql, &about, staged)
    }

    fn people_rows(&self, id: &Id<Import>) -> Result<Vec<StagedRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM import_rows WHERE import_id = ? AND part = 'people'
             ORDER BY outside_id",
            &[id.as_str().into()],
            staged,
        )
    }

    fn people_after(
        &self,
        id: &Id<Import>,
        after: &str,
        most: u32,
    ) -> Result<Vec<StagedRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM import_rows
             WHERE import_id = ? AND part = 'people' AND outside_id > ?
             ORDER BY outside_id LIMIT ?",
            &[id.as_str().into(), after.into(), i64::from(most).into()],
            staged,
        )
    }

    fn has_of(&self, id: &Id<Import>, part: ImportPart, who: &str) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM import_rows INDEXED BY import_rows_who
             WHERE import_id = ? AND part = ? AND part NOT IN ('past_visits', 'past_sales') AND who = ?
               AND verdict <> 'gone' LIMIT 1",
            &[id.as_str().into(), word(&part)?, who.into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn lost_booking_classes(&self, id: &Id<Import>) -> Result<Vec<String>, DbFault> {
        self.0.rows(LOST_BOOKINGS, &[id.as_str().into()], |row| {
            row.text("class_id")
        })
    }

    fn has_waiting(&self, id: &Id<Import>) -> Result<bool, DbFault> {
        for part in ImportPart::ALL {
            let found = self
                .0
                .rows(WAITING, &[id.as_str().into(), word(&part)?], |row| {
                    row.int("n")
                })?;
            if !found.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn has_waiting_apart(&self, id: &Id<Import>, round: u32) -> Result<bool, DbFault> {
        for part in ImportPart::ALL {
            let found = self.0.rows(
                WAITING_APART,
                &[id.as_str().into(), word(&part)?, i64::from(round).into()],
                |row| row.int("n"),
            )?;
            if !found.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn of_client(
        &self,
        id: &Id<Import>,
        part: ImportPart,
        who: &str,
    ) -> Result<Vec<StagedRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM import_rows INDEXED BY import_rows_who
             WHERE import_id = ? AND part = ? AND part NOT IN ('past_visits', 'past_sales')
               AND who = ? ORDER BY outside_id",
            &[id.as_str().into(), word(&part)?, who.into()],
            staged,
        )
    }

    fn next_client(&self, id: &Id<Import>, after: Option<&str>) -> Result<Option<String>, DbFault> {
        // A name that we made ourselves begins with `~`, and the other system does not know it.
        let found = self.0.rows(
            "SELECT outside_id FROM import_rows
             WHERE import_id = ? AND part = 'people' AND outside_id > ? AND outside_id < '~'
             ORDER BY outside_id LIMIT 1",
            &[id.as_str().into(), after.unwrap_or_default().into()],
            |row| row.text("outside_id"),
        )?;
        Ok(first(found))
    }

    fn next_met(
        &self,
        id: &Id<Import>,
        round: u32,
        after: Option<&str>,
    ) -> Result<Option<String>, DbFault> {
        let found = self.0.rows(
            "SELECT min(who) AS who FROM (
               SELECT * FROM (SELECT who FROM import_rows INDEXED BY import_rows_who
                 WHERE import_id = ?1 AND part = 'bookings' AND who > ?2 AND round = ?3
                   AND part NOT IN ('past_visits', 'past_sales')
                 ORDER BY who LIMIT 1)
               UNION ALL SELECT * FROM (SELECT who FROM import_rows INDEXED BY import_rows_who
                 WHERE import_id = ?1 AND part = 'appointments' AND who > ?2 AND round = ?3
                   AND part NOT IN ('past_visits', 'past_sales')
                 ORDER BY who LIMIT 1)
               UNION ALL SELECT min(who) FROM import_rows INDEXED BY import_rows_round
                 WHERE import_id = ?1 AND part = 'past_sales' AND who > ?2 AND round = ?3)",
            &[
                id.as_str().into(),
                after.unwrap_or_default().into(),
                i64::from(round).into(),
            ],
            |row| row.maybe_text("who"),
        )?;
        Ok(first(found).flatten())
    }

    fn of_ours(
        &self,
        id: &Id<Import>,
        part: ImportPart,
        our_id: &str,
    ) -> Result<Option<StagedRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM import_rows WHERE our_id = ? AND import_id = ? AND part = ? LIMIT 1",
            &[our_id.into(), id.as_str().into(), word(&part)?],
            staged,
        )?;
        Ok(first(found))
    }

    fn troubled(
        &self,
        id: &Id<Import>,
        part: ImportPart,
        after: &str,
        most: u32,
    ) -> Result<Vec<StagedRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM import_rows INDEXED BY import_rows_troubled
             WHERE import_id = ? AND part = ? AND outside_id > ?
               AND troubles_json <> '[]' ORDER BY outside_id LIMIT ?",
            &[
                id.as_str().into(),
                word(&part)?,
                after.into(),
                i64::from(most).into(),
            ],
            staged,
        )
    }

    fn give_up(&self, id: &Id<Import>, most: u32) -> Result<bool, DbFault> {
        // The rows of a part come by their verdict, so those that are done are not read again. What
        // never came over is only forgotten.
        let statements = [
            "DELETE FROM import_rows WHERE import_id = ?1 AND part = ?3 AND our_id IS NULL
               AND outside_id IN (
                 SELECT outside_id FROM import_rows INDEXED BY import_rows_verdict
                 WHERE import_id = ?1 AND part = ?3 AND verdict IN ('unchecked', 'create', 'link',
                   'update', 'same', 'left_out', 'over', 'problem') LIMIT ?2)",
            "UPDATE import_rows SET verdict = 'gone'
             WHERE import_id = ?1 AND part = ?3 AND our_id IS NOT NULL AND outside_id IN (
               SELECT outside_id FROM import_rows INDEXED BY import_rows_verdict
               WHERE import_id = ?1 AND part = ?3 AND verdict IN ('unchecked', 'create', 'link',
                 'update', 'same', 'left_out', 'over', 'problem') LIMIT ?2)",
        ];
        let about: [SqlValue; 2] = [id.as_str().into(), i64::from(most).into()];
        let mut found = false;
        for part in ImportPart::ALL {
            let [import, most] = about.clone();
            let of_part = [import, most, word(&part)?];
            for sql in statements {
                found |= self.0.run(sql, &of_part)? > 0;
            }
        }
        for sql in [
            "DELETE FROM past_visits WHERE import_id = ?1 AND outside_id IN (
               SELECT outside_id FROM past_visits WHERE import_id = ?1 LIMIT ?2)",
            "DELETE FROM past_sales WHERE import_id = ?1 AND outside_id IN (
               SELECT outside_id FROM past_sales WHERE import_id = ?1 LIMIT ?2)",
        ] {
            found |= self.0.run(sql, &about)? > 0;
        }
        Ok(found)
    }

    fn mark(&self, id: &Id<Import>, row: &StagedRow) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE import_rows SET verdict = ?, troubles_json = ?, our_id = ?, made = ?,
               applied_json = ?
             WHERE import_id = ? AND part = ? AND outside_id = ?",
            &[
                word(&row.verdict)?,
                as_json(&row.troubles)?,
                row.our_id.as_deref().into(),
                i64::from(row.made).into(),
                maybe_as_json(row.applied.as_ref())?,
                id.as_str().into(),
                word(&row.part)?,
                row.outside_id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn check_past(&self, id: &Id<Import>, part: ImportPart, most: u32) -> Result<u64, DbFault> {
        let [unknown, shared] = not_known()?;
        let checked = self.0.run(
            "UPDATE import_rows AS r SET
               verdict = CASE WHEN n.is_here THEN 'same' WHEN n.why IS NULL THEN 'create' ELSE 'problem' END,
               troubles_json = iif(n.why IS NULL, n.others, json_insert(n.others, '$[#]', json(n.why)))
             FROM (SELECT outside_id,
                 EXISTS (SELECT 1 FROM past_visits WHERE import_id = o.import_id
                   AND outside_id = o.outside_id AND o.part = 'past_visits'
                   AND outcome = iif(o.record_json ->> '$.booking_state' IN
                     ('attended', 'no_show', 'late_cancelled', 'cancelled'),
                     o.record_json ->> '$.booking_state', outcome))
                 OR EXISTS (SELECT 1 FROM past_sales WHERE import_id = o.import_id
                   AND outside_id = o.outside_id AND o.part = 'past_sales') AS is_here,
                 (SELECT json_group_array(json(value)) FROM json_each(o.troubles_json)
                   WHERE value NOT IN (?4, ?5)) AS others,
                 iif(EXISTS (SELECT 1 FROM import_rows WHERE import_id = o.import_id
                     AND part = 'people' AND verdict <> 'problem' AND outside_id = o.who), NULL,
                   (SELECT CASE count(*) WHEN 0 THEN ?4 WHEN 1 THEN NULL ELSE ?5 END FROM (
                     SELECT 1 FROM import_rows INDEXED BY import_rows_other
                     WHERE import_id = o.import_id AND part = 'people' AND verdict <> 'problem'
                       AND other_name = o.who LIMIT 2))) AS why
               FROM import_rows AS o INDEXED BY import_rows_verdict
               WHERE import_id = ?1 AND part = ?2 AND verdict = 'unchecked' LIMIT ?3) AS n
             WHERE r.import_id = ?1 AND r.part = ?2 AND r.outside_id = n.outside_id",
            &[
                id.as_str().into(),
                word(&part)?,
                i64::from(most).into(),
                unknown,
                shared,
            ],
        )?;
        // What is here already is not kept twice.
        self.0.run(
            "DELETE FROM import_rows INDEXED BY import_rows_verdict
             WHERE import_id = ? AND part = ? AND verdict = 'same'",
            &[id.as_str().into(), word(&part)?],
        )?;
        Ok(checked)
    }

    fn drop_row(&self, id: &Id<Import>, part: ImportPart, outside_id: &str) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM import_rows WHERE import_id = ? AND part = ? AND outside_id = ?",
            &[id.as_str().into(), word(&part)?, outside_id.into()],
        )?;
        Ok(())
    }

    fn uncheck(
        &self,
        id: &Id<Import>,
        part: ImportPart,
        how: Again,
        most: u32,
    ) -> Result<bool, DbFault> {
        // A list for each case, because a search by verdict must not read what stays as it is.
        let sql = match (part.is_history(), how) {
            (true, _) => {
                "UPDATE import_rows SET verdict = 'unchecked'
                 WHERE import_id = ?1 AND part = ?2 AND outside_id IN (
                   SELECT outside_id FROM import_rows AS r INDEXED BY import_rows_verdict
                   WHERE import_id = ?1 AND part = ?2 AND verdict = 'problem' AND EXISTS (
                     SELECT 1 FROM json_each(r.troubles_json) WHERE value IN (?4, ?5)) LIMIT ?3)"
            }
            (false, Again::Open) => {
                "UPDATE import_rows SET verdict = 'unchecked'
                 WHERE import_id = ?1 AND part = ?2 AND outside_id IN (
                   SELECT outside_id FROM import_rows INDEXED BY import_rows_verdict
                   WHERE import_id = ?1 AND part = ?2
                     AND verdict IN ('create', 'link', 'update', 'left_out', 'problem')
                     AND ours_since IS NULL LIMIT ?3)"
            }
            (false, Again::All) => {
                "UPDATE import_rows SET verdict = 'unchecked'
                 WHERE import_id = ?1 AND part = ?2 AND outside_id IN (
                   SELECT outside_id FROM import_rows INDEXED BY import_rows_verdict
                   WHERE import_id = ?1 AND part = ?2 AND verdict IN ('create', 'link', 'update',
                     'left_out', 'problem', 'same', 'over') AND ours_since IS NULL LIMIT ?3)"
            }
        };
        let mut about = vec![id.as_str().into(), word(&part)?, i64::from(most).into()];
        if part.is_history() {
            // Only another client can help such a row. What it says wrong itself stays so.
            about.extend(not_known()?);
        }
        Ok(self.0.run(sql, &about)? > 0)
    }

    fn sweep(
        &self,
        id: &Id<Import>,
        part: ImportPart,
        round: u32,
        most: u32,
    ) -> Result<bool, DbFault> {
        let about = [
            id.as_str().into(),
            word(&part)?,
            i64::from(round).into(),
            i64::from(most).into(),
        ];
        let statements = [
            "DELETE FROM import_rows WHERE import_id = ?1 AND part = ?2 AND outside_id IN (
               SELECT outside_id FROM import_rows INDEXED BY import_rows_round
               WHERE import_id = ?1 AND part = ?2 AND round < ?3 AND our_id IS NULL LIMIT ?4)",
            // They count as seen in this round, so the next step does not meet them again. What is
            // ours by now stays as it is.
            "UPDATE import_rows SET verdict = iif(ours_since IS NULL, 'gone', verdict), round = ?3
             WHERE import_id = ?1 AND part = ?2 AND outside_id IN (
               SELECT outside_id FROM import_rows INDEXED BY import_rows_round
               WHERE import_id = ?1 AND part = ?2 AND round < ?3 LIMIT ?4)",
        ];
        let mut found = false;
        for sql in statements {
            found |= self.0.run(sql, &about)? > 0;
        }
        Ok(found)
    }

    fn sweep_classes(
        &self,
        id: &Id<Import>,
        classes: &[String],
        round: u32,
        most: u32,
    ) -> Result<bool, DbFault> {
        let classes = as_json(classes)?;
        let about = [
            id.as_str().into(),
            i64::from(round).into(),
            i64::from(most).into(),
            classes,
        ];
        let statements = [
            "DELETE FROM import_rows WHERE import_id = ?1 AND part = 'bookings'
               AND outside_id IN (
                 SELECT outside_id FROM import_rows INDEXED BY import_rows_round
                 WHERE import_id = ?1 AND part = 'bookings' AND round < ?2 AND our_id IS NULL
                   AND json_extract(record_json, '$.session_id')
                     IN (SELECT value FROM json_each(?4))
                 LIMIT ?3)",
            "UPDATE import_rows SET verdict = iif(ours_since IS NULL, 'gone', verdict), round = ?2
             WHERE import_id = ?1 AND part = 'bookings' AND outside_id IN (
               SELECT outside_id FROM import_rows INDEXED BY import_rows_round
               WHERE import_id = ?1 AND part = 'bookings' AND round < ?2
                 AND json_extract(record_json, '$.session_id')
                   IN (SELECT value FROM json_each(?4))
               LIMIT ?3)",
        ];
        let mut found = false;
        for sql in statements {
            found |= self.0.run(sql, &about)? > 0;
        }
        Ok(found)
    }

    fn counts(&self, id: &Id<Import>) -> Result<Vec<Count>, DbFault> {
        self.0.rows(
            "SELECT a.part, a.verdict, a.n, coalesce(t.n, 0) AS troubled FROM (
               SELECT part, verdict, count(*) AS n FROM import_rows INDEXED BY import_rows_verdict
               WHERE import_id = ?1 GROUP BY part, verdict) AS a LEFT JOIN (
               SELECT part, verdict, count(*) AS n FROM import_rows INDEXED BY import_rows_troubled
               WHERE import_id = ?1 AND troubles_json <> '[]' GROUP BY part, verdict) AS t
               USING (part, verdict)
             UNION ALL SELECT 'past_visits', 'same', count(*), 0 FROM past_visits
             WHERE import_id = ?1 HAVING count(*) > 0
             UNION ALL SELECT 'past_sales', 'same', count(*), 0 FROM past_sales
             WHERE import_id = ?1 HAVING count(*) > 0",
            &[id.as_str().into()],
            |row| {
                Ok(Count {
                    part: chosen(row, "part")?,
                    verdict: chosen(row, "verdict")?,
                    rows: number(row, "n")?,
                    troubled: number(row, "troubled")?,
                })
            },
        )
    }

    fn compare(&self, id: &Id<Import>) -> Result<Vec<Compared>, DbFault> {
        let both = COMPARED.iter().map(|(measure, sql)| {
            let found = self.0.rows(sql, &[id.as_str().into()], |row| {
                Ok(Compared {
                    measure: *measure,
                    theirs: row.int("theirs")?,
                    ours: row.int("ours")?,
                })
            })?;
            first(found).ok_or(DbFault::Corrupt { column: "theirs" })
        });
        both.collect()
    }

    fn meet(
        &self,
        id: &Id<Import>,
        kind: NameKind,
        plain: &str,
        name: &str,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO import_names (import_id, kind, plain, name, decision)
             VALUES (?, ?, ?, ?, 'open') ON CONFLICT DO NOTHING",
            &[id.as_str().into(), word(&kind)?, plain.into(), name.into()],
        )?;
        Ok(())
    }

    fn names(&self, id: &Id<Import>) -> Result<Vec<NameRow>, DbFault> {
        let sql = "SELECT * FROM import_names WHERE import_id = ? ORDER BY kind, plain";
        self.0.rows(sql, &[id.as_str().into()], name)
    }

    fn decide(
        &self,
        id: &Id<Import>,
        row: &NameRow,
        by: Option<&Id<Person>>,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE import_names SET decision = ?, our_id = ?, made = ?,
               decided_by = coalesce(?, decided_by)
             WHERE import_id = ? AND kind = ? AND plain = ?",
            &[
                word(&row.decision)?,
                row.our_id.as_deref().into(),
                i64::from(row.made).into(),
                by.map(Id::as_str).into(),
                id.as_str().into(),
                word(&row.kind)?,
                row.plain.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn keep_past(&self, id: &Id<Import>, part: ImportPart, most: u32) -> Result<u64, DbFault> {
        let about = [id.as_str().into(), word(&part)?, i64::from(most).into()];
        let sql = if part == ImportPart::PastVisits {
            concat!(
                "INSERT OR IGNORE INTO past_visits (import_id, outside_id, person_id, service_name,
               instructor_name, on_day, outcome)
             SELECT r.import_id, r.outside_id, r.person, json_extract(r.record_json, '$.service'),
               json_extract(r.record_json, '$.staff'), json_extract(r.record_json, '$.day'),
               CASE json_extract(r.record_json, '$.booking_state')
                 WHEN 'attended' THEN 'attended' WHEN 'no_show' THEN 'no_show'
                 WHEN 'late_cancelled' THEN 'late_cancelled' WHEN 'cancelled' THEN 'cancelled'
                 ELSE 'unknown' END
             FROM (SELECT * FROM (SELECT r.*, ",
                client_of_past!(),
                " AS person
               FROM import_rows AS r WHERE import_id = ?1 AND part = ?2 AND verdict = 'create'
               ORDER BY sort, outside_id LIMIT ?3) WHERE person IS NOT NULL) AS r
             WHERE true
             -- Some put down only days later who came, and some put it right.
             ON CONFLICT (import_id, outside_id) DO UPDATE SET outcome = excluded.outcome
               WHERE excluded.outcome <> 'unknown'"
            )
        } else {
            concat!(
                "INSERT OR IGNORE INTO past_sales (import_id, outside_id, person_id, on_day, description,
               paid_with, total_cents)
             SELECT r.import_id, r.outside_id, r.person, json_extract(r.record_json, '$.day'),
               json_extract(r.record_json, '$.description'),
               json_extract(r.record_json, '$.paid_with'),
               CAST(json_extract(r.record_json, '$.total') AS INTEGER)
             FROM (SELECT * FROM (SELECT r.*, ",
                client_of_past!(),
                " AS person
               FROM import_rows AS r WHERE import_id = ?1 AND part = ?2 AND verdict = 'create'
               ORDER BY sort, outside_id LIMIT ?3) WHERE person IS NOT NULL) AS r"
            )
        };
        self.0.run(sql, &about)?;
        let kept = self.0.run(
            "DELETE FROM import_rows WHERE import_id = ?1 AND part = ?2 AND outside_id IN (
               SELECT outside_id FROM import_rows WHERE import_id = ?1 AND part = ?2
                 AND verdict = 'create' ORDER BY sort, outside_id LIMIT ?3)
               AND (EXISTS (SELECT 1 FROM past_visits AS v WHERE ?2 = 'past_visits'
                   AND v.import_id = ?1 AND v.outside_id = import_rows.outside_id)
                 OR EXISTS (SELECT 1 FROM past_sales AS v WHERE ?2 = 'past_sales'
                   AND v.import_id = ?1 AND v.outside_id = import_rows.outside_id))",
            &about,
        )?;
        // The others of these are first in line now. Their client did not come over.
        let left = u64::from(most).saturating_sub(kept);
        if left == 0 {
            return Ok(kept);
        }
        let lost = self.lose_past(id, part, left)?;
        Ok(kept.saturating_add(lost))
    }

    fn past_visits(&self, person: &Id<Person>, most: u32) -> Result<Vec<PastVisitRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM past_visits WHERE person_id = ? ORDER BY on_day DESC, outside_id LIMIT ?",
            &[person.as_str().into(), i64::from(most).into()],
            |row| {
                Ok(PastVisitRow {
                    day: parsed(row, "on_day")?,
                    service: row.text("service_name")?,
                    instructor: row.maybe_text("instructor_name")?,
                    outcome: chosen(row, "outcome")?,
                })
            },
        )
    }

    fn who_has(&self, email: &Email) -> Result<Vec<Known>, DbFault> {
        self.0.rows(
            "SELECT person_id, given_name, family_name FROM contact_points JOIN people USING (person_id)
             WHERE kind = 'email' AND value = ? AND state IN ('active', 'archived')
             ORDER BY state, person_id",
            &[email.as_str().into()],
            |row| {
                let name = PersonName {
                    given: row.text("given_name")?,
                    family: row.text("family_name")?,
                };
                Ok((parsed(row, "person_id")?, name))
            },
        )
    }

    fn last_with(&self, email: &Email) -> Result<Option<Timestamp>, DbFault> {
        let found = self.0.rows(
            "SELECT created_at FROM contact_points JOIN people USING (person_id)
             WHERE kind = 'email' AND value = ? ORDER BY created_at DESC LIMIT 1",
            &[email.as_str().into()],
            |row| time(row, "created_at"),
        )?;
        Ok(first(found))
    }

    fn is_as_said(&self, id: &Id<Import>, pass: &Id<Pass>) -> Result<bool, DbFault> {
        // The source of the first pass of a membership is its id and `/1`.
        let found = self.0.rows(
            "SELECT 1 AS n FROM entitlements AS e JOIN import_rows AS r ON r.our_id = CASE
                 WHEN e.source = 'import' THEN e.entitlement_id
                 WHEN e.source = 'membership' AND e.source_id LIKE '%/1'
                   THEN substr(e.source_id, 1, length(e.source_id) - 2) END
             WHERE e.entitlement_id = ? AND r.import_id = ? AND r.made = 1 AND (e.source = 'import'
               OR EXISTS (SELECT 1 FROM billing_periods WHERE membership_id = r.our_id AND number = 1))",
            &[pass.as_str().into(), id.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn remove_ours(&self, part: ImportPart, our_id: &str) -> Result<(), DbFault> {
        let statements: &[&'static str] = match part {
            ImportPart::People => &[
                "DELETE FROM past_visits WHERE person_id = ?",
                "DELETE FROM past_sales WHERE person_id = ?",
                "DELETE FROM consents WHERE person_id = ?",
                "DELETE FROM person_tags WHERE person_id = ?",
                "DELETE FROM person_words WHERE person_id = ?",
                "DELETE FROM contact_points WHERE person_id = ?",
                "DELETE FROM people WHERE person_id = ?",
            ],
            ImportPart::GiftCards => &["DELETE FROM gift_cards WHERE gift_card_id = ?"],
            ImportPart::Passes => &["DELETE FROM entitlements WHERE entitlement_id = ?"],
            ImportPart::Memberships => &[
                "DELETE FROM membership_freezes WHERE membership_id = ?",
                "DELETE FROM memberships WHERE membership_id = ?",
            ],
            ImportPart::Bookings | ImportPart::Appointments => &[
                "DELETE FROM entitlement_uses WHERE booking_id = ?",
                "DELETE FROM bookings WHERE booking_id = ?",
            ],
            ImportPart::Credit => &["DELETE FROM credit_moves WHERE move_id = ?"],
            // A class has its own way, and the rest makes nothing of its own.
            ImportPart::Sessions
            | ImportPart::PastVisits
            | ImportPart::PastSales
            | ImportPart::SavedCards => &[],
        };
        self.each(statements, our_id)
    }

    fn remove_named(&self, kind: NameKind, our_id: &str) -> Result<(), DbFault> {
        let statements: &[&'static str] = match kind {
            NameKind::Service => &["DELETE FROM services WHERE service_id = ?"],
            NameKind::Pass | NameKind::Membership => &[
                "DELETE FROM product_coverage WHERE product_id = ?",
                "DELETE FROM products WHERE product_id = ?",
            ],
            NameKind::Staff | NameKind::Room | NameKind::Appointment => &[],
        };
        self.each(statements, our_id)
    }

    fn memberships(
        &self,
        id: &Id<Import>,
        after: Option<&Id<Membership>>,
        most: u32,
    ) -> Result<Vec<StagedRow>, DbFault> {
        self.0.rows(
            "SELECT r.* FROM import_rows AS r JOIN memberships ON membership_id = r.our_id
             WHERE r.import_id = ? AND r.part = 'memberships' AND r.our_id > ?
             ORDER BY r.our_id LIMIT ?",
            &[
                id.as_str().into(),
                after.map_or("", Id::as_str).into(),
                i64::from(most).into(),
            ],
            staged,
        )
    }

    fn without_card(&self, id: &Id<Import>, most: u32) -> Result<Vec<Id<Person>>, DbFault> {
        self.0.rows(
            "SELECT DISTINCT payer_id FROM import_rows CROSS JOIN memberships AS m ON membership_id = our_id
             WHERE import_id = ? AND part = 'memberships' AND m.state IN ('active', 'frozen', 'past_due')
               AND NOT EXISTS (SELECT 1 FROM payment_methods AS c WHERE c.person_id = payer_id
                 AND c.merchant_id = m.merchant_id AND c.state = 'usable')
             ORDER BY payer_id LIMIT ?",
            &[id.as_str().into(), i64::from(most).into()],
            |row| parsed(row, "payer_id"),
        )
    }

    fn clear_membership(&self, membership: &Id<Membership>) -> Result<(), DbFault> {
        self.each(
            &[
                "DELETE FROM entitlement_uses WHERE entitlement_id IN (SELECT entitlement_id
                   FROM entitlements WHERE source = 'membership' AND source_id LIKE ? || '/%')",
                "DELETE FROM entitlements WHERE source = 'membership' AND source_id LIKE ? || '/%'",
                "DELETE FROM billing_periods WHERE membership_id = ?",
                "DELETE FROM membership_freezes WHERE membership_id = ?",
            ],
            membership.as_str(),
        )
    }

    fn clear_uses(&self, id: &Id<Import>) -> Result<(), DbFault> {
        self.each(
            &[
                "DELETE FROM entitlement_uses WHERE booking_id IN (SELECT our_id FROM import_rows
                   WHERE import_id = ? AND part IN ('bookings', 'appointments')
                     AND ours_since IS NULL)
                 AND NOT EXISTS (SELECT 1 FROM entitlements AS e
                   JOIN merchant_lines USING (merchant_id)
                   WHERE e.entitlement_id = entitlement_uses.entitlement_id
                     AND NOT EXISTS (SELECT 1 FROM followed WHERE our_id = iif(
                       e.source = 'membership',
                       substr(e.source_id, 1, instr(e.source_id, '/') - 1), e.entitlement_id))
                     AND (SELECT state FROM bookings AS b
                       WHERE b.booking_id = entitlement_uses.booking_id) <> 'cancelled')",
                "DELETE FROM entitlement_uses WHERE assumed = 1 AND booking_id IS NULL
                   AND entitlement_id IN (SELECT our_id FROM import_rows
                     WHERE import_id = ? AND part = 'passes' AND ours_since IS NULL)",
                "UPDATE entitlements SET
                   uses_granted = nullif(json_extract(applied_json, '$.visits_left'), 'unlimited'),
                   value_cents = coalesce(json_extract(applied_json, '$.value_left'), 0)
                 FROM import_rows AS r
                 WHERE r.import_id = ? AND r.part = 'passes' AND r.our_id = entitlement_id
                   AND r.ours_since IS NULL",
            ],
            id.as_str(),
        )
    }

    fn to_pay(
        &self,
        id: &Id<Import>,
        after: Option<&str>,
        most: u32,
    ) -> Result<Vec<StagedRow>, DbFault> {
        self.0.rows(
            "SELECT part, outside_id, who, record_json, troubles_json, verdict, our_id, made,
               applied_json, ours_since, place AS sort
             FROM (SELECT r.*, printf('%015d %s', s.starts_at, b.booking_id) AS place
               FROM import_rows AS r JOIN bookings AS b ON b.booking_id = r.our_id
                 JOIN sessions AS s USING (session_id)
               WHERE r.import_id = ? AND r.part IN ('bookings', 'appointments')
                 AND b.state = 'booked' AND r.ours_since IS NULL
                 AND NOT EXISTS (SELECT 1 FROM entitlement_uses AS u WHERE u.booking_id = b.booking_id))
             WHERE place > ? ORDER BY place LIMIT ?",
            &[
                id.as_str().into(),
                after.unwrap_or_default().into(),
                i64::from(most).into(),
            ],
            staged,
        )
    }

    fn add_to_pass(&self, pass: &str, uses: i64, value: Cents) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE entitlements SET uses_granted = uses_granted + ?, value_cents = value_cents + ?
             WHERE entitlement_id = ?",
            &[uses.into(), value.get().into(), pass.into()],
        )?;
        Ok(())
    }

    fn take_over(&self, id: &Id<Import>, what: &Taken<'_>, now: Timestamp) -> Result<(), DbFault> {
        let (services, products) = (as_json(&what.services)?, as_json(&what.products)?);
        let is_rest = i64::from(what.line == Business::Classes);
        let of_sessions: [SqlValue; 4] = [id.as_str().into(), at(now), services, is_rest.into()];
        self.0.run(
            "UPDATE import_rows SET ours_since = ?2
             WHERE import_id = ?1 AND part = 'sessions' AND ours_since IS NULL AND our_id IN (
               SELECT session_id FROM sessions
               WHERE (service_id IN (SELECT value FROM json_each(?3))) <> ?4)",
            &of_sessions,
        )?;
        self.0.run(
            "UPDATE import_rows SET ours_since = ?2
             WHERE import_id = ?1 AND part IN ('bookings', 'appointments') AND ours_since IS NULL
               AND our_id IN (SELECT booking_id FROM bookings JOIN sessions USING (session_id)
                 WHERE (service_id IN (SELECT value FROM json_each(?3))) <> ?4)",
            &of_sessions,
        )?;
        self.0.run(
            "UPDATE import_rows SET ours_since = ?2
             WHERE import_id = ?1 AND part = 'passes' AND ours_since IS NULL AND our_id IN (
               SELECT entitlement_id FROM entitlements
               WHERE (product_id IN (SELECT value FROM json_each(?3))) <> ?4)",
            &[id.as_str().into(), at(now), products, is_rest.into()],
        )?;
        if what.line == Business::Classes {
            self.0.run(
                "UPDATE import_rows SET ours_since = ?2
                 WHERE import_id = ?1 AND part IN ('memberships', 'credit', 'gift_cards')
                   AND ours_since IS NULL AND our_id IS NOT NULL",
                &[id.as_str().into(), at(now)],
            )?;
        }
        Ok(())
    }

    fn take_over_rest(&self, id: &Id<Import>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE import_rows SET ours_since = ?2
             WHERE import_id = ?1 AND ours_since IS NULL AND our_id IS NOT NULL
               AND part IN ('passes', 'memberships', 'credit', 'gift_cards', 'sessions', 'bookings',
                 'appointments')",
            &[id.as_str().into(), at(now)],
        )?;
        self.0.run(
            "DELETE FROM split_passes WHERE import_id = ?",
            &[id.as_str().into()],
        )?;
        Ok(())
    }

    fn across(&self, id: &Id<Import>) -> Result<Vec<Across>, DbFault> {
        self.0.rows(
            "SELECT u.booking_id, u.entitlement_id FROM import_rows AS r
               JOIN entitlement_uses AS u ON u.booking_id = r.our_id
               JOIN entitlements AS e USING (entitlement_id)
             WHERE r.import_id = ? AND r.part IN ('bookings', 'appointments')
               AND r.ours_since IS NOT NULL
               AND EXISTS (SELECT 1 FROM followed WHERE our_id = iif(e.source = 'membership',
                 substr(e.source_id, 1, instr(e.source_id, '/') - 1), e.entitlement_id))
             GROUP BY u.booking_id, u.entitlement_id HAVING sum(u.uses) > 0
             ORDER BY u.booking_id",
            &[id.as_str().into()],
            |row| {
                Ok(Across {
                    booking: parsed(row, "booking_id")?,
                    pass: parsed(row, "entitlement_id")?,
                })
            },
        )
    }

    fn split_off(
        &self,
        id: &Id<Import>,
        what: &Across,
        new: &Id<Pass>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        let (booking, pass) = (what.booking.as_str(), what.pass.as_str());
        // Where the visit is off there already, it was put back to take it for this booking.
        let is_put_back = self.is_as_said(id, &what.pass)?;
        self.0.run(
            "INSERT INTO entitlements (entitlement_id, person_id, product_id, merchant_id, source,
               source_id, uses_granted, value_cents, starts_on, expires_on, state, created_at)
             SELECT ?1, person_id, product_id, merchant_id, 'import',
               CASE WHEN uses_granted IS NULL THEN 'split/unlimited/' || ?3
                 ELSE 'split/' || ?3 END,
               (SELECT sum(uses) FROM entitlement_uses WHERE entitlement_id = ?2 AND booking_id = ?3),
               (SELECT sum(value_cents) FROM entitlement_uses
                WHERE entitlement_id = ?2 AND booking_id = ?3),
               starts_on, expires_on, state, ?4
             FROM entitlements WHERE entitlement_id = ?2",
            &[new.as_str().into(), pass.into(), booking.into(), at(now)],
        )?;
        self.0.run(
            "UPDATE entitlement_uses SET entitlement_id = ? WHERE entitlement_id = ? AND booking_id = ?",
            &[new.as_str().into(), pass.into(), booking.into()],
        )?;
        self.0.run(
            "INSERT INTO split_passes (entitlement_id, import_id, part, outside_id, on_day, ends_at)
             SELECT ?1, r.import_id, r.part, r.outside_id, s.local_on, s.ends_at
             FROM entitlements AS e JOIN import_rows AS r ON r.our_id = iif(e.source = 'membership',
                 substr(e.source_id, 1, instr(e.source_id, '/') - 1), e.entitlement_id)
               JOIN bookings AS b ON b.booking_id = ?3 JOIN sessions AS s USING (session_id)
             WHERE e.entitlement_id = ?2 AND r.import_id = ?4
               AND r.part IN ('passes', 'memberships')",
            &[
                new.as_str().into(),
                pass.into(),
                booking.into(),
                id.as_str().into(),
            ],
        )?;
        self.0.run(
            "UPDATE entitlements SET uses_granted = entitlements.uses_granted - new.uses_granted,
               value_cents = entitlements.value_cents - new.value_cents
             FROM entitlements AS new
             WHERE entitlements.entitlement_id = ? AND new.entitlement_id = ? AND ?
               AND (SELECT future_uses FROM imports WHERE import_id = ?) = 'already_taken'",
            &[
                pass.into(),
                new.as_str().into(),
                i64::from(is_put_back).into(),
                id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn hold_back(&self, id: &Id<Import>, now: Timestamp) -> Result<(), DbFault> {
        // Each has one line at most, so its id comes from the pass that was split off. The other
        // one is made anew when its row changes, so it is found by that. How many visits a member
        // has left is said for this period only, so the next one has none taken off yet.
        self.0.run(
            "INSERT OR IGNORE INTO entitlement_uses
               (use_id, entitlement_id, uses, reason, assumed, value_cents, at)
             SELECT 'use_' || substr(x.entitlement_id, 5), e.entitlement_id, own.uses_granted,
               'adjustment', 1, own.value_cents, ?2
             FROM split_passes AS x JOIN entitlements AS own USING (entitlement_id)
               JOIN imports AS i USING (import_id)
               JOIN import_rows AS r ON r.import_id = x.import_id AND r.part = x.part
                 AND r.outside_id = x.outside_id
               JOIN entitlements AS e ON (r.part = 'passes' AND e.entitlement_id = r.our_id)
                 OR (r.part = 'memberships' AND e.source = 'membership'
                   AND e.source_id IN (r.our_id || '/1', r.our_id || '/2')
                   AND x.on_day BETWEEN e.starts_on AND e.expires_on)
             WHERE x.import_id = ?1 AND x.ends_at > ?2 AND r.ours_since IS NULL
               AND (i.future_uses = 'not_yet'
                 OR (r.part = 'memberships' AND e.source_id = r.our_id || '/2'))",
            &[id.as_str().into(), at(now)],
        )?;
        Ok(())
    }

    fn end_past_uses(&self, id: &Id<Import>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT OR IGNORE INTO earned_uses (use_id, at)
             SELECT use_id, ?2 FROM import_rows JOIN bookings ON booking_id = our_id
               JOIN sessions USING (session_id) JOIN entitlement_uses USING (booking_id)
             WHERE import_id = ?1 AND part IN ('bookings', 'appointments') AND ends_at <= ?2
               AND ours_since = ?2",
            &[id.as_str().into(), at(now)],
        )?;
        // What was held back is in the pass that was split off.
        self.0.run(
            "INSERT OR IGNORE INTO earned_uses (use_id, at)
             SELECT use_id, ?2 FROM import_rows JOIN entitlement_uses ON entitlement_id = our_id
             WHERE import_id = ?1 AND part = 'passes' AND ours_since = ?2 AND assumed = 1
               AND booking_id IS NULL",
            &[id.as_str().into(), at(now)],
        )?;
        Ok(())
    }

    fn release_bills(&self, id: &Id<Import>) -> Result<u64, DbFault> {
        self.0.run(
            "UPDATE memberships SET billing_hold = NULL, version = version + 1
             WHERE billing_hold = 'staff' AND membership_id IN (SELECT our_id FROM import_rows
               WHERE import_id = ? AND part = 'memberships'
                 AND coalesce(json_extract(record_json, '$.membership_state'), 'active')
                   <> 'past_due')",
            &[id.as_str().into()],
        )
    }

    fn forget(&self, id: &Id<Import>, most: u32) -> Result<u64, DbFault> {
        self.0.run(
            "UPDATE import_rows AS r SET record_json = '{}', applied_json = NULL, other_name = NULL,
               who = NULL, sort = '' FROM (SELECT part, outside_id FROM import_rows
                 WHERE import_id = ?1 AND record_json <> '{}' LIMIT ?2) AS some
             WHERE r.import_id = ?1 AND r.part = some.part AND r.outside_id = some.outside_id",
            &[id.as_str().into(), i64::from(most).into()],
        )
    }

    fn forget_wholly(&self, id: &Id<Import>, most: u32) -> Result<u64, DbFault> {
        let dropped = self.0.run(
            "DELETE FROM import_rows WHERE import_id = ?1
               AND part = (SELECT part FROM import_rows WHERE import_id = ?1 LIMIT 1)
               AND outside_id IN (SELECT outside_id FROM import_rows WHERE import_id = ?1
                 AND part = (SELECT part FROM import_rows WHERE import_id = ?1 LIMIT 1) LIMIT ?2)",
            &[id.as_str().into(), i64::from(most).into()],
        )?;
        if dropped == 0 {
            let sql = "DELETE FROM import_names WHERE import_id = ?";
            self.0.run(sql, &[id.as_str().into()])?;
        }
        Ok(dropped)
    }
}

#[cfg(test)]
mod tests {
    use openmind_ports::database::{Database as _, Sql as _, SqlValue};
    use openmind_testkit::sqlite::Sqlite;

    use super::{LOST_BOOKINGS, WAITING, WAITING_APART};
    use crate::migrations::{ALL, migrate};

    fn plan(database: &Sqlite, sql: &'static str, values: &[SqlValue]) -> String {
        let asks = Box::leak(format!("EXPLAIN QUERY PLAN {sql}").into_boxed_str());
        let steps = database
            .look(|tx| tx.rows(asks, values, |row| row.text("detail")))
            .unwrap();
        steps.join(" | ")
    }

    #[test]
    fn waiting_and_lost_bookings_are_found_by_their_indexes() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, jiff::Timestamp::UNIX_EPOCH).unwrap();
        let waiting = plan(&database, WAITING, &["m".into(), "bookings".into()]);
        assert!(waiting.contains("import_rows_verdict"), "{}", waiting);
        let lost = plan(&database, LOST_BOOKINGS, &["m".into()]);
        assert!(lost.contains("import_rows_verdict"), "{}", lost);
        let apart = plan(
            &database,
            WAITING_APART,
            &["m".into(), "bookings".into(), 2_i64.into()],
        );
        assert!(apart.contains("import_rows_verdict"), "{}", apart);
    }
}
