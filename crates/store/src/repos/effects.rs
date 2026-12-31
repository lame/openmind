//! What waits to be done in the outside world.

use jiff::Timestamp;
use openmind_core::id::{EffectRow, Id};
use openmind_ports::database::{DbFault, Sql, SqlValue};
use openmind_ports::effects::{
    APP_LANE, ClaimedEffect, EffectRepo, EffectResult, Lanes, NewEffect,
};
use openmind_ports::service::ServiceFault;

use super::SqlRepos;
use crate::columns::{at, first, json, maybe_time, number, parsed, time};

fn fault_json(fault: &ServiceFault) -> SqlValue {
    let text = serde_json::json!({ "v": 1, "fault": fault.to_string() }).to_string();
    SqlValue::Text(text)
}

impl<S: Sql> EffectRepo for SqlRepos<'_, S> {
    fn add(&self, new: &NewEffect, now: Timestamp) -> Result<(), DbFault> {
        let effect = serde_json::to_string(&new.effect).map_err(|_| DbFault::TooLarge)?;
        self.0.run(
            "INSERT INTO effects
             (effect_id, kind, effect_json, merchant_id, class, once_key, repeat, lane, state,
              run_after, give_up_at, created_at)
             VALUES (?, ?, ?, ?, 'background', ?, 'safe', ?, 'waiting', ?, ?, ?)
             ON CONFLICT (once_key) DO NOTHING",
            &[
                new.id.as_str().into(),
                new.effect.kind().into(),
                effect.as_str().into(),
                new.merchant.as_ref().map(Id::as_str).into(),
                new.once_key.as_str().into(),
                new.lane.as_str().into(),
                at(new.run_after),
                at(new.give_up_at),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn claim_due(
        &self,
        now: Timestamp,
        lease_until: Timestamp,
        at_most: u8,
        lanes: Lanes,
    ) -> Result<Vec<ClaimedEffect>, DbFault> {
        let shut = self.0.rows(
            "SELECT EXISTS (SELECT 1 FROM moves
               WHERE (side = 'old' AND state IN ('stopping','stopped','moved')) OR side = 'new')
             AS shut",
            &[],
            |row| Ok(row.int("shut")? == 1),
        )?;
        if first(shut).unwrap_or_default() {
            return Ok(Vec::new());
        }
        // Ids sort by time, so the smallest id of a lane is its oldest effect. In a lane one goes
        // before the other and never both: what runs, then what was tried, then what is due, and the
        // oldest first.
        let due = self.0.rows(
            "SELECT effect_id, effect_json, attempt + 1 AS attempt, give_up_at FROM effects AS mine
             WHERE ((state = 'waiting' AND run_after <= ?1)
                 OR (state = 'running' AND lease_until <= ?1))
               AND (substr(lane, 1, length(?3)) = ?3) = ?4
               AND (merchant_id IS NULL OR EXISTS (
                 SELECT 1 FROM merchants AS m WHERE m.merchant_id = mine.merchant_id AND m.state = 'live'))
               AND NOT EXISTS (
                 SELECT 1 FROM effects AS other
                 WHERE other.lane = mine.lane AND other.effect_id <> mine.effect_id
                   -- One that waits for its merchant holds up nobody else.
                   AND (other.state <> 'waiting' OR other.merchant_id IS NULL OR EXISTS (
                     SELECT 1 FROM merchants AS m
                     WHERE m.merchant_id = other.merchant_id AND m.state = 'live'))
                   AND (other.state IN ('running', 'uncertain')
                     OR (mine.state = 'waiting' AND other.state = 'waiting' AND (
                       (other.attempt > 0
                         AND (mine.attempt = 0 OR other.effect_id < mine.effect_id))
                       OR (mine.attempt = 0 AND other.run_after <= ?1
                         AND other.effect_id < mine.effect_id)))))
             -- A text goes beside an email, so it lets everything else go first.
             ORDER BY kind = 'SendText', run_after, effect_id LIMIT ?2",
            &[
                at(now),
                i64::from(at_most).into(),
                APP_LANE.into(),
                i64::from(lanes == Lanes::Apps).into(),
            ],
            |row| {
                Ok(ClaimedEffect {
                    id: parsed(row, "effect_id")?,
                    effect: json(row, "effect_json")?,
                    attempt: number(row, "attempt")?,
                    give_up_at: time(row, "give_up_at")?,
                })
            },
        )?;
        for effect in &due {
            self.0.run(
                "UPDATE effects SET state = 'running', attempt = attempt + 1, lease_until = ?
                 WHERE effect_id = ?",
                &[at(lease_until), effect.id.as_str().into()],
            )?;
        }
        Ok(due)
    }

    fn settle(&self, id: &Id<EffectRow>, result: &EffectResult) -> Result<(), DbFault> {
        let (state, run_after, fault) = match result {
            EffectResult::Done => ("done", None, SqlValue::Null),
            EffectResult::Dropped => ("dropped", None, SqlValue::Null),
            EffectResult::TryAgain { at, fault } => ("waiting", Some(*at), fault_json(fault)),
            EffectResult::NeedsPerson(fault) => ("needs_person", None, fault_json(fault)),
            EffectResult::Failed(fault) => ("failed", None, fault_json(fault)),
        };
        self.0.run(
            "UPDATE effects SET state = ?, run_after = coalesce(?, run_after), fault_json = ?,
               lease_until = NULL
             WHERE effect_id = ? AND state = 'running'",
            &[
                state.into(),
                run_after.map(Timestamp::as_millisecond).into(),
                fault,
                id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn has_begun(&self, once_key: &str) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT EXISTS (SELECT 1 FROM effects
               WHERE once_key = ? AND state <> 'waiting') AS begun",
            &[once_key.into()],
            |row| Ok(row.int("begun")? == 1),
        )?;
        Ok(first(found).unwrap_or_default())
    }

    fn is_busy(&self, lane: &str) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT EXISTS (SELECT 1 FROM effects
               WHERE lane = ? AND state IN ('waiting', 'running', 'uncertain')) AS busy",
            &[lane.into()],
            |row| Ok(row.int("busy")? == 1),
        )?;
        Ok(first(found).unwrap_or_default())
    }

    fn hurry_lane(&self, lane: &str, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE effects SET run_after = ?2
             WHERE lane = ?1 AND state = 'waiting' AND run_after > ?2",
            &[lane.into(), at(now)],
        )?;
        Ok(())
    }

    fn next_due(&self) -> Result<Option<Timestamp>, DbFault> {
        let found = self.0.rows(
            "SELECT min(CASE effects.state WHEN 'waiting' THEN run_after ELSE lease_until END) AS due
             FROM effects LEFT JOIN merchants USING (merchant_id)
             WHERE effects.state IN ('waiting', 'running')
               AND (merchant_id IS NULL OR merchants.state = 'live')",
            &[],
            |row| maybe_time(row, "due"),
        )?;
        Ok(first(found).flatten())
    }

    fn how_many_run(&self, now: Timestamp) -> Result<u64, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM effects WHERE state = 'running' AND lease_until > ?",
            &[at(now)],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or_default())
    }
}
