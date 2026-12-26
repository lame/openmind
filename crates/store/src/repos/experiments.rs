//! A/B tests: their versions, who saw which, and the counts of each day.

use openmind_contract::experiments::ExperimentGoal;
use openmind_core::experiment::ExperimentState;
use openmind_core::id::{Experiment, ExperimentVersion, Id};
use openmind_core::slug::Slug;
use openmind_core::split::Bps;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::Saved;
use openmind_ports::repos::experiments::{
    ExperimentRepo, ExperimentRow, Moment, Unit, UnitRow, VersionRow,
};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_parsed, maybe_time, number, parsed, saved,
    time, word,
};

fn version(row: &dyn Row) -> Result<VersionRow, DbFault> {
    let share = Bps::new(number(row, "share_bps")?);
    Ok(VersionRow {
        id: parsed(row, "experiment_version_id")?,
        name: row.text("name")?,
        is_present: row.int("is_present")? == 1,
        share: share.map_err(|_| DbFault::Corrupt {
            column: "share_bps",
        })?,
        content: json(row, "content_json")?,
        seen: number(row, "seen")?,
        goals: number(row, "goals")?,
    })
}

/// Its versions are read after it.
fn experiment(row: &dyn Row) -> Result<ExperimentRow, DbFault> {
    Ok(ExperimentRow {
        id: parsed(row, "experiment_id")?,
        name: row.text("name")?,
        slot: parsed(row, "place_ref")?,
        goal: chosen(row, "goal")?,
        goal_days: number(row, "goal_days")?,
        state: chosen(row, "state")?,
        moves: row.int("moves")? == 1,
        winner: maybe_parsed(row, "winner_id")?,
        started_at: maybe_time(row, "started_at")?,
        ended_at: maybe_time(row, "ended_at")?,
        version: number(row, "version")?,
        versions: Vec::new(),
    })
}

fn unit(row: &dyn Row) -> Result<UnitRow, DbFault> {
    Ok(UnitRow {
        version: parsed(row, "experiment_version_id")?,
        seen_at: time(row, "seen_at")?,
        goal_at: maybe_time(row, "goal_at")?,
    })
}

/// `None` leaves a question out.
#[derive(Clone, Copy, Debug, Default)]
struct Which<'a> {
    id: Option<&'a str>,
    slot: Option<&'a str>,
}

impl<S: Sql> SqlRepos<'_, S> {
    /// The newest first. Their versions are left out.
    fn tests(&self, which: &Which<'_>) -> Result<Vec<ExperimentRow>, DbFault> {
        self.0.rows(
            "SELECT experiment_id, name, place_ref, goal, goal_days, state, winner_id, started_at,
               ended_at, version,
               experiment_id IN (SELECT experiment_id FROM experiment_moving) AS moves
             FROM experiments
             WHERE place = 'site_slot' AND experiment_id = coalesce(?, experiment_id)
               AND place_ref = coalesce(?, place_ref)
             ORDER BY experiment_id DESC",
            &[which.id.into(), which.slot.into()],
            experiment,
        )
    }

    /// The same test with its versions and their counts, in the order they were written down in.
    /// Their ids say nothing about it, as those of one moment are in no order.
    fn whole(&self, row: ExperimentRow) -> Result<ExperimentRow, DbFault> {
        let versions = self.0.rows(
            "SELECT experiment_version_id, name, is_present, content_json, share_bps,
               coalesce(sum(seen), 0) AS seen, coalesce(sum(goals), 0) AS goals
             FROM experiment_versions LEFT JOIN experiment_days USING (experiment_version_id)
             WHERE experiment_id = ? GROUP BY experiment_version_id
             ORDER BY is_present DESC, experiment_versions.rowid",
            &[row.id.as_str().into()],
            version,
        )?;
        Ok(ExperimentRow { versions, ..row })
    }

    fn set_moves(&self, experiment: &ExperimentRow) -> Result<(), DbFault> {
        let sql = if experiment.moves {
            "INSERT OR IGNORE INTO experiment_moving (experiment_id) VALUES (?)"
        } else {
            "DELETE FROM experiment_moving WHERE experiment_id = ?"
        };
        self.0.run(sql, &[experiment.id.as_str().into()])?;
        Ok(())
    }

    fn count(
        &self,
        version: &Id<ExperimentVersion>,
        when: Moment,
        (seen, goals): (i64, i64),
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO experiment_days (experiment_version_id, on_day, seen, goals)
             VALUES (?, ?, ?, ?)
             ON CONFLICT DO UPDATE SET seen = seen + excluded.seen, goals = goals + excluded.goals",
            &[
                version.as_str().into(),
                when.day.to_string().as_str().into(),
                seen.into(),
                goals.into(),
            ],
        )?;
        Ok(())
    }
}

impl<S: Sql> ExperimentRepo for SqlRepos<'_, S> {
    fn list(&self) -> Result<Vec<ExperimentRow>, DbFault> {
        let rows = self.tests(&Which::default())?.into_iter();
        rows.map(|row| self.whole(row)).collect()
    }

    fn get(&self, experiment: &Id<Experiment>) -> Result<Option<ExperimentRow>, DbFault> {
        let found = self.tests(&Which {
            id: Some(experiment.as_str()),
            slot: None,
        })?;
        first(found).map(|row| self.whole(row)).transpose()
    }

    fn at_slot(&self, slot: &Slug) -> Result<Option<ExperimentRow>, DbFault> {
        let mut rows = self.tests(&Which {
            id: None,
            slot: Some(slot.as_str()),
        })?;
        rows.retain(|row| row.state.is_going_on() || row.state == ExperimentState::Decided);
        // One that goes on comes before all that ended.
        let found = rows
            .into_iter()
            .max_by_key(|row| (row.state.is_going_on(), row.ended_at));
        found.map(|row| self.whole(row)).transpose()
    }

    fn going_on(&self, goal: ExperimentGoal) -> Result<Vec<ExperimentRow>, DbFault> {
        let mut rows = self.tests(&Which::default())?;
        rows.retain(|row| row.goal == goal && row.state.is_going_on());
        rows.into_iter().map(|row| self.whole(row)).collect()
    }

    fn add(&self, experiment: &ExperimentRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO experiments
               (experiment_id, name, place, place_ref, goal, goal_days, state, version)
             VALUES (?, ?, 'site_slot', ?, ?, ?, ?, ?)",
            &[
                experiment.id.as_str().into(),
                experiment.name.as_str().into(),
                experiment.slot.as_str().into(),
                word(&experiment.goal)?,
                i64::from(experiment.goal_days).into(),
                word(&experiment.state)?,
                i64::from(experiment.version).into(),
            ],
        )?;
        self.set_moves(experiment)?;
        self.set_versions(&experiment.id, &experiment.versions)
    }

    fn change(&self, experiment: &ExperimentRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE experiments
             SET name = ?, place_ref = ?, goal = ?, goal_days = ?, state = ?, winner_id = ?,
               started_at = ?, ended_at = ?, version = version + 1
             WHERE experiment_id = ? AND version = ?",
            &[
                experiment.name.as_str().into(),
                experiment.slot.as_str().into(),
                word(&experiment.goal)?,
                i64::from(experiment.goal_days).into(),
                word(&experiment.state)?,
                experiment.winner.as_ref().map(Id::as_str).into(),
                maybe_at(experiment.started_at),
                maybe_at(experiment.ended_at),
                experiment.id.as_str().into(),
                i64::from(experiment.version).into(),
            ],
        )?;
        let saved = saved(changed);
        if saved == Saved::Yes {
            self.set_moves(experiment)?;
        }
        Ok(saved)
    }

    fn set_versions(
        &self,
        experiment: &Id<Experiment>,
        versions: &[VersionRow],
    ) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM experiment_versions WHERE experiment_id = ?",
            &[experiment.as_str().into()],
        )?;
        for version in versions {
            self.0.run(
                "INSERT INTO experiment_versions
                   (experiment_version_id, experiment_id, name, is_present, content_json, share_bps)
                 VALUES (?, ?, ?, ?, ?, ?)",
                &[
                    version.id.as_str().into(),
                    experiment.as_str().into(),
                    version.name.as_str().into(),
                    i64::from(version.is_present).into(),
                    as_json(&version.content)?,
                    i64::from(version.share.get()).into(),
                ],
            )?;
        }
        Ok(())
    }

    fn set_share(&self, version: &Id<ExperimentVersion>, share: Bps) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE experiment_versions SET share_bps = ? WHERE experiment_version_id = ?",
            &[i64::from(share.get()).into(), version.as_str().into()],
        )?;
        Ok(())
    }

    fn unit(&self, of: Unit<'_>) -> Result<Option<UnitRow>, DbFault> {
        let found = self.0.rows(
            "SELECT experiment_version_id, seen_at, goal_at FROM experiment_units
             WHERE experiment_id = ? AND unit_hash = ?",
            &[of.experiment.as_str().into(), of.hash.into()],
            unit,
        )?;
        Ok(first(found))
    }

    fn note_seen(
        &self,
        unit: Unit<'_>,
        version: &Id<ExperimentVersion>,
        when: Moment,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO experiment_units (experiment_id, unit_hash, experiment_version_id, seen_at)
             VALUES (?, ?, ?, ?)",
            &[
                unit.experiment.as_str().into(),
                unit.hash.into(),
                version.as_str().into(),
                at(when.at),
            ],
        )?;
        self.count(version, when, (1, 0))
    }

    fn note_goal(
        &self,
        unit: Unit<'_>,
        version: &Id<ExperimentVersion>,
        when: Moment,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE experiment_units SET goal_at = ? WHERE experiment_id = ? AND unit_hash = ?",
            &[
                at(when.at),
                unit.experiment.as_str().into(),
                unit.hash.into(),
            ],
        )?;
        self.count(version, when, (0, 1))
    }

    fn days_seen(&self, experiment: &Id<Experiment>) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(DISTINCT on_day) AS days
             FROM experiment_versions JOIN experiment_days USING (experiment_version_id)
             WHERE experiment_id = ? AND seen > 0",
            &[experiment.as_str().into()],
            |row| number(row, "days"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn forget_units(&self, experiment: &Id<Experiment>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM experiment_units WHERE experiment_id = ?",
            &[experiment.as_str().into()],
        )?;
        Ok(())
    }
}
