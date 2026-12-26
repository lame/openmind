//! Pictures.

use jiff::Timestamp;
use openmind_core::id::{Id, MediaItem};
use openmind_core::picture::PictureKind;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::Saved;
use openmind_ports::repos::marketing::Kept;
use openmind_ports::repos::media::{FileRow, MediaRepo, MediaRow};

use super::SqlRepos;
use crate::columns::{at, chosen, first, maybe_time, number, parsed, saved, word};

fn media(row: &dyn Row) -> Result<MediaRow, DbFault> {
    let kind = PictureKind::from_media_type(&row.text("media_type")?);
    Ok(MediaRow {
        id: parsed(row, "media_item_id")?,
        file: FileRow {
            id: parsed(row, "file_id")?,
            kind: kind.ok_or(DbFault::Corrupt {
                column: "media_type",
            })?,
            bytes: number(row, "bytes")?,
            mark: row.text("sha256")?,
        },
        title: row.text("title")?,
        alt_text: row.text("alt_text")?,
        people: chosen(row, "people")?,
        credit: row.text("credit")?,
        width: number(row, "width")?,
        height: number(row, "height")?,
        kept: match maybe_time(row, "archived_at")? {
            Some(_) => Kept::Archived,
            None => Kept::Yes,
        },
        version: number(row, "version")?,
    })
}

impl<S: Sql> MediaRepo for SqlRepos<'_, S> {
    fn list(&self) -> Result<Vec<MediaRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM media_items JOIN files USING (file_id)
             WHERE archived_at IS NULL ORDER BY media_item_id DESC",
            &[],
            media,
        )
    }

    fn get(&self, id: &Id<MediaItem>) -> Result<Option<MediaRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM media_items JOIN files USING (file_id) WHERE media_item_id = ?",
            &[id.as_str().into()],
            media,
        )?;
        Ok(first(found))
    }

    fn add(&self, media: &MediaRow, now: Timestamp) -> Result<(), DbFault> {
        let file = &media.file;
        self.0.run(
            "INSERT INTO files
               (file_id, r2_key, purpose, media_type, bytes, sha256, visibility, created_at)
             VALUES (?1, ?1, 'image', ?2, ?3, ?4, 'staff', ?5)",
            &[
                file.id.as_str().into(),
                file.kind.media_type().into(),
                i64::from(file.bytes).into(),
                file.mark.as_str().into(),
                at(now),
            ],
        )?;
        self.0.run(
            "INSERT INTO media_items (media_item_id, file_id, title, alt_text, people, credit,
               width, height, created_at, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                media.id.as_str().into(),
                file.id.as_str().into(),
                media.title.as_str().into(),
                media.alt_text.as_str().into(),
                word(&media.people)?,
                media.credit.as_str().into(),
                i64::from(media.width).into(),
                i64::from(media.height).into(),
                at(now),
                i64::from(media.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change(&self, media: &MediaRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE media_items
             SET title = ?, alt_text = ?, people = ?, credit = ?, version = version + 1
             WHERE media_item_id = ? AND version = ?",
            &[
                media.title.as_str().into(),
                media.alt_text.as_str().into(),
                word(&media.people)?,
                media.credit.as_str().into(),
                media.id.as_str().into(),
                i64::from(media.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn is_in_use(&self, media: &Id<MediaItem>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS found FROM social_posts, json_each(social_posts.body_json, '$.media') AS one
             WHERE one.value = ? AND state NOT IN ('published', 'cancelled') LIMIT 1",
            &[media.as_str().into()],
            |row| row.int("found"),
        )?;
        Ok(!found.is_empty())
    }

    fn remove(&self, media: &Id<MediaItem>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE media_items SET archived_at = ? WHERE media_item_id = ?",
            &[at(now), media.as_str().into()],
        )?;
        Ok(())
    }
}
