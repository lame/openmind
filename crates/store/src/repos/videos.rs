//! Videos, and who may watch them.

use std::collections::BTreeMap;

use openmind_core::id::{Id, Pass, Person, Product, Video};
use openmind_core::video::VideoAccess;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::Saved;
use openmind_ports::repos::videos::{VideoRepo, VideoRow};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_number, number, parsed, saved, time, word,
};

/// Without whom it is for, which stands in two tables of its own.
fn video(row: &dyn Row) -> Result<VideoRow, DbFault> {
    Ok(VideoRow {
        id: parsed(row, "video_id")?,
        host_ref: row.text("provider_ref")?,
        player: row.maybe_text("player")?,
        copy: json(row, "copy_json")?,
        state: chosen(row, "state")?,
        percent: number(row, "percent")?,
        seconds: maybe_number(row, "seconds")?,
        access: VideoAccess {
            access: chosen(row, "access")?,
            ..VideoAccess::nobody()
        },
        created_at: time(row, "created_at")?,
        version: number(row, "version")?,
    })
}

impl<S: Sql> SqlRepos<'_, S> {
    fn with_whom(&self, mut row: VideoRow) -> Result<VideoRow, DbFault> {
        let id = [row.id.as_str().into()];
        row.access.product_ids = self.0.rows(
            "SELECT product_id FROM video_products WHERE video_id = ? ORDER BY product_id",
            &id,
            |row| parsed(row, "product_id"),
        )?;
        row.access.person_ids = self.0.rows(
            "SELECT person_id FROM video_people WHERE video_id = ? ORDER BY person_id",
            &id,
            |row| parsed(row, "person_id"),
        )?;
        Ok(row)
    }

    fn keep_whom(&self, row: &VideoRow) -> Result<(), DbFault> {
        let id = row.id.as_str();
        self.0.run(
            "DELETE FROM video_products WHERE video_id = ?",
            &[id.into()],
        )?;
        self.0
            .run("DELETE FROM video_people WHERE video_id = ?", &[id.into()])?;
        for product in &row.access.product_ids {
            self.0.run(
                "INSERT INTO video_products (video_id, product_id) VALUES (?, ?)
                 ON CONFLICT DO NOTHING",
                &[id.into(), product.as_str().into()],
            )?;
        }
        for person in &row.access.person_ids {
            self.0.run(
                "INSERT INTO video_people (video_id, person_id) VALUES (?, ?)
                 ON CONFLICT DO NOTHING",
                &[id.into(), person.as_str().into()],
            )?;
        }
        Ok(())
    }
}

impl<S: Sql> VideoRepo for SqlRepos<'_, S> {
    fn all(&self) -> Result<Vec<VideoRow>, DbFault> {
        let rows = self.0.rows(
            "SELECT * FROM videos WHERE state <> 'archived'
             ORDER BY created_at DESC, video_id DESC",
            &[],
            video,
        )?;
        rows.into_iter().map(|row| self.with_whom(row)).collect()
    }

    fn get(&self, id: &Id<Video>) -> Result<Option<VideoRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM videos WHERE video_id = ?",
            &[id.as_str().into()],
            video,
        )?;
        first(found).map(|row| self.with_whom(row)).transpose()
    }

    fn host_refs(&self) -> Result<Vec<String>, DbFault> {
        self.0.rows("SELECT provider_ref FROM videos", &[], |row| {
            row.text("provider_ref")
        })
    }

    fn add(&self, row: &VideoRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO videos (video_id, provider_ref, player, copy_json, state, percent, seconds,
               access, created_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.host_ref.as_str().into(),
                row.player.as_deref().into(),
                as_json(&row.copy)?,
                word(&row.state)?,
                i64::from(row.percent).into(),
                row.seconds.map(i64::from).into(),
                word(&row.access.access)?,
                at(row.created_at),
                i64::from(row.version).into(),
            ],
        )?;
        self.keep_whom(row)
    }

    fn change(&self, row: &VideoRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE videos SET copy_json = ?, access = ?, version = version + 1
             WHERE video_id = ? AND version = ? AND state <> 'archived'",
            &[
                as_json(&row.copy)?,
                word(&row.access.access)?,
                row.id.as_str().into(),
                i64::from(row.version).into(),
            ],
        )?;
        let saved = saved(changed);
        if saved == Saved::Yes {
            self.keep_whom(row)?;
        }
        Ok(saved)
    }

    fn note_state(&self, row: &VideoRow) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE videos SET player = ?, state = ?, percent = ?, seconds = ? WHERE video_id = ?",
            &[
                row.player.as_deref().into(),
                word(&row.state)?,
                i64::from(row.percent).into(),
                row.seconds.map(i64::from).into(),
                row.id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn usual(&self) -> Result<Option<VideoAccess>, DbFault> {
        let found = self
            .0
            .rows("SELECT access_json FROM video_usual", &[], |row| {
                json(row, "access_json")
            })?;
        Ok(first(found))
    }

    fn set_usual(&self, access: &VideoAccess) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO video_usual (one, access_json) VALUES (1, ?)
             ON CONFLICT (one) DO UPDATE SET access_json = excluded.access_json",
            &[as_json(access)?],
        )?;
        Ok(())
    }

    fn products_of_passes(
        &self,
        person: &Id<Person>,
    ) -> Result<BTreeMap<Id<Pass>, Id<Product>>, DbFault> {
        let found = self.0.rows(
            "SELECT entitlement_id, product_id FROM entitlements WHERE person_id = ?",
            &[person.as_str().into()],
            |row| Ok((parsed(row, "entitlement_id")?, parsed(row, "product_id")?)),
        )?;
        Ok(found.into_iter().collect())
    }
}
