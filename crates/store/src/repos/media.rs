//! Pictures.

use std::num::NonZeroU32;

use jiff::Timestamp;
use openmind_core::id::{Id, MediaItem, Person, StoredFile};
use openmind_core::media::MediaKind;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::Saved;
use openmind_ports::repos::marketing::Kept;
use openmind_ports::repos::media::{
    ClipFacts, FileRow, MediaRepo, MediaRow, PartRow, PartState, Stored, UploadRepo, UploadRow,
    UploadState,
};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_time, number, parsed, saved, time, word,
};

/// Each picture and clip with its file and its tags, then what narrows them down.
macro_rules! every_medium {
    ($then:literal) => {
        concat!(
            "SELECT *, (SELECT json_group_array(name) FROM (
                 SELECT name FROM media_tags AS tag
                 WHERE tag.media_item_id = media_items.media_item_id ORDER BY name)) AS tags_json
             FROM media_items JOIN files USING (file_id)
             LEFT JOIN clips USING (file_id) LEFT JOIN small_pictures USING (media_item_id) ",
            $then
        )
    };
}

/// Each uploaded file that has to be in the bucket, with how many parts it has there.
macro_rules! every_stored {
    ($of_files:literal, $of_imports:literal) => {
        concat!(
            "SELECT files.file_id AS file_id,
                 CASE WHEN clips.part_bytes IS NULL THEN 1
                   ELSE (files.bytes + clips.part_bytes - 1) / clips.part_bytes END AS parts,
                 0 AS was_read
             FROM files LEFT JOIN clips ON clips.file_id = files.file_id
             WHERE NOT EXISTS (SELECT 1 FROM media_items AS item
                 WHERE item.file_id = files.file_id AND item.archived_at IS NOT NULL)
               AND NOT EXISTS (SELECT 1 FROM small_pictures AS small
                 JOIN media_items AS item ON item.media_item_id = small.media_item_id
                 WHERE small.small_file_id = files.file_id AND item.archived_at IS NOT NULL) ",
            $of_files,
            " UNION ALL SELECT file_id, parts_here AS parts,
                 CASE WHEN read_in IS NULL THEN 0 ELSE 1 END AS was_read
             FROM import_files ",
            $of_imports
        )
    };
}

fn stored(row: &dyn Row) -> Result<Stored, DbFault> {
    Ok(Stored {
        file: parsed(row, "file_id")?,
        parts: number(row, "parts")?,
        was_read: row.int("was_read")? == 1,
    })
}

fn media(row: &dyn Row) -> Result<MediaRow, DbFault> {
    Ok(MediaRow {
        id: parsed(row, "media_item_id")?,
        file: FileRow {
            id: parsed(row, "file_id")?,
            kind: kind(row)?,
            bytes: number(row, "bytes")?,
            mark: row.text("sha256")?,
            clip: match row.maybe_int("seconds")? {
                Some(_) => Some(ClipFacts {
                    seconds: number(row, "seconds")?,
                    part_bytes: part_bytes(row)?,
                }),
                None => None,
            },
        },
        title: row.text("title")?,
        alt_text: row.text("alt_text")?,
        people: chosen(row, "people")?,
        credit: row.text("credit")?,
        tags: json(row, "tags_json")?,
        has_small: row.maybe_text("small_file_id")?.is_some(),
        width: number(row, "width")?,
        height: number(row, "height")?,
        kept: match maybe_time(row, "archived_at")? {
            Some(_) => Kept::Archived,
            None => Kept::Yes,
        },
        version: number(row, "version")?,
    })
}

fn kind(row: &dyn Row) -> Result<MediaKind, DbFault> {
    let column = "media_type";
    MediaKind::from_media_type(&row.text(column)?).ok_or(DbFault::Corrupt { column })
}

/// A file that is a picture.
pub(super) fn plain_file(row: &dyn Row) -> Result<FileRow, DbFault> {
    Ok(FileRow {
        id: parsed(row, "file_id")?,
        kind: kind(row)?,
        bytes: number(row, "bytes")?,
        mark: row.text("sha256")?,
        clip: None,
    })
}

fn part_bytes(row: &dyn Row) -> Result<NonZeroU32, DbFault> {
    let column = "part_bytes";
    NonZeroU32::new(number(row, column)?).ok_or(DbFault::Corrupt { column })
}

fn purpose(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Picture(_) => "image",
        MediaKind::Clip(_) => "video_master",
        MediaKind::Pdf => "document",
    }
}

impl<S: Sql> SqlRepos<'_, S> {
    pub(super) fn add_file(
        &self,
        file: &FileRow,
        about: Option<&Id<Person>>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO files
               (file_id, r2_key, purpose, media_type, bytes, sha256, visibility, created_at,
                person_id)
             VALUES (?1, ?1, ?6, ?2, ?3, ?4, 'staff', ?5, ?7)",
            &[
                file.id.as_str().into(),
                file.kind.media_type().into(),
                i64::from(file.bytes).into(),
                file.mark.as_str().into(),
                at(now),
                purpose(file.kind).into(),
                about.map(Id::as_str).into(),
            ],
        )?;
        Ok(())
    }
}

impl<S: Sql> MediaRepo for SqlRepos<'_, S> {
    fn list(&self) -> Result<Vec<MediaRow>, DbFault> {
        self.0.rows(
            every_medium!("WHERE archived_at IS NULL ORDER BY media_item_id DESC"),
            &[],
            media,
        )
    }

    fn get(&self, id: &Id<MediaItem>) -> Result<Option<MediaRow>, DbFault> {
        let found = self.0.rows(
            every_medium!("WHERE media_item_id = ?"),
            &[id.as_str().into()],
            media,
        )?;
        Ok(first(found))
    }

    fn of_file(&self, file: &Id<StoredFile>) -> Result<Option<MediaRow>, DbFault> {
        let found = self.0.rows(
            every_medium!("WHERE file_id = ?"),
            &[file.as_str().into()],
            media,
        )?;
        Ok(first(found))
    }

    fn add(&self, media: &MediaRow, now: Timestamp) -> Result<(), DbFault> {
        let file = &media.file;
        self.add_file(file, None, now)?;
        if let Some(clip) = file.clip {
            self.0.run(
                "INSERT INTO clips (file_id, seconds, part_bytes) VALUES (?, ?, ?)",
                &[
                    file.id.as_str().into(),
                    i64::from(clip.seconds).into(),
                    i64::from(clip.part_bytes.get()).into(),
                ],
            )?;
        }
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
        let saved = saved(changed);
        if saved == Saved::Yes {
            self.0.run(
                "DELETE FROM media_tags WHERE media_item_id = ?",
                &[media.id.as_str().into()],
            )?;
            self.0.run(
                "INSERT INTO media_tags (media_item_id, name) SELECT ?, value FROM json_each(?)",
                &[media.id.as_str().into(), as_json(&media.tags)?],
            )?;
        }
        Ok(saved)
    }

    fn small(&self, media: &Id<MediaItem>) -> Result<Option<FileRow>, DbFault> {
        let found = self.0.rows(
            "SELECT files.* FROM small_pictures JOIN files ON files.file_id = small_file_id
             WHERE media_item_id = ?",
            &[media.as_str().into()],
            plain_file,
        )?;
        Ok(first(found))
    }

    fn set_small(
        &self,
        media: &Id<MediaItem>,
        file: &FileRow,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.add_file(file, None, now)?;
        self.0.run(
            "INSERT INTO small_pictures (media_item_id, small_file_id) VALUES (?, ?)",
            &[media.as_str().into(), file.id.as_str().into()],
        )?;
        Ok(())
    }

    fn is_in_use(&self, media: &Id<MediaItem>) -> Result<bool, DbFault> {
        let sql = "SELECT 1 AS found FROM social_posts, json_each(social_posts.body_json, '$.media') AS one
             WHERE one.value = ? AND state NOT IN ('published', 'cancelled')
             UNION ALL
             SELECT 1 FROM campaign_pictures AS p JOIN campaigns AS c USING (campaign_id)
             WHERE p.media_item_id = ? AND c.state IN ('draft', 'scheduled', 'sending')
             UNION ALL
             SELECT 1 FROM auto_email_pictures WHERE media_item_id = ?
             LIMIT 1";
        let found = self.0.rows(
            sql,
            &[
                media.as_str().into(),
                media.as_str().into(),
                media.as_str().into(),
            ],
            |row| row.int("found"),
        )?;
        Ok(!found.is_empty())
    }

    fn goes_out(&self, media: &Id<MediaItem>) -> Result<bool, DbFault> {
        let sql =
            "SELECT 1 AS found FROM campaign_pictures AS p JOIN campaigns AS c USING (campaign_id)
             WHERE p.media_item_id = ? AND c.state IN ('scheduled', 'sending')
             UNION ALL
             SELECT 1 FROM auto_email_pictures AS p
               JOIN auto_emails AS a USING (studio_id, occasion)
             WHERE p.media_item_id = ? AND a.is_on = 1
             LIMIT 1";
        let found = self.0.rows(
            sql,
            &[media.as_str().into(), media.as_str().into()],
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

    fn stored(&self) -> Result<Vec<Stored>, DbFault> {
        self.0
            .rows(every_stored!("", "ORDER BY file_id"), &[], stored)
    }

    fn stored_one(&self, file: &Id<StoredFile>) -> Result<Option<Stored>, DbFault> {
        let sql = every_stored!("AND files.file_id = ?1", "WHERE file_id = ?1");
        Ok(first(self.0.rows(sql, &[file.as_str().into()], stored)?))
    }
}

fn upload(row: &dyn Row) -> Result<UploadRow, DbFault> {
    Ok(UploadRow {
        file: parsed(row, "file_id")?,
        title: row.text("title")?,
        bytes: number(row, "bytes")?,
        part_bytes: part_bytes(row)?,
        state: chosen(row, "state")?,
    })
}

impl<S: Sql> UploadRepo for SqlRepos<'_, S> {
    fn get(&self, file: &Id<StoredFile>) -> Result<Option<UploadRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM clip_uploads WHERE file_id = ?",
            &[file.as_str().into()],
            upload,
        )?;
        Ok(first(found))
    }

    fn add(&self, upload: &UploadRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO clip_uploads (file_id, title, bytes, part_bytes, state)
             VALUES (?, ?, ?, ?, ?)",
            &[
                upload.file.as_str().into(),
                upload.title.as_str().into(),
                i64::from(upload.bytes).into(),
                i64::from(upload.part_bytes.get()).into(),
                word(&upload.state)?,
            ],
        )?;
        Ok(())
    }

    fn give_up(&self, file: &Id<StoredFile>) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE clip_uploads SET state = ? WHERE file_id = ?",
            &[word(&UploadState::GivenUp)?, file.as_str().into()],
        )?;
        Ok(())
    }

    fn part(&self, file: &Id<StoredFile>, number: u32) -> Result<Option<PartRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM clip_upload_parts WHERE file_id = ? AND number = ?",
            &[file.as_str().into(), i64::from(number).into()],
            |row| {
                Ok(PartRow {
                    state: chosen(row, "state")?,
                    since: time(row, "since")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn set_part(&self, file: &Id<StoredFile>, number: u32, part: &PartRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO clip_upload_parts (file_id, number, state, since) VALUES (?, ?, ?, ?)
             ON CONFLICT (file_id, number)
             DO UPDATE SET state = excluded.state, since = excluded.since",
            &[
                file.as_str().into(),
                i64::from(number).into(),
                word(&part.state)?,
                at(part.since),
            ],
        )?;
        Ok(())
    }

    fn forget_part(&self, file: &Id<StoredFile>, number: u32) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM clip_upload_parts WHERE file_id = ? AND number = ?",
            &[file.as_str().into(), i64::from(number).into()],
        )?;
        Ok(())
    }

    fn parts_here(&self, file: &Id<StoredFile>) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS here FROM clip_upload_parts WHERE file_id = ? AND state = ?",
            &[file.as_str().into(), word(&PartState::Here)?],
            |row| number(row, "here"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn remove(&self, file: &Id<StoredFile>) -> Result<(), DbFault> {
        let file = file.as_str();
        self.0.run(
            "DELETE FROM clip_upload_parts WHERE file_id = ?",
            &[file.into()],
        )?;
        self.0
            .run("DELETE FROM clip_uploads WHERE file_id = ?", &[file.into()])?;
        Ok(())
    }
}
