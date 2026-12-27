//! Which files a connected drive has from us.

use openmind_core::id::{Connection, Id};
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::linked::{FolderFile, FolderFileRepo};

use super::SqlRepos;
use crate::columns::{at, maybe_at, maybe_time, time};

impl<S: Sql> FolderFileRepo for SqlRepos<'_, S> {
    fn in_folder(&self, id: &Id<Connection>) -> Result<Vec<FolderFile>, DbFault> {
        self.0.rows(
            "SELECT * FROM folder_files WHERE connection_id = ? ORDER BY file_key",
            &[id.as_str().into()],
            |row| {
                Ok(FolderFile {
                    key: row.text("file_key")?,
                    file: row.maybe_text("outside_file")?,
                    content_hash: row.text("content_hash")?,
                    is_final: row.int("is_final")? == 1,
                    checked_at: time(row, "checked_at")?,
                    refused_at: maybe_time(row, "refused_at")?,
                })
            },
        )
    }

    fn put_in_folder(&self, id: &Id<Connection>, file: &FolderFile) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO folder_files (connection_id, file_key, outside_file, content_hash,
               is_final, checked_at, refused_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (connection_id, file_key) DO UPDATE SET
               outside_file = excluded.outside_file, content_hash = excluded.content_hash,
               is_final = excluded.is_final, checked_at = excluded.checked_at,
               refused_at = excluded.refused_at",
            &[
                id.as_str().into(),
                file.key.as_str().into(),
                file.file.as_deref().into(),
                file.content_hash.as_str().into(),
                i64::from(file.is_final).into(),
                at(file.checked_at),
                maybe_at(file.refused_at),
            ],
        )?;
        Ok(())
    }

    fn forget_folder(&self, id: &Id<Connection>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM folder_files WHERE connection_id = ?",
            &[id.as_str().into()],
        )?;
        Ok(())
    }
}
