//! Metrics, tests on a flag, and what their visitors did.

use jiff::Timestamp;
use openmind_contract::flag_tests::MetricInfo;
use openmind_core::id::{FlagTest, Id};
use openmind_core::measure::Tally;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::flag_tests::{Did, FlagTestRepo, FlagTestRow, TestUnit, ValueCount};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_json, maybe_time, number, parsed, saved,
    time, word,
};

fn metric(row: &dyn Row) -> Result<MetricInfo, DbFault> {
    Ok(MetricInfo {
        key: row.text("metric_key")?,
        name: row.text("name")?,
        description: row.text("description")?,
        measure: json(row, "measure_json")?,
        is_archived: row.int("is_archived")? == 1,
        version: number(row, "version")?,
    })
}

fn test(row: &dyn Row) -> Result<FlagTestRow, DbFault> {
    let why = row.maybe_text("why_ended")?;
    Ok(FlagTestRow {
        id: parsed(row, "flag_test_id")?,
        flag: row.text("flag_key")?,
        environment: chosen(row, "environment")?,
        rule: row.maybe_text("rule_id")?,
        plan: json(row, "plan_json")?,
        state: chosen(row, "state")?,
        by_person: row.int("by_person")? == 1,
        compared: json(row, "compared_json")?,
        why_ended: why.map(|_| chosen(row, "why_ended")).transpose()?,
        worse_metric: row.maybe_text("worse_metric")?,
        started_at: maybe_time(row, "started_at")?,
        ended_at: maybe_time(row, "ended_at")?,
        found: maybe_json(row, "found_json")?,
        version: number(row, "version")?,
    })
}

fn unit(row: &dyn Row) -> Result<TestUnit, DbFault> {
    Ok(TestUnit {
        hash: row.text("unit_hash")?,
        person_hash: row.maybe_text("person_hash")?,
        variation: row.text("variation")?,
        seen_at: time(row, "seen_at")?,
    })
}

/// What `add` and `change` both write, in the same order.
fn written(test: &FlagTestRow) -> Result<Vec<SqlValue>, DbFault> {
    let why = test.why_ended.as_ref().map(word).transpose()?;
    let found = test.found.as_ref().map(as_json).transpose()?;
    Ok(vec![
        as_json(&test.plan)?,
        word(&test.state)?,
        i64::from(test.by_person).into(),
        as_json(&test.compared)?,
        why.unwrap_or(SqlValue::Null),
        test.worse_metric.as_deref().into(),
        maybe_at(test.started_at),
        maybe_at(test.ended_at),
        found.unwrap_or(SqlValue::Null),
        test.id.as_str().into(),
        i64::from(test.version).into(),
    ])
}

impl<S: Sql> FlagTestRepo for SqlRepos<'_, S> {
    fn metrics(&self) -> Result<Vec<MetricInfo>, DbFault> {
        let sql = "SELECT * FROM metrics ORDER BY metric_key";
        self.0.rows(sql, &[], metric)
    }

    fn add_metric(&self, metric: &MetricInfo) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO metrics (metric_key, name, description, measure_json, is_archived, version)
             VALUES (?, ?, ?, ?, ?, ?)",
            &[
                metric.key.as_str().into(),
                metric.name.as_str().into(),
                metric.description.as_str().into(),
                as_json(&metric.measure)?,
                i64::from(metric.is_archived).into(),
                i64::from(metric.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change_metric(&self, metric: &MetricInfo) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE metrics SET name = ?, description = ?, is_archived = ?, version = version + 1
             WHERE metric_key = ? AND version = ?",
            &[
                metric.name.as_str().into(),
                metric.description.as_str().into(),
                i64::from(metric.is_archived).into(),
                metric.key.as_str().into(),
                i64::from(metric.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn tests(&self, flag: Option<&str>) -> Result<Vec<FlagTestRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM flag_tests WHERE flag_key = coalesce(?, flag_key)
             ORDER BY created_at DESC, flag_test_id DESC",
            &[flag.into()],
            test,
        )
    }

    fn test(&self, id: &Id<FlagTest>) -> Result<Option<FlagTestRow>, DbFault> {
        let sql = "SELECT * FROM flag_tests WHERE flag_test_id = ?";
        Ok(first(self.0.rows(sql, &[id.as_str().into()], test)?))
    }

    fn running(&self) -> Result<Vec<FlagTestRow>, DbFault> {
        let sql = "SELECT * FROM flag_tests WHERE state = 'running' ORDER BY flag_test_id";
        self.0.rows(sql, &[], test)
    }

    fn add(&self, test: &FlagTestRow, when: Timestamp) -> Result<(), DbFault> {
        let mut values = written(test)?;
        values.extend([
            test.flag.as_str().into(),
            word(&test.environment)?,
            test.rule.as_deref().into(),
            at(when),
        ]);
        self.0.run(
            "INSERT INTO flag_tests (plan_json, state, by_person, compared_json, why_ended,
               worse_metric, started_at, ended_at, found_json, flag_test_id, version, flag_key,
               environment, rule_id, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &values,
        )?;
        Ok(())
    }

    fn change(&self, test: &FlagTestRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE flag_tests
             SET plan_json = ?, state = ?, by_person = ?, compared_json = ?, why_ended = ?,
               worse_metric = ?, started_at = ?, ended_at = ?, found_json = ?, version = version + 1
             WHERE flag_test_id = ? AND version = ?",
            &written(test)?,
        )?;
        Ok(saved(changed))
    }

    fn unit(&self, test: &Id<FlagTest>, hash: &str) -> Result<Option<TestUnit>, DbFault> {
        let sql = "SELECT * FROM flag_test_units WHERE flag_test_id = ? AND unit_hash = ?";
        let values = [test.as_str().into(), hash.into()];
        Ok(first(self.0.rows(sql, &values, unit)?))
    }

    fn unit_of_person(&self, test: &Id<FlagTest>, hash: &str) -> Result<Option<TestUnit>, DbFault> {
        let sql = "SELECT * FROM flag_test_units WHERE flag_test_id = ? AND person_hash = ?
             ORDER BY seen_at, unit_hash LIMIT 1";
        let values = [test.as_str().into(), hash.into()];
        Ok(first(self.0.rows(sql, &values, unit)?))
    }

    fn add_unit(&self, test: &Id<FlagTest>, unit: &TestUnit) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO flag_test_units (flag_test_id, unit_hash, person_hash, variation, seen_at)
             VALUES (?, ?, ?, ?, ?)",
            &[
                test.as_str().into(),
                unit.hash.as_str().into(),
                unit.person_hash.as_deref().into(),
                unit.variation.as_str().into(),
                at(unit.seen_at),
            ],
        )?;
        self.0.run(
            "INSERT INTO flag_test_seen (flag_test_id, variation, visitors) VALUES (?, ?, 1)
             ON CONFLICT DO UPDATE SET visitors = visitors + 1",
            &[test.as_str().into(), unit.variation.as_str().into()],
        )?;
        Ok(())
    }

    fn is_person(&self, test: &Id<FlagTest>, unit: &str, person: &str) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE flag_test_units SET person_hash = ? WHERE flag_test_id = ? AND unit_hash = ?",
            &[person.into(), test.as_str().into(), unit.into()],
        )?;
        Ok(())
    }

    fn tally(
        &self,
        test: &Id<FlagTest>,
        unit: &str,
        metric: &str,
    ) -> Result<Option<Tally>, DbFault> {
        let found = self.0.rows(
            "SELECT times, total FROM flag_test_values
             WHERE flag_test_id = ? AND unit_hash = ? AND metric_key = ?",
            &[test.as_str().into(), unit.into(), metric.into()],
            |row| {
                Ok(Tally {
                    times: number(row, "times")?,
                    total: row.int("total")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn set_tally(&self, test: &Id<FlagTest>, did: Did<'_>) -> Result<(), DbFault> {
        let of: [SqlValue; 3] = [
            test.as_str().into(),
            did.unit.hash.as_str().into(),
            did.metric.into(),
        ];
        let [test, unit, metric] = &of;
        let variation = SqlValue::from(did.unit.variation.as_str());
        self.0.run(
            "UPDATE flag_test_sums SET visitors = visitors - 1
             WHERE flag_test_id = ?1 AND metric_key = ?3 AND variation = ?4 AND value =
               (SELECT value FROM flag_test_values
                WHERE flag_test_id = ?1 AND unit_hash = ?2 AND metric_key = ?3)",
            &[
                test.clone(),
                unit.clone(),
                metric.clone(),
                variation.clone(),
            ],
        )?;
        self.0.run(
            "INSERT INTO flag_test_values (flag_test_id, unit_hash, metric_key, times, total, value)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT DO UPDATE
             SET times = excluded.times, total = excluded.total, value = excluded.value",
            &[
                test.clone(),
                unit.clone(),
                metric.clone(),
                i64::from(did.tally.times).into(),
                did.tally.total.into(),
                did.value.into(),
            ],
        )?;
        self.0.run(
            "INSERT INTO flag_test_sums (flag_test_id, metric_key, variation, value, visitors)
             VALUES (?, ?, ?, ?, 1)
             ON CONFLICT DO UPDATE SET visitors = visitors + 1",
            &[test.clone(), metric.clone(), variation, did.value.into()],
        )?;
        Ok(())
    }

    fn note_event(&self, test: &Id<FlagTest>, hash: &str) -> Result<bool, DbFault> {
        let changed = self.0.run(
            "INSERT INTO flag_test_events (flag_test_id, event_hash) VALUES (?, ?)
             ON CONFLICT DO NOTHING",
            &[test.as_str().into(), hash.into()],
        )?;
        Ok(changed > 0)
    }

    fn seen(&self, test: &Id<FlagTest>) -> Result<Vec<(String, u32)>, DbFault> {
        self.0.rows(
            "SELECT variation, visitors FROM flag_test_seen WHERE flag_test_id = ?",
            &[test.as_str().into()],
            |row| Ok((row.text("variation")?, number(row, "visitors")?)),
        )
    }

    fn values(&self, test: &Id<FlagTest>, metric: &str) -> Result<Vec<ValueCount>, DbFault> {
        self.0.rows(
            "SELECT variation, value, visitors FROM flag_test_sums
             WHERE flag_test_id = ? AND metric_key = ? AND visitors > 0",
            &[test.as_str().into(), metric.into()],
            |row| {
                Ok(ValueCount {
                    variation: row.text("variation")?,
                    value: row.int("value")?,
                    visitors: number(row, "visitors")?,
                })
            },
        )
    }

    fn forget_units(&self, ended_before: Timestamp) -> Result<(), DbFault> {
        for sql in [
            "DELETE FROM flag_test_values WHERE flag_test_id IN
               (SELECT flag_test_id FROM flag_tests WHERE ended_at < ?)",
            "DELETE FROM flag_test_sums WHERE flag_test_id IN
               (SELECT flag_test_id FROM flag_tests WHERE ended_at < ?)",
            "DELETE FROM flag_test_events WHERE flag_test_id IN
               (SELECT flag_test_id FROM flag_tests WHERE ended_at < ?)",
            "DELETE FROM flag_test_seen WHERE flag_test_id IN
               (SELECT flag_test_id FROM flag_tests WHERE ended_at < ?)",
            "DELETE FROM flag_test_units WHERE flag_test_id IN
               (SELECT flag_test_id FROM flag_tests WHERE ended_at < ?)",
        ] {
            self.0.run(sql, &[at(ended_before)])?;
        }
        Ok(())
    }
}
