//! Changes to flags that wait, and addresses that turn one on or off.

use jiff::Timestamp;
use openmind_contract::flags::{FlagPlanInfo, FlagPlanState, FlagTriggerInfo};
use openmind_core::id::{FlagPlan, FlagTrigger, Id, Person};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::flag_plans::{FlagPlanRepo, PlanRow, TriggerRow};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_parsed, maybe_time, number, parsed, time,
    word,
};

fn plan(row: &dyn Row) -> Result<PlanRow, DbFault> {
    Ok(PlanRow {
        id: parsed(row, "flag_plan_id")?,
        flag: row.text("flag_key")?,
        environment: chosen(row, "environment")?,
        steps: json(row, "steps_json")?,
        variations: json(row, "variations_json")?,
        note: row.text("note")?,
        due_at: maybe_time(row, "due_at")?,
        state: chosen(row, "state")?,
        made_by: parsed(row, "made_by")?,
        made_at: time(row, "made_at")?,
        decided_by: maybe_parsed(row, "decided_by")?,
    })
}

fn info(row: &dyn Row) -> Result<FlagPlanInfo, DbFault> {
    let plan = plan(row)?;
    Ok(FlagPlanInfo {
        flag_plan_id: plan.id,
        key: plan.flag,
        environment: plan.environment,
        steps: plan.steps,
        note: plan.note,
        at: plan.due_at,
        state: plan.state,
        made_by: plan.made_by,
        made_by_name: row.text("made_by_name")?,
        made_at: plan.made_at,
        decided_by_name: row.maybe_text("decided_by_name")?,
        ended_at: maybe_time(row, "ended_at")?,
    })
}

fn trigger(row: &dyn Row) -> Result<TriggerRow, DbFault> {
    Ok(TriggerRow {
        id: parsed(row, "flag_trigger_id")?,
        flag: row.text("flag_key")?,
        environment: chosen(row, "environment")?,
        turns_on: row.int("turns_on")? == 1,
    })
}

fn trigger_info(row: &dyn Row) -> Result<FlagTriggerInfo, DbFault> {
    let trigger = trigger(row)?;
    Ok(FlagTriggerInfo {
        flag_trigger_id: trigger.id,
        key: trigger.flag,
        environment: trigger.environment,
        turns_on: trigger.turns_on,
        made_at: time(row, "made_at")?,
        made_by_name: row.text("made_by_name")?,
        used_at: maybe_time(row, "used_at")?,
        ended_at: maybe_time(row, "ended_at")?,
        uses: number(row, "uses")?,
    })
}

impl<S: Sql> FlagPlanRepo for SqlRepos<'_, S> {
    fn add(&self, plan: &PlanRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO flag_plans (flag_plan_id, flag_key, environment, steps_json,
               variations_json, note, due_at, state, made_by, made_at, decided_by)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                plan.id.as_str().into(),
                plan.flag.as_str().into(),
                word(&plan.environment)?,
                as_json(&plan.steps)?,
                as_json(&plan.variations)?,
                plan.note.as_str().into(),
                maybe_at(plan.due_at),
                word(&plan.state)?,
                plan.made_by.as_str().into(),
                at(plan.made_at),
                plan.decided_by.as_ref().map(Id::as_str).into(),
            ],
        )?;
        Ok(())
    }

    fn plan(&self, id: &Id<FlagPlan>) -> Result<Option<PlanRow>, DbFault> {
        let sql = "SELECT * FROM flag_plans WHERE flag_plan_id = ?";
        Ok(first(self.0.rows(sql, &[id.as_str().into()], plan)?))
    }

    fn waiting(&self) -> Result<u32, DbFault> {
        let sql = "SELECT count(*) AS n FROM flag_plans WHERE state IN ('asked', 'planned')";
        let found = self.0.rows(sql, &[], |row| number(row, "n"))?;
        Ok(first(found).unwrap_or_default())
    }

    fn plans(&self, flag: Option<&str>, others: u32) -> Result<Vec<FlagPlanInfo>, DbFault> {
        self.0.rows(
            "WITH ranked AS (
               SELECT *, state IN ('asked', 'planned') AS waits,
                 row_number() OVER (
                   PARTITION BY state IN ('asked', 'planned') ORDER BY made_at DESC, flag_plan_id DESC
                 ) AS place
               FROM flag_plans WHERE flag_key = coalesce(?, flag_key))
             SELECT r.*, trim(m.given_name || ' ' || m.family_name) AS made_by_name,
               trim(d.given_name || ' ' || d.family_name) AS decided_by_name
             FROM ranked r JOIN people m ON m.person_id = r.made_by
               LEFT JOIN people d ON d.person_id = r.decided_by
             WHERE r.waits OR r.place <= ?
             ORDER BY r.made_at DESC, r.flag_plan_id DESC",
            &[flag.into(), i64::from(others).into()],
            info,
        )
    }

    fn due(&self, now: Timestamp) -> Result<Vec<PlanRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM flag_plans WHERE state = 'planned' AND due_at <= ?
             ORDER BY due_at, made_at, flag_plan_id",
            &[at(now)],
            plan,
        )
    }

    fn next_due(&self) -> Result<Option<Timestamp>, DbFault> {
        let sql = "SELECT min(due_at) AS due_at FROM flag_plans WHERE state = 'planned'";
        let found = self.0.rows(sql, &[], |row| maybe_time(row, "due_at"))?;
        Ok(first(found).flatten())
    }

    fn approve(&self, id: &Id<FlagPlan>, by: &Id<Person>) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE flag_plans SET state = 'planned', decided_by = ? WHERE flag_plan_id = ?",
            &[by.as_str().into(), id.as_str().into()],
        )?;
        Ok(())
    }

    fn end(
        &self,
        id: &Id<FlagPlan>,
        state: FlagPlanState,
        by: Option<&Id<Person>>,
        when: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE flag_plans SET state = ?, decided_by = coalesce(?, decided_by), ended_at = ?
             WHERE flag_plan_id = ?",
            &[
                word(&state)?,
                by.map(Id::as_str).into(),
                at(when),
                id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn add_trigger(
        &self,
        trigger: &TriggerRow,
        token_hash: &str,
        by: &Id<Person>,
        when: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO flag_triggers
               (flag_trigger_id, flag_key, environment, turns_on, token_hash, made_by, made_at, uses)
             VALUES (?, ?, ?, ?, ?, ?, ?, 0)",
            &[
                trigger.id.as_str().into(),
                trigger.flag.as_str().into(),
                word(&trigger.environment)?,
                i64::from(trigger.turns_on).into(),
                token_hash.into(),
                by.as_str().into(),
                at(when),
            ],
        )?;
        Ok(())
    }

    fn trigger(&self, token_hash: &str) -> Result<Option<TriggerRow>, DbFault> {
        let sql = "SELECT * FROM flag_triggers WHERE token_hash = ? AND ended_at IS NULL";
        Ok(first(self.0.rows(sql, &[token_hash.into()], trigger)?))
    }

    fn triggers(&self) -> Result<Vec<FlagTriggerInfo>, DbFault> {
        self.0.rows(
            "SELECT t.*, trim(p.given_name || ' ' || p.family_name) AS made_by_name
             FROM flag_triggers t JOIN people p ON p.person_id = t.made_by
             ORDER BY t.flag_key, t.made_at, t.flag_trigger_id",
            &[],
            trigger_info,
        )
    }

    fn trigger_used(&self, id: &Id<FlagTrigger>, when: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE flag_triggers SET used_at = ?, uses = uses + 1 WHERE flag_trigger_id = ?",
            &[at(when), id.as_str().into()],
        )?;
        Ok(())
    }

    fn end_trigger(&self, id: &Id<FlagTrigger>, when: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE flag_triggers SET ended_at = ? WHERE flag_trigger_id = ?",
            &[at(when), id.as_str().into()],
        )?;
        Ok(())
    }
}
