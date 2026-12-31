//! The form of a backup, and how long one is kept. A backup is every table as lines of JSON,
//! packed with gzip, cut into parts and sealed. So it opens with the root key and common tools,
//! without the platform it was made on.

use std::io::{self, Write};

use flate2::Compression;
use flate2::write::{GzDecoder, GzEncoder};
use jiff::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::id::{Backup, Id};
use crate::keys::{NONCE_BYTES, Purpose, RootKey, hex};

/// Of one part, before it is sealed. Small, because others wait while one is opened.
const PART: usize = 1 << 20;
/// Unpacked at once, so a part never stands in memory as a whole.
pub const BITE: usize = 16 << 10;

/// One line of a backup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line<'a> {
    /// The rows after it are of this table.
    Table(&'a str),
    /// The columns of a row, as a JSON array.
    Row(&'a str),
}

/// What a table held.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TableSum {
    pub table: String,
    pub rows: u64,
    /// Of all its rows, in their order.
    pub sha256: String,
}

/// What a backup holds. It is written last, so a backup without one was never finished.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub backup_id: Id<Backup>,
    /// The number of migrations that the tables had seen.
    pub schema_version: u32,
    pub parts: u32,
    pub tables: Vec<TableSum>,
}

/// Counts and sums the rows of each table as they go by.
#[derive(Debug, Default)]
pub struct Tally {
    done: Vec<TableSum>,
    open: Option<(String, u64, Sha256)>,
}

impl Tally {
    pub fn add(&mut self, line: Line<'_>) {
        match (line, &mut self.open) {
            (Line::Table(name), _) => {
                self.close();
                self.open = Some((name.to_owned(), 0, Sha256::new()));
            }
            (Line::Row(row), Some((_, rows, sum))) => {
                *rows = rows.saturating_add(1);
                sum.update(row.as_bytes());
                sum.update(b"\n");
            }
            (Line::Row(_), None) => {}
        }
    }

    fn close(&mut self) {
        if let Some((table, rows, sum)) = self.open.take() {
            let sha256 = hex(&sum.finalize());
            self.done.push(TableSum {
                table,
                rows,
                sha256,
            });
        }
    }

    pub fn finish(mut self) -> Vec<TableSum> {
        self.close();
        self.done
    }
}

/// The parts of one backup are sealed for it and for their place in it.
#[derive(Clone, Copy, Debug)]
pub struct Seal<'a> {
    pub root: &'a RootKey,
    pub backup: &'a Id<Backup>,
}

impl Seal<'_> {
    pub fn close(
        &self,
        what: &str,
        plain: &[u8],
        nonce: [u8; NONCE_BYTES],
    ) -> Result<Vec<u8>, BrokenBackup> {
        let about = format!("{}/{what}", self.backup);
        let sealed = self.root.seal_bytes(Purpose::Backup, &about, plain, nonce);
        sealed.map_err(|_| BrokenBackup)
    }

    pub fn open(&self, what: &str, sealed: &[u8]) -> Result<Vec<u8>, BrokenBackup> {
        let about = format!("{}/{what}", self.backup);
        let plain = self.root.open_bytes(Purpose::Backup, &about, sealed);
        plain.map_err(|_| BrokenBackup)
    }
}

/// It was changed, cut short, or sealed with another key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrokenBackup;

impl From<io::Error> for BrokenBackup {
    fn from(_: io::Error) -> Self {
        Self
    }
}

/// Where a part or the manifest is kept, after the prefix of the backup.
pub fn part_name(number: u32) -> String {
    format!("{number:04}")
}
pub const MANIFEST: &str = "manifest";

struct Parts<'a> {
    seal: Seal<'a>,
    nonce: &'a dyn Fn() -> [u8; NONCE_BYTES],
    filling: Vec<u8>,
    sealed: Vec<Vec<u8>>,
}

impl Parts<'_> {
    fn close(&mut self) -> Result<(), BrokenBackup> {
        let number = u32::try_from(self.sealed.len()).map_err(|_| BrokenBackup)?;
        let part = self
            .seal
            .close(&part_name(number), &self.filling, (self.nonce)())?;
        self.sealed.push(part);
        self.filling.clear();
        Ok(())
    }
}

impl Write for Parts<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.filling.extend_from_slice(bytes);
        if self.filling.len() >= PART {
            self.close()
                .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Packs lines as they are read, so the rows never stand in memory as a whole.
pub struct Packer<'a>(GzEncoder<Parts<'a>>);

impl std::fmt::Debug for Packer<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Packer(..)")
    }
}

impl<'a> Packer<'a> {
    /// `nonce` answers new random bytes each time.
    pub fn new(seal: Seal<'a>, nonce: &'a dyn Fn() -> [u8; NONCE_BYTES]) -> Self {
        let parts = Parts {
            seal,
            nonce,
            filling: Vec::with_capacity(PART),
            sealed: Vec::new(),
        };
        Self(GzEncoder::new(parts, Compression::fast()))
    }

    pub fn add(&mut self, line: Line<'_>) -> Result<(), BrokenBackup> {
        match line {
            Line::Table(name) => serde_json::to_writer(&mut self.0, name).map_err(io::Error::from),
            Line::Row(row) => self.0.write_all(row.as_bytes()),
        }?;
        Ok(self.0.write_all(b"\n")?)
    }

    /// How much stands in memory by now.
    pub fn sealed_bytes(&self) -> usize {
        self.0.get_ref().sealed.iter().map(Vec::len).sum()
    }

    /// The sealed parts, in order.
    pub fn finish(self) -> Result<Vec<Vec<u8>>, BrokenBackup> {
        let mut parts = self.0.finish()?;
        parts.close()?;
        Ok(parts.sealed)
    }
}

/// The way back: takes opened parts in order, and hands out their lines.
#[derive(Debug)]
pub struct Unpacker(GzDecoder<Vec<u8>>);

impl Default for Unpacker {
    fn default() -> Self {
        Self(GzDecoder::new(Vec::new()))
    }
}

/// What can go wrong on the way: the backup itself, or what is done with a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stopped<E> {
    Broken,
    By(E),
}

impl<E> From<io::Error> for Stopped<E> {
    fn from(_: io::Error) -> Self {
        Self::Broken
    }
}

impl Unpacker {
    pub fn add<E>(
        &mut self,
        part: &[u8],
        each: &mut dyn FnMut(Line<'_>) -> Result<(), E>,
    ) -> Result<(), Stopped<E>> {
        for bite in part.chunks(BITE) {
            self.0.write_all(bite)?;
            self.hand_out(each)?;
        }
        Ok(())
    }

    /// Checks that nothing is missing at the end.
    pub fn finish<E>(
        mut self,
        each: &mut dyn FnMut(Line<'_>) -> Result<(), E>,
    ) -> Result<(), Stopped<E>> {
        self.0.try_finish()?;
        self.hand_out(each)?;
        if self.0.get_ref().is_empty() {
            Ok(())
        } else {
            Err(Stopped::Broken)
        }
    }

    /// Every whole line so far. The start of the next one stays.
    fn hand_out<E>(
        &mut self,
        each: &mut dyn FnMut(Line<'_>) -> Result<(), E>,
    ) -> Result<(), Stopped<E>> {
        let ready = self.0.get_mut();
        let Some(end) = ready.iter().rposition(|byte| *byte == b'\n') else {
            return Ok(());
        };
        let rest = ready.split_off(end.saturating_add(1));
        let lines = std::mem::replace(ready, rest);
        let lines = std::str::from_utf8(&lines).map_err(|_| Stopped::Broken)?;
        for line in lines.lines() {
            if line.starts_with('"') {
                let name: String = serde_json::from_str(line).map_err(|_| Stopped::Broken)?;
                each(Line::Table(&name)).map_err(Stopped::By)?;
            } else {
                each(Line::Row(line)).map_err(Stopped::By)?;
            }
        }
        Ok(())
    }
}

const DAYS_KEPT: i32 = 30;
const MONTHS_KEPT: i32 = 12;

/// Which of these good backups may go: 30 days are kept, and the first of each month for a year.
/// The newest never goes.
pub fn too_old<K: Clone>(backups: &[(K, Date)], today: Date) -> Vec<K> {
    let month = |day: Date| (day.year(), day.month());
    let newest = backups.iter().map(|(_, day)| *day).max();
    let is_first = |day: Date| {
        let mut same = backups.iter().map(|(_, other)| *other);
        !same.any(|other| month(other) == month(day) && other < day)
    };
    let goes = |day: Date| {
        let days = today.since(day).map_or(0, |span| span.get_days());
        let years = i32::from(today.year()).saturating_sub(i32::from(day.year()));
        let months = years
            .saturating_mul(12)
            .saturating_add(i32::from(today.month()))
            .saturating_sub(i32::from(day.month()));
        days >= DAYS_KEPT && Some(day) != newest && !(is_first(day) && months <= MONTHS_KEPT)
    };
    let old = backups.iter().filter(|(_, day)| goes(*day));
    old.map(|(backup, _)| backup.clone()).collect()
}

#[cfg(test)]
mod tests {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use jiff::civil::date;

    use super::*;

    fn root() -> RootKey {
        RootKey::read(&URL_SAFE_NO_PAD.encode([1; 32])).unwrap()
    }

    fn packed(seal: Seal<'_>, lines: &[Line<'_>]) -> Vec<Vec<u8>> {
        let mut packer = Packer::new(seal, &|| [7; NONCE_BYTES]);
        for line in lines {
            packer.add(*line).unwrap();
        }
        packer.finish().unwrap()
    }

    fn unpacked(parts: &[Vec<u8>]) -> Result<Vec<String>, Stopped<()>> {
        let mut lines = Vec::new();
        let mut each = |line: Line<'_>| {
            lines.push(format!("{line:?}"));
            Ok(())
        };
        let mut unpacker = Unpacker::default();
        for part in parts {
            unpacker.add(part, &mut each)?;
        }
        unpacker.finish(&mut each)?;
        Ok(lines)
    }

    #[test]
    fn what_was_packed_comes_out_again_and_only_as_a_whole() {
        let (root, backup) = (root(), Id::example(1));
        let seal = Seal {
            root: &root,
            backup: &backup,
        };
        // Hashes do not pack well, so there is more than one part.
        let rows: Vec<_> = (0..45_000_u32)
            .map(|n| format!("[\"{}\"]", hex(&Sha256::digest(n.to_be_bytes()))))
            .collect();
        let mut lines = vec![Line::Table("people")];
        lines.extend(rows.iter().map(|row| Line::Row(row)));
        lines.push(Line::Table("empty"));
        let sealed = packed(seal, &lines);
        assert_eq!(sealed.len(), 2);

        let open = |place: u32, part: &[u8]| seal.open(&part_name(place), part);
        let parts = [open(0, &sealed[0]).unwrap(), open(1, &sealed[1]).unwrap()];
        let wanted: Vec<_> = lines.iter().map(|line| format!("{line:?}")).collect();
        assert_eq!(unpacked(&parts), Ok(wanted));
        assert_eq!(unpacked(&parts[..1]), Err(Stopped::Broken));

        assert_eq!(open(1, &sealed[0]), Err(BrokenBackup), "in another place");
        let mut changed = sealed[0].clone();
        changed[100] ^= 1;
        assert_eq!(open(0, &changed), Err(BrokenBackup));
        let other = Id::example(2);
        let other = Seal {
            backup: &other,
            ..seal
        };
        assert_eq!(other.open(&part_name(0), &sealed[0]), Err(BrokenBackup));
    }

    #[test]
    fn a_tally_sums_each_table_by_itself() {
        let tally = |lines: &[Line<'_>]| {
            let mut tally = Tally::default();
            for line in lines {
                tally.add(*line);
            }
            tally.finish()
        };
        let (a, b) = (Line::Table("a"), Line::Table("b"));
        let sums = tally(&[a, Line::Row("[1]"), Line::Row("[2]"), b]);
        let rows: Vec<_> = sums.iter().map(|sum| (&*sum.table, sum.rows)).collect();
        assert_eq!(rows, [("a", 2), ("b", 0)]);
        let turned = tally(&[a, Line::Row("[2]"), Line::Row("[1]"), b]);
        assert_ne!(sums[0].sha256, turned[0].sha256);
        assert_eq!(sums[1], turned[1]);
    }

    #[test]
    fn thirty_days_are_kept_and_the_first_of_each_month_for_a_year() {
        let today = date(2027, 6, 15);
        let mut day = date(2026, 1, 1);
        let mut backups = Vec::new();
        while day <= today {
            backups.push((day, day));
            day = day.tomorrow().unwrap();
        }
        let gone = too_old(&backups, today);
        let kept: Vec<_> = backups
            .iter()
            .map(|(day, _)| *day)
            .filter(|day| !gone.contains(day))
            .collect();
        assert_eq!(kept.len(), 12 + 30);
        assert_eq!(kept[0], date(2026, 6, 1));
        assert_eq!(kept[11], date(2027, 5, 1));
        assert_eq!(kept[12], date(2027, 5, 17));
    }

    #[test]
    fn the_newest_stays_however_old_it_is() {
        let backups = [(1, date(2020, 1, 1)), (2, date(2020, 1, 2))];
        assert_eq!(too_old(&backups, date(2027, 1, 1)), [1]);
    }
}
