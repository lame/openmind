//! The computers at the front desk that a studio trusts, the PINs of whoever works there, and who
//! stands at one now.

use jiff::Timestamp;
use openmind_core::desk_computer::{COMPUTER_LASTS, UNUSED_FOR};
use openmind_core::id::{AuthSession, DeskComputer, Id, Person, Studio};
use openmind_core::password::PasswordHash;
use openmind_core::sign_in::{Client, Proof};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::desk_computers::{
    ComputerRow, DeskComputerRepo, EndedTurn, NewComputer, NewTurn, PinRow, TurnRow,
};
use openmind_ports::repos::sign_in::SessionRow;

use super::SqlRepos;
use crate::columns::{at, chosen, first, maybe_at, maybe_time, number, parsed, time, word};

/// A computer `c` that still counts, by the two moments of [`since`].
macro_rules! counts {
    ($unused:literal, $added:literal) => {
        concat!(
            "c.ended_at IS NULL AND c.used_at > ",
            $unused,
            " AND c.added_at > ",
            $added
        )
    };
}

/// A turn `t` at `c` that goes on at the moment `$now`.
macro_rules! goes_on {
    ($now:literal) => {
        concat!(
            "t.ended_at IS NULL AND t.ends_at > ",
            $now,
            " AND t.used_at + c.lock_minutes * 60000 > ",
            $now
        )
    };
}

macro_rules! computers {
    ($which:literal) => {
        concat!(
            "SELECT desk_computer_id, studio_id, name, lock_minutes, added_at, used_at,
               wrong_since, wrong_tries, shut_at,
               (SELECT p.given_name FROM desk_turns AS t JOIN people AS p USING (person_id)
                WHERE t.desk_computer_id = c.desk_computer_id AND ",
            goes_on!("?1"),
            " LIMIT 1) AS at_it
             FROM desk_computers AS c WHERE ",
            counts!("?2", "?3"),
            " AND ",
            $which
        )
    };
}

macro_rules! turns {
    ($which:literal) => {
        concat!(
            "SELECT t.auth_session_id, t.person_id, t.by_pin, t.proof, t.started_at,
               t.used_at AS touched_at, t.full_until, t.strong_until, c.studio_id, c.name,
               c.lock_minutes
             FROM desk_turns AS t JOIN desk_computers AS c USING (desk_computer_id)
               JOIN people AS p USING (person_id)
             WHERE p.state = 'active' AND ",
            goes_on!("?1"),
            " AND ",
            counts!("?2", "?3"),
            " AND ",
            $which
        )
    };
}

/// Now, and the moments since which a computer has to be used, and has to be there.
fn since(now: Timestamp) -> [SqlValue; 3] {
    let back = |time| at(now.saturating_sub(time).unwrap_or(Timestamp::MIN));
    [at(now), back(UNUSED_FOR), back(COMPUTER_LASTS)]
}

fn ended_before(now: Timestamp) -> SqlValue {
    at(now.saturating_sub(UNUSED_FOR).unwrap_or(Timestamp::MIN))
}

fn computer(row: &dyn Row) -> Result<ComputerRow, DbFault> {
    Ok(ComputerRow {
        id: parsed(row, "desk_computer_id")?,
        studio: parsed(row, "studio_id")?,
        name: row.text("name")?,
        lock_minutes: number(row, "lock_minutes")?,
        added_at: time(row, "added_at")?,
        used_at: time(row, "used_at")?,
        wrong: (time(row, "wrong_since")?, number(row, "wrong_tries")?),
        shut_at: maybe_time(row, "shut_at")?,
        at_it: row.maybe_text("at_it")?,
    })
}

fn turn(row: &dyn Row) -> Result<TurnRow, DbFault> {
    Ok(TurnRow {
        session: SessionRow {
            id: parsed(row, "auth_session_id")?,
            person: parsed(row, "person_id")?,
            client: Client::Web,
            proof: chosen(row, "proof")?,
            strong_until: Some(time(row, "strong_until")?),
            created_at: time(row, "started_at")?,
            last_seen_at: time(row, "touched_at")?,
        },
        by_pin: row.int("by_pin")? == 1,
        full_until: time(row, "full_until")?,
        studio: parsed(row, "studio_id")?,
        computer_name: row.text("name")?,
        lock_minutes: number(row, "lock_minutes")?,
    })
}

impl<S: Sql> SqlRepos<'_, S> {
    fn one_turn(
        &self,
        sql: &'static str,
        which: &str,
        now: Timestamp,
    ) -> Result<Option<TurnRow>, DbFault> {
        let [now, unused, added] = since(now);
        let values = [now, unused, added, which.into()];
        Ok(first(self.0.rows(sql, &values, turn)?))
    }

    /// Where someone stands now, among their other sign-ins.
    pub(super) fn turns_of(
        &self,
        person: &Id<Person>,
        now: Timestamp,
    ) -> Result<Vec<SessionRow>, DbFault> {
        let [now, unused, added] = since(now);
        let values = [now, unused, added, person.as_str().into()];
        let rows = self.0.rows(turns!("t.person_id = ?4"), &values, turn)?;
        Ok(rows.into_iter().map(|row| row.session).collect())
    }

    /// Ends the turns of someone but one, as their other sign-ins end.
    pub(super) fn end_other_turns(
        &self,
        person: &Id<Person>,
        keep: Option<&Id<AuthSession>>,
        now: Timestamp,
    ) -> Result<Vec<Id<AuthSession>>, DbFault> {
        self.0.rows(
            "UPDATE desk_turns SET ended_at = ?
             WHERE person_id = ? AND ended_at IS NULL AND auth_session_id IS DISTINCT FROM ?
               AND ends_at > ?
             RETURNING auth_session_id",
            &[
                at(now),
                person.as_str().into(),
                keep.map(Id::as_str).into(),
                at(now),
            ],
            |row| parsed(row, "auth_session_id"),
        )
    }

    pub(super) fn end_turn(
        &self,
        person: &Id<Person>,
        id: &Id<AuthSession>,
        now: Timestamp,
    ) -> Result<u64, DbFault> {
        self.0.run(
            "UPDATE desk_turns SET ended_at = ?
             WHERE auth_session_id = ? AND person_id = ? AND ended_at IS NULL",
            &[at(now), id.as_str().into(), person.as_str().into()],
        )
    }

    /// A second factor at the desk. One that opens more for longer already stays as it is.
    pub(super) fn strengthen_turn(
        &self,
        id: &Id<AuthSession>,
        proof: Proof,
        until: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE desk_turns SET proof = ?1, strong_until = ?2,
               full_until = CASE WHEN full_until > ?2 THEN full_until ELSE ?2 END
             WHERE auth_session_id = ?3",
            &[word(&proof)?, at(until), id.as_str().into()],
        )?;
        Ok(())
    }
}

impl<S: Sql> DeskComputerRepo for SqlRepos<'_, S> {
    fn add_computer(&self, new: &NewComputer, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO desk_computers (desk_computer_id, studio_id, name, secret_hash,
               lock_minutes, added_by, added_at, used_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            &[
                new.id.as_str().into(),
                new.studio.as_str().into(),
                new.name.as_str().into(),
                new.secret_hash.as_str().into(),
                i64::from(new.lock_minutes).into(),
                new.added_by.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn computer_of(&self, hash: &str, now: Timestamp) -> Result<Option<ComputerRow>, DbFault> {
        let [now, unused, added] = since(now);
        let values = [now, unused, added, hash.into()];
        let sql = computers!("c.secret_hash = ?4");
        Ok(first(self.0.rows(sql, &values, computer)?))
    }

    fn computers(&self, studio: &Id<Studio>, now: Timestamp) -> Result<Vec<ComputerRow>, DbFault> {
        let [now, unused, added] = since(now);
        let values = [now, unused, added, studio.as_str().into()];
        let sql = computers!("c.studio_id = ?4 ORDER BY c.added_at, c.desk_computer_id LIMIT 200");
        self.0.rows(sql, &values, computer)
    }

    fn change_computer(
        &self,
        id: &Id<DeskComputer>,
        name: &str,
        lock_minutes: u32,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE desk_computers SET name = ?, lock_minutes = ? WHERE desk_computer_id = ?",
            &[
                name.into(),
                i64::from(lock_minutes).into(),
                id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn count_wrong(
        &self,
        id: &Id<DeskComputer>,
        since: Timestamp,
        wrong: u32,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE desk_computers SET wrong_since = ?, wrong_tries = ? WHERE desk_computer_id = ?",
            &[at(since), i64::from(wrong).into(), id.as_str().into()],
        )?;
        Ok(())
    }

    fn shut(&self, id: &Id<DeskComputer>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE desk_computers SET shut_at = ? WHERE desk_computer_id = ?",
            &[at(now), id.as_str().into()],
        )?;
        Ok(())
    }

    fn open(&self, id: &Id<DeskComputer>) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE desk_computers SET shut_at = NULL, wrong_tries = 0 WHERE desk_computer_id = ?",
            &[id.as_str().into()],
        )?;
        Ok(())
    }

    fn end_computer(&self, id: &Id<DeskComputer>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE desk_computers SET ended_at = ? WHERE desk_computer_id = ? AND ended_at IS NULL",
            &[at(now), id.as_str().into()],
        )?;
        Ok(())
    }

    fn pin(&self, person: &Id<Person>) -> Result<Option<PinRow>, DbFault> {
        let found = self.0.rows(
            "SELECT pin_hash, set_at, wrong_tries, waits_until FROM desk_pins WHERE person_id = ?",
            &[person.as_str().into()],
            |row| {
                Ok(PinRow {
                    hash: PasswordHash::stored(row.text("pin_hash")?),
                    set_at: time(row, "set_at")?,
                    wrong: number(row, "wrong_tries")?,
                    waits_until: maybe_time(row, "waits_until")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn with_pin(&self) -> Result<Vec<Id<Person>>, DbFault> {
        let sql = "SELECT person_id FROM desk_pins";
        self.0.rows(sql, &[], |row| parsed(row, "person_id"))
    }

    fn set_pin(
        &self,
        person: &Id<Person>,
        hash: &PasswordHash,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO desk_pins (person_id, pin_hash, set_at) VALUES (?, ?, ?)
             ON CONFLICT (person_id) DO UPDATE SET pin_hash = excluded.pin_hash,
               set_at = excluded.set_at, wrong_tries = 0, waits_until = NULL",
            &[person.as_str().into(), hash.as_str().into(), at(now)],
        )?;
        Ok(())
    }

    fn remove_pin(&self, person: &Id<Person>) -> Result<(), DbFault> {
        let sql = "DELETE FROM desk_pins WHERE person_id = ?";
        self.0.run(sql, &[person.as_str().into()])?;
        Ok(())
    }

    fn end_turns_by_pin(
        &self,
        person: &Id<Person>,
        keep: Option<&Id<AuthSession>>,
        now: Timestamp,
    ) -> Result<Vec<Id<AuthSession>>, DbFault> {
        self.0.rows(
            "UPDATE desk_turns SET ended_at = ?1
             WHERE person_id = ?2 AND by_pin = 1 AND ended_at IS NULL AND ends_at > ?1
               AND auth_session_id IS DISTINCT FROM ?3
             RETURNING auth_session_id",
            &[at(now), person.as_str().into(), keep.map(Id::as_str).into()],
            |row| parsed(row, "auth_session_id"),
        )
    }

    fn note_tries(
        &self,
        person: &Id<Person>,
        wrong: u32,
        waits_until: Option<Timestamp>,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE desk_pins SET wrong_tries = ?, waits_until = ? WHERE person_id = ?",
            &[
                i64::from(wrong).into(),
                maybe_at(waits_until),
                person.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn add_turn(&self, new: &NewTurn, now: Timestamp) -> Result<(), DbFault> {
        // One that is long over tells nobody anything any more.
        let old = ended_before(now);
        self.0.run(
            "DELETE FROM desk_turns WHERE desk_computer_id = ? AND ends_at < ?",
            &[new.computer.as_str().into(), old],
        )?;
        self.0.run(
            "INSERT INTO desk_turns (auth_session_id, desk_computer_id, person_id, token_hash,
               by_pin, proof, started_at, used_at, full_until, strong_until, ends_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9, ?10)",
            &[
                new.id.as_str().into(),
                new.computer.as_str().into(),
                new.person.as_str().into(),
                new.token_hash.as_str().into(),
                i64::from(new.proof == Proof::DeskPin).into(),
                word(&new.proof)?,
                at(now),
                at(new.full_until),
                at(new.strong_until),
                at(new.ends_at),
            ],
        )?;
        self.0.run(
            "UPDATE desk_computers SET used_at = ? WHERE desk_computer_id = ?",
            &[at(now), new.computer.as_str().into()],
        )?;
        Ok(())
    }

    fn turn(&self, token_hash: &str, now: Timestamp) -> Result<Option<TurnRow>, DbFault> {
        self.one_turn(turns!("t.token_hash = ?4"), token_hash, now)
    }

    fn turn_named(&self, id: &Id<AuthSession>, now: Timestamp) -> Result<Option<TurnRow>, DbFault> {
        self.one_turn(turns!("t.auth_session_id = ?4"), id.as_str(), now)
    }

    fn touched(&self, id: &Id<AuthSession>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE desk_turns SET used_at = ? WHERE auth_session_id = ?",
            &[at(now), id.as_str().into()],
        )?;
        Ok(())
    }

    fn end_turns_at(
        &self,
        computer: &Id<DeskComputer>,
        now: Timestamp,
    ) -> Result<Vec<EndedTurn>, DbFault> {
        self.0.rows(
            "UPDATE desk_turns SET ended_at = ?1
             WHERE desk_computer_id = ?2 AND ended_at IS NULL AND ends_at > ?1
             RETURNING person_id, auth_session_id",
            &[at(now), computer.as_str().into()],
            |row| Ok((parsed(row, "person_id")?, parsed(row, "auth_session_id")?)),
        )
    }
}
