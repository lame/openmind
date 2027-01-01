//! The form of a backup, and how long one is kept. A backup is every table as lines of JSON,
//! packed with gzip, cut into parts and sealed. So it opens with the root key and common tools,
//! without the platform it was made on.
//!
//! The tables are read a little at a time while the studio goes on working. So between the rows
//! stand the changes that happened meanwhile, in their order. Whoever does them again in that order
//! has every table as it was at the end.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::io::{self, Write};

use flate2::Compression;
use flate2::write::{GzDecoder, GzEncoder};
use jiff::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};

use crate::id::{Backup, Id};
use crate::keys::{NONCE_BYTES, Purpose, RootKey, hex};
use crate::ledger::Place;

/// Of one part, before it is sealed. Small, because others wait while one is opened.
const PART: usize = 1 << 20;
/// Unpacked at once, so a part never stands in memory as a whole.
pub const BITE: usize = 64 << 10;

/// The form that [`Line`] describes. Another one needs another number.
pub const FORM: u8 = 2;

/// What happened to one row. A key is a JSON array. A row is one too, of arrays of its columns in
/// groups of thirty, and where a text was long it has only the beginning.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    /// The row as it is now. `was` is its key from before, if that changed.
    Put {
        was: Option<String>,
        row: String,
    },
    /// More of a long text, which goes on from what is there. `part` is the place of its column.
    Rest {
        key: String,
        part: usize,
        text: String,
    },
    Gone {
        key: String,
    },
}

/// One line of a backup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line<'a> {
    /// The rows after it are of this table. `form` is a JSON object with its name and columns.
    Table { name: &'a str, form: &'a str },
    /// A row of the table before it, in the form of [`Change::Put`].
    Row(&'a str),
    /// A row of any table changed meanwhile, or more is said of the one before.
    Change { table: &'a str, change: &'a Change },
    /// After all lines before this one, the next rows of the table sum up to this. They go on where
    /// the line before about this table ended.
    Stock { table: &'a str, stock: &'a Stock },
}

/// What some rows of a table hold at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stock {
    pub rows: u32,
    /// From the length and the beginning of every text, and from every number.
    pub sum: i64,
    /// The key of the last of these rows. `None` if no row comes after them.
    pub until: Option<String>,
}

/// A change or the head of a table, as it is written.
#[derive(Default, Serialize, Deserialize)]
struct Written<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    table: Option<String>,
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    of: Option<String>,
    #[serde(borrow, skip_serializing_if = "Option::is_none")]
    was: Option<&'a RawValue>,
    #[serde(borrow, skip_serializing_if = "Option::is_none")]
    put: Option<&'a RawValue>,
    #[serde(borrow, skip_serializing_if = "Option::is_none")]
    gone: Option<&'a RawValue>,
    #[serde(borrow, skip_serializing_if = "Option::is_none")]
    at: Option<&'a RawValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    part: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rows: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sum: Option<i64>,
    #[serde(borrow, skip_serializing_if = "Option::is_none")]
    until: Option<&'a RawValue>,
}

fn raw(json: &str) -> Result<Option<&RawValue>, BrokenBackup> {
    serde_json::from_str(json)
        .map(Some)
        .map_err(|_| BrokenBackup)
}

impl<'a> Written<'a> {
    fn of(table: &str, change: &'a Change) -> Result<Self, BrokenBackup> {
        let mut written = Self {
            of: Some(table.to_owned()),
            ..Self::default()
        };
        match change {
            Change::Put { was, row } => {
                written.was = was.as_deref().map_or(Ok(None), raw)?;
                written.put = raw(row)?;
            }
            Change::Rest { key, part, text } => {
                written.at = raw(key)?;
                written.part = Some(*part);
                written.rest = Some(text.clone());
            }
            Change::Gone { key } => written.gone = raw(key)?,
        }
        Ok(written)
    }

    fn change(self) -> Option<(String, Change)> {
        let text = |json: &RawValue| json.get().to_owned();
        let change = match (self.put, self.gone, self.at) {
            (Some(row), None, None) => Change::Put {
                was: self.was.map(text),
                row: text(row),
            },
            (None, Some(key), None) => Change::Gone { key: text(key) },
            (None, None, Some(key)) => Change::Rest {
                key: text(key),
                part: self.part?,
                text: self.rest?,
            },
            _ => return None,
        };
        Some((self.of?, change))
    }
}

impl Line<'_> {
    /// As it stands in a backup, without the end of the line.
    pub fn text(&self) -> Result<Cow<'_, str>, BrokenBackup> {
        Ok(match self {
            Self::Table { form, .. } => Cow::Borrowed(form),
            Self::Row(row) => Cow::Borrowed(row),
            Self::Change { table, change } => {
                let written = Written::of(table, change)?;
                let text = serde_json::to_string(&written);
                text.map_err(|_| BrokenBackup)?.into()
            }
            Self::Stock { table, stock } => {
                let text = serde_json::to_string(&Written {
                    of: Some((*table).to_owned()),
                    rows: Some(stock.rows),
                    sum: Some(stock.sum),
                    until: stock.until.as_deref().map_or(Ok(None), raw)?,
                    ..Written::default()
                });
                text.map_err(|_| BrokenBackup)?.into()
            }
        })
    }

    /// Reads such a text and hands it on.
    pub fn read<T>(text: &str, each: impl FnOnce(Line<'_>) -> T) -> Result<T, BrokenBackup> {
        if text.starts_with('[') {
            return Ok(each(Line::Row(text)));
        }
        let mut written: Written<'_> = serde_json::from_str(text).map_err(|_| BrokenBackup)?;
        if let Some(name) = written.table.take() {
            return Ok(each(Line::Table {
                name: &name,
                form: text,
            }));
        }
        if let (Some(table), Some(rows), Some(sum)) = (&written.of, written.rows, written.sum) {
            let until = written.until.map(|key| key.get().to_owned());
            let stock = &Stock { rows, sum, until };
            return Ok(each(Line::Stock { table, stock }));
        }
        let (table, change) = written.change().ok_or(BrokenBackup)?;
        Ok(each(Line::Change {
            table: &table,
            change: &change,
        }))
    }
}

/// What a table held.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TableSum {
    pub table: String,
    /// How many it held shortly before the last line.
    pub rows: u64,
    /// Of every line about it, in their order.
    pub sha256: String,
}

/// What a backup holds. It is written last, so a backup without one was never finished.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Nought is the one from before the first release, which nobody reads any more.
    #[serde(default)]
    pub form: u8,
    pub backup_id: Id<Backup>,
    /// The number of migrations that the tables had seen.
    pub schema_version: u32,
    pub parts: u32,
    pub tables: Vec<TableSum>,
    /// The last line of the ledger that it took in. What comes after it in the ledger is newer.
    #[serde(default)]
    pub until: Option<Place>,
    /// Made from the ledger, to show an earlier moment. So it says nothing about what is there now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_rebuilt: bool,
    /// Whose data it is. A new installation with the same root key has another one.
    #[serde(default)]
    pub company: Option<String>,
}

#[derive(Debug, Default)]
struct Summed {
    sha256: Sha256,
    rows: u64,
    is_whole: bool,
}

/// Sums what is said about each table as it goes by.
#[derive(Debug, Default)]
pub struct Tally {
    sums: BTreeMap<String, Summed>,
    open: String,
}

impl Tally {
    pub fn add(&mut self, line: Line<'_>) -> Result<(), BrokenBackup> {
        let text = line.text()?;
        let table = match line {
            Line::Table { name, .. } => {
                name.clone_into(&mut self.open);
                name
            }
            Line::Row(_) => &self.open,
            Line::Change { table, .. } | Line::Stock { table, .. } => table,
        };
        if !self.sums.contains_key(table) {
            self.sums.insert(table.to_owned(), Summed::default());
        }
        if let Some(sum) = self.sums.get_mut(table) {
            if let Line::Stock { stock, .. } = line {
                sum.rows = sum.rows.saturating_add(stock.rows.into());
                sum.is_whole = stock.until.is_none();
            }
            sum.sha256.update(text.as_bytes());
            sum.sha256.update(b"\n");
        }
        Ok(())
    }

    /// Broken if the rows of some table were never counted, because then it has no end.
    pub fn finish(self) -> Result<Vec<TableSum>, BrokenBackup> {
        let sums = self.sums.into_iter();
        let sums = sums.map(|(table, sum)| {
            sum.is_whole.then_some(()).ok_or(BrokenBackup)?;
            Ok(TableSum {
                table,
                rows: sum.rows,
                sha256: hex(&sum.sha256.finalize()),
            })
        });
        sums.collect()
    }
}

/// What tables truly hold, row by row in the order of their keys. Unlike [`Tally`] it is the same for
/// two copies that came about in different ways.
#[derive(Debug, Default)]
pub struct Contents(BTreeMap<String, Sha256>);

impl Contents {
    /// A table without a row counts too.
    pub fn open(&mut self, table: &str) {
        self.0.entry(table.to_owned()).or_default();
    }

    /// The next rows of a table, or more of its last one.
    pub fn add(&mut self, table: &str, text: &str) {
        let sum = self.0.entry(table.to_owned()).or_default();
        sum.update(text.as_bytes());
        sum.update(b"\n");
    }

    /// The tables that are not the same in both.
    pub fn differ(self, other: Self) -> Vec<String> {
        let sums = |all: Self| -> BTreeMap<_, _> {
            let all = all.0.into_iter();
            all.map(|(table, sum)| (table, sum.finalize())).collect()
        };
        let (one, other) = (sums(self), sums(other));
        let all: std::collections::BTreeSet<_> = one.keys().chain(other.keys()).collect();
        let differ = all
            .into_iter()
            .filter(|table| one.get(*table) != other.get(*table));
        differ.cloned().collect()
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
    number: u32,
    sealed: Vec<Vec<u8>>,
}

impl Parts<'_> {
    fn close(&mut self) -> Result<(), BrokenBackup> {
        let name = part_name(self.number);
        let part = self.seal.close(&name, &self.filling, (self.nonce)())?;
        self.number = self.number.checked_add(1).ok_or(BrokenBackup)?;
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
            number: 0,
            sealed: Vec::new(),
        };
        Self(GzEncoder::new(parts, Compression::fast()))
    }

    pub fn add(&mut self, line: Line<'_>) -> Result<(), BrokenBackup> {
        self.0.write_all(line.text()?.as_bytes())?;
        Ok(self.0.write_all(b"\n")?)
    }

    /// Hands over the parts that are sealed by now, so that they need not stand in memory.
    pub fn sealed(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.0.get_mut().sealed)
    }

    /// The sealed parts that were not handed over yet, in order.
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
            let went = Line::read(line, &mut *each).map_err(|_| Stopped::Broken)?;
            went.map_err(Stopped::By)?;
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

    fn head(name: &'static str) -> Line<'static> {
        let form = match name {
            "people" => r#"{"table":"people","columns":["id"]}"#,
            "a" => r#"{"table":"a"}"#,
            "b" => r#"{"table":"b"}"#,
            _ => r#"{"table":"empty"}"#,
        };
        Line::Table { name, form }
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
        let (people, empty) = (head("people"), head("empty"));
        let change = Change::Rest {
            key: "[3]".to_owned(),
            part: 31,
            text: "\u{1}\"\n".to_owned(),
        };
        let mut lines = vec![people];
        lines.extend(rows.iter().map(|row| Line::Row(row)));
        lines.push(Line::Change {
            table: "people",
            change: &change,
        });
        lines.push(empty);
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
    fn every_line_is_read_as_it_was_written() {
        let text = |text: &str| text.to_owned();
        for change in [
            Change::Put {
                was: None,
                row: text(r#"[["a\n",1],[null]]"#),
            },
            Change::Put {
                was: Some(text("[1]")),
                row: text("[[2]]"),
            },
            Change::Gone {
                key: text(r#"["x",1]"#),
            },
        ] {
            let line = Line::Change {
                table: "people",
                change: &change,
            };
            let written = line.text().unwrap();
            assert!(!written.contains('\n'));
            assert_eq!(Line::read(&written, |read| read == line), Ok(true));
        }
        for until in [None, Some(text(r#"["x",1]"#))] {
            let stock = &Stock {
                rows: 3,
                sum: -5,
                until,
            };
            let count = Line::Stock { table: "a", stock };
            let written = count.text().unwrap();
            assert_eq!(Line::read(&written, |read| read == count), Ok(true));
        }
        for broken in [
            r#"{"in":"a","rows":1}"#,
            r#"{"in":"a"}"#,
            r#"{"put":[1]}"#,
            "people",
            r#""people""#,
            "{",
        ] {
            assert_eq!(Line::read(broken, |_| ()), Err(BrokenBackup), "{broken}");
        }
    }

    #[test]
    fn a_tally_sums_each_table_by_itself() {
        let gone = Change::Gone {
            key: "[1]".to_owned(),
        };
        let later = Line::Change {
            table: "a",
            change: &gone,
        };
        let (two, none) = (
            Stock {
                rows: 2,
                ..Stock::default()
            },
            Stock::default(),
        );
        let count = |table| Line::Stock {
            table,
            stock: if table == "a" { &two } else { &none },
        };
        let tally = |lines: &[Line<'_>]| {
            let mut tally = Tally::default();
            for line in lines.iter().chain(&[count("a"), count("b")]) {
                tally.add(*line).unwrap();
            }
            tally.finish().unwrap()
        };
        let (a, b) = (head("a"), head("b"));
        let sums = tally(&[a, Line::Row("[1]"), Line::Row("[2]"), b, later]);
        let rows: Vec<_> = sums.iter().map(|sum| (&*sum.table, sum.rows)).collect();
        assert_eq!(rows, [("a", 2), ("b", 0)]);
        for other in [
            tally(&[a, Line::Row("[2]"), Line::Row("[1]"), b, later]),
            tally(&[a, Line::Row("[1]"), Line::Row("[2]"), b]),
        ] {
            assert_ne!(sums[0].sha256, other[0].sha256);
            assert_eq!(sums[1], other[1]);
        }
        let more = &Stock {
            until: Some("[1]".to_owned()),
            ..two.clone()
        };
        let mut open = Tally::default();
        let begun = Line::Stock {
            table: "a",
            stock: more,
        };
        open.add(begun).unwrap();
        open.add(count("a")).unwrap();
        open.add(begun).unwrap();
        assert_eq!(open.finish(), Err(BrokenBackup), "more rows were to come");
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
