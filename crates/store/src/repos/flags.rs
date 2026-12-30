//! Feature flags, every setting they had, and segments.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::flags::{FlagChange, FlagUseDay, SegmentKey};
use openmind_core::flag::{Environment, Segment, Setting, Variation, Who};
use openmind_core::id::Id;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::flags::{
    Audience, ByKey, FlagRepo, FlagRow, NewSetting, SegmentRow, SettingRow, ShownOn,
};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_parsed, maybe_time, number, saved, time, word,
};

fn flag(row: &dyn Row) -> Result<FlagRow, DbFault> {
    Ok(FlagRow {
        key: row.text("flag_key")?,
        name: row.text("name")?,
        description: row.text("description")?,
        purpose: chosen(row, "purpose")?,
        value_kind: chosen(row, "value_kind")?,
        variations: json(row, "variations_json")?,
        for_sites: row.int("for_sites")? == 1,
        two_people: row.int("two_people")? == 1,
        tags: json(row, "tags_json")?,
        keeper: maybe_parsed(row, "keeper_id")?,
        state: chosen(row, "state")?,
        created_at: time(row, "created_at")?,
        version: number(row, "version")?,
    })
}

fn setting(row: &dyn Row) -> Result<SettingRow, DbFault> {
    Ok(SettingRow {
        flag: row.text("flag_key")?,
        environment: chosen(row, "environment")?,
        setting: json(row, "setting_json")?,
        version: number(row, "version")?,
        changed_at: time(row, "changed_at")?,
    })
}

fn change(row: &dyn Row) -> Result<FlagChange, DbFault> {
    Ok(FlagChange {
        version: number(row, "version")?,
        setting: json(row, "setting_json")?,
        note: row.text("note")?,
        changed_by: maybe_parsed(row, "changed_by")?,
        changed_by_name: row.maybe_text("name")?,
        changed_at: time(row, "changed_at")?,
    })
}

fn segment(row: &dyn Row) -> Result<SegmentRow, DbFault> {
    Ok(SegmentRow {
        key: row.text("segment_key")?,
        name: row.text("name")?,
        description: row.text("description")?,
        segment: json(row, "rules_json")?,
        included: number(row, "included")?,
        excluded: number(row, "excluded")?,
        version: number(row, "version")?,
    })
}

fn listed(row: &dyn Row) -> Result<SegmentKey, DbFault> {
    Ok(SegmentKey {
        kind: row.text("kind")?,
        key: row.text("key")?,
        is_in: row.int("is_in")? == 1,
        until: maybe_time(row, "until")?,
    })
}

/// As a JSON list, or nothing for all.
fn only_these(keys: Option<&[String]>) -> Result<SqlValue, DbFault> {
    keys.map_or_else(|| Ok(None::<&str>.into()), as_json)
}

impl<S: Sql> FlagRepo for SqlRepos<'_, S> {
    fn flags(&self) -> Result<Vec<FlagRow>, DbFault> {
        self.0.rows(
            "SELECT f.*, t.flag_key IS NOT NULL AS two_people
             FROM flags f LEFT JOIN flag_two_people t USING (flag_key) ORDER BY flag_key",
            &[],
            flag,
        )
    }

    fn flag(&self, key: &str) -> Result<Option<FlagRow>, DbFault> {
        let sql = "SELECT f.*, t.flag_key IS NOT NULL AS two_people
             FROM flags f LEFT JOIN flag_two_people t USING (flag_key) WHERE f.flag_key = ?";
        Ok(first(self.0.rows(sql, &[key.into()], flag)?))
    }

    fn add_flag(&self, flag: &FlagRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO flags (flag_key, name, description, purpose, value_kind, variations_json,
               for_sites, tags_json, keeper_id, state, created_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                flag.key.as_str().into(),
                flag.name.as_str().into(),
                flag.description.as_str().into(),
                word(&flag.purpose)?,
                word(&flag.value_kind)?,
                as_json(&flag.variations)?,
                i64::from(flag.for_sites).into(),
                as_json(&flag.tags)?,
                flag.keeper.as_ref().map(Id::as_str).into(),
                word(&flag.state)?,
                at(flag.created_at),
                i64::from(flag.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change_flag(&self, flag: &FlagRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE flags
             SET name = ?, description = ?, purpose = ?, variations_json = ?, for_sites = ?,
               tags_json = ?, keeper_id = ?, state = ?, version = version + 1
             WHERE flag_key = ? AND version = ?",
            &[
                flag.name.as_str().into(),
                flag.description.as_str().into(),
                word(&flag.purpose)?,
                as_json(&flag.variations)?,
                i64::from(flag.for_sites).into(),
                as_json(&flag.tags)?,
                flag.keeper.as_ref().map(Id::as_str).into(),
                word(&flag.state)?,
                flag.key.as_str().into(),
                i64::from(flag.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn set_two_people(&self, flag: &str, needs: bool) -> Result<(), DbFault> {
        let sql = if needs {
            "INSERT INTO flag_two_people (flag_key) VALUES (?) ON CONFLICT DO NOTHING"
        } else {
            "DELETE FROM flag_two_people WHERE flag_key = ?"
        };
        self.0.run(sql, &[flag.into()])?;
        Ok(())
    }

    fn settings(&self, environment: Option<Environment>) -> Result<Vec<SettingRow>, DbFault> {
        let environment = match &environment {
            Some(environment) => word(environment)?,
            None => None::<&str>.into(),
        };
        self.0.rows(
            "SELECT * FROM flag_settings
             WHERE is_now = 1 AND environment = coalesce(?, environment) ORDER BY flag_key",
            &[environment],
            setting,
        )
    }

    fn add_setting(&self, new: &NewSetting<'_>, when: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE flag_settings SET is_now = 0
             WHERE flag_key = ? AND environment = ? AND is_now = 1",
            &[new.flag.into(), word(&new.environment)?],
        )?;
        self.0.run(
            "INSERT INTO flag_settings
               (flag_key, environment, version, setting_json, note, changed_by, changed_at, is_now)
             VALUES (?, ?, ?, ?, ?, ?, ?, 1)",
            &[
                new.flag.into(),
                word(&new.environment)?,
                i64::from(new.version).into(),
                as_json(new.setting)?,
                new.note.into(),
                new.by.map(Id::as_str).into(),
                at(when),
            ],
        )?;
        Ok(())
    }

    fn history(
        &self,
        flag: &str,
        environment: Environment,
        before: Option<u32>,
        most: u32,
    ) -> Result<Vec<FlagChange>, DbFault> {
        self.0.rows(
            "SELECT s.*, trim(p.given_name || ' ' || p.family_name) AS name
             FROM flag_settings s LEFT JOIN people p ON p.person_id = s.changed_by
             WHERE s.flag_key = ? AND s.environment = ? AND s.version < coalesce(?, s.version + 1)
             ORDER BY s.version DESC LIMIT ?",
            &[
                flag.into(),
                word(&environment)?,
                before.map(i64::from).into(),
                i64::from(most).into(),
            ],
            change,
        )
    }

    fn deciding(
        &self,
        environment: Environment,
        only: Option<&[String]>,
    ) -> Result<ByKey<Setting>, DbFault> {
        let only = only_these(only)?;
        self.0.rows(
            "SELECT s.flag_key, s.setting_json FROM flag_settings s JOIN flags f USING (flag_key)
             WHERE s.is_now = 1 AND s.environment = ? AND s.version > 1 AND f.state <> 'archived'
               AND (? IS NULL OR s.flag_key IN (SELECT value FROM json_each(?)))",
            &[word(&environment)?, only.clone(), only],
            |row| Ok((row.text("flag_key")?, json(row, "setting_json")?)),
        )
    }

    fn variations(
        &self,
        audience: Audience,
        only: Option<&[String]>,
    ) -> Result<ByKey<Vec<Variation>>, DbFault> {
        let only = only_these(only)?;
        let least = i64::from(audience == Audience::Sites);
        self.0.rows(
            "SELECT flag_key, variations_json FROM flags
             WHERE state <> 'archived' AND for_sites >= ?
               AND (? IS NULL OR flag_key IN (SELECT value FROM json_each(?)))
             ORDER BY flag_key",
            &[least.into(), only.clone(), only],
            |row| Ok((row.text("flag_key")?, json(row, "variations_json")?)),
        )
    }

    fn segment_rules(&self) -> Result<ByKey<Segment>, DbFault> {
        self.0.rows(
            "SELECT segment_key, rules_json FROM flag_segments",
            &[],
            |row| Ok((row.text("segment_key")?, json(row, "rules_json")?)),
        )
    }

    fn segments_with_names(&self) -> Result<Vec<String>, DbFault> {
        // One name is enough to know, and a segment can have 100,000.
        self.0.rows(
            "SELECT segment_key FROM flag_segments s
             WHERE EXISTS (SELECT 1 FROM flag_segment_keys k WHERE k.segment_key = s.segment_key)",
            &[],
            |row| row.text("segment_key"),
        )
    }

    fn segments(&self) -> Result<Vec<SegmentRow>, DbFault> {
        self.0.rows(
            "SELECT s.*, coalesce(sum(is_in), 0) AS included, count(key) - coalesce(sum(is_in), 0) AS excluded
             FROM flag_segments s LEFT JOIN flag_segment_keys USING (segment_key)
             GROUP BY segment_key ORDER BY segment_key",
            &[],
            segment,
        )
    }

    fn add_segment(&self, segment: &SegmentRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO flag_segments (segment_key, name, description, rules_json, version)
             VALUES (?, ?, ?, ?, ?)",
            &[
                segment.key.as_str().into(),
                segment.name.as_str().into(),
                segment.description.as_str().into(),
                as_json(&segment.segment)?,
                i64::from(segment.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change_segment(&self, segment: &SegmentRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE flag_segments
             SET name = ?, description = ?, rules_json = ?, version = version + 1
             WHERE segment_key = ? AND version = ?",
            &[
                segment.name.as_str().into(),
                segment.description.as_str().into(),
                as_json(&segment.segment)?,
                segment.key.as_str().into(),
                i64::from(segment.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn remove_segment(&self, key: &str) -> Result<(), DbFault> {
        for sql in [
            "DELETE FROM flag_segment_keys WHERE segment_key = ?",
            "DELETE FROM flag_segments WHERE segment_key = ?",
        ] {
            self.0.run(sql, &[key.into()])?;
        }
        Ok(())
    }

    fn list_key(&self, segment: &str, key: &SegmentKey) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO flag_segment_keys (segment_key, kind, key, is_in, until)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT DO UPDATE SET is_in = excluded.is_in, until = excluded.until",
            &[
                segment.into(),
                key.kind.as_str().into(),
                key.key.as_str().into(),
                i64::from(key.is_in).into(),
                maybe_at(key.until),
            ],
        )?;
        Ok(())
    }

    fn unlist_key(&self, segment: &str, kind: &str, key: &str) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM flag_segment_keys WHERE segment_key = ? AND kind = ? AND key = ?",
            &[segment.into(), kind.into(), key.into()],
        )?;
        Ok(())
    }

    fn keys(
        &self,
        segment: &str,
        after: Option<(&str, &str)>,
        most: u32,
    ) -> Result<Vec<SegmentKey>, DbFault> {
        let (kind, key) = after.unwrap_or(("", ""));
        self.0.rows(
            "SELECT * FROM flag_segment_keys WHERE segment_key = ? AND (kind, key) > (?, ?)
             ORDER BY kind, key LIMIT ?",
            &[
                segment.into(),
                kind.into(),
                key.into(),
                i64::from(most).into(),
            ],
            listed,
        )
    }

    fn naming(&self, who: &Who, now: Timestamp) -> Result<Vec<(String, bool)>, DbFault> {
        let mut all = Vec::new();
        for (kind, traits) in &who.0 {
            let found = self.0.rows(
                "SELECT segment_key, is_in FROM flag_segment_keys
                 WHERE kind = ? AND key = ? AND (until IS NULL OR until > ?)",
                &[kind.as_str().into(), traits.key.as_str().into(), at(now)],
                |row| Ok((row.text("segment_key")?, row.int("is_in")? == 1)),
            )?;
            all.extend(found);
        }
        // Those out of it come last, so they win in a map.
        all.sort_by_key(|(_, is_in)| !is_in);
        Ok(all)
    }

    fn note_shown(&self, shown: &ShownOn<'_>, times: u32) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO flag_days (flag_key, environment, on_day, variation, times)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT DO UPDATE SET times = times + excluded.times",
            &[
                shown.flag.into(),
                word(&shown.environment)?,
                shown.day.to_string().as_str().into(),
                shown.variation.into(),
                i64::from(times).into(),
            ],
        )?;
        Ok(())
    }

    fn shown(
        &self,
        flag: &str,
        environment: Environment,
        since: Date,
    ) -> Result<Vec<FlagUseDay>, DbFault> {
        self.0.rows(
            "SELECT on_day, variation, times FROM flag_days
             WHERE flag_key = ? AND environment = ? AND on_day >= ?
             ORDER BY on_day DESC, variation",
            &[
                flag.into(),
                word(&environment)?,
                since.to_string().as_str().into(),
            ],
            |row| {
                Ok(FlagUseDay {
                    on: row.text("on_day")?,
                    variation: row.text("variation")?,
                    times: row.int("times")?,
                })
            },
        )
    }

    fn last_shown(&self, environment: Environment) -> Result<Option<String>, DbFault> {
        let found = self.0.rows(
            "SELECT on_day FROM flag_days WHERE environment = ? ORDER BY on_day DESC LIMIT 1",
            &[word(&environment)?],
            |row| row.text("on_day"),
        )?;
        Ok(found.into_iter().next())
    }

    fn forget_shown(&self, before: Date) -> Result<(), DbFault> {
        let sql = "DELETE FROM flag_days WHERE on_day < ?";
        self.0.run(sql, &[before.to_string().as_str().into()])?;
        Ok(())
    }
}
