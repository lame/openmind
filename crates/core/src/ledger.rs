//! The ledger of every change that is kept with another company (`docs/design/31-ledger.md`): what
//! its lines say, and the form of its files.
//!
//! A generation is one unbroken row of files. Each holds the hash of the one before, so none can be
//! missing or stand in another place without being noticed.

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;

use crate::backup::{BrokenBackup, Change, Line};
use crate::id::{Backup, Generation, Id};
use crate::keys::{NONCE_BYTES, Purpose, RootKey};
use crate::signed::digest_hex;

pub mod chain;

/// The form of a file. Another one needs another number.
const FORM: u8 = 1;
/// How long nobody can remove a file. Time enough to notice that something is wrong.
pub const LOCKED_FOR: SignedDuration = SignedDuration::from_hours(90 * 24);
/// Without a change, a file without lines says so often that the sender is there.
pub const SIGN_OF_LIFE: SignedDuration = SignedDuration::from_hours(1);
/// Between two full copies. The backup of each night is never exactly a day later than the last.
pub const COPY_EVERY: SignedDuration = SignedDuration::from_hours(7 * 24 - 12);

/// What the other company has to do for us, and has to refuse us.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LedgerRule {
    /// A file with a lock arrives, and can be read.
    TakesFiles,
    /// It takes no file that could replace another one.
    EachNameOnce,
    /// It takes no file without a lock.
    OnlyLocked,
    /// It takes no lock that is much longer than ours.
    NoLongerLock,
    /// What was marked as replaced can still be read.
    MarkedStays,
    /// Our key removes nothing for good.
    NothingRemoved,
    /// What was marked goes for good after 90 days, and nothing else does.
    MarkedGoesLater,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RuleHolds {
    Yes,
    No,
    /// It gave no answer that says so.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TriedRule {
    pub rule: LedgerRule,
    pub holds: RuleHolds,
}

/// The place where a reader begins, or has come to: the last line of a change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub number: i64,
    /// Tells it from any other with its number, also after the database went back in time.
    pub mark: String,
}

/// What a line of the ledger says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Row {
        table: String,
        change: Change,
    },
    /// A step of the migrations ran here. Whoever reads this runs the same one.
    Step {
        name: String,
        sha256: String,
    },
    /// Nothing before this line counts any more.
    Begin,
    /// The change is whole.
    End(Mark),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub at_ms: i64,
    pub mark: String,
    /// Nobody knows who wrote it, because it did not go through our own code.
    pub is_by_hand: bool,
}

/// The first line of a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Head {
    form: u8,
    pub generation: Id<Generation>,
    /// Which file of its generation this is. The first is nought.
    pub place: u64,
    /// What [`digest_hex`] makes of the file before, as it was sent.
    pub before: Option<String>,
    pub made_at: Timestamp,
}

impl Head {
    pub fn new(
        (generation, place): (Id<Generation>, u64),
        before: Option<String>,
        made_at: Timestamp,
    ) -> Self {
        Self {
            form: FORM,
            generation,
            place,
            before,
            made_at,
        }
    }

    fn name(&self) -> String {
        file_name(&self.generation, self.place)
    }
}

/// Where the files with the changes are kept. Their names sort by their place.
pub fn changes_folder(generation: &Id<Generation>) -> String {
    format!("{generation}/changes/")
}

pub fn file_name(generation: &Id<Generation>, place: u64) -> String {
    format!("{}{place:012}", changes_folder(generation))
}

/// Where a full copy is kept: a backup, in the same parts.
pub fn copy_folder(generation: &Id<Generation>, backup: &Id<Backup>) -> String {
    format!("{generation}/full/{backup}/")
}

/// Where the notes are kept of who was deleted. They belong to no generation.
pub const NOTES: &str = "erasures/";

/// Where the uploaded files of a company are kept, each part under the name that it has in our own
/// bucket. They belong to no generation either, because they never change.
pub fn files_folder(company: &str) -> String {
    format!("files/{company}/")
}

/// Seals a part of an uploaded file. It opens only under this name.
pub fn close_part(
    root: &RootKey,
    name: &str,
    bytes: &[u8],
    nonce: [u8; NONCE_BYTES],
) -> Result<Vec<u8>, BrokenBackup> {
    let sealed = root.seal_bytes(Purpose::Ledger, name, bytes, nonce);
    sealed.map_err(|_| BrokenBackup)
}

pub fn open_part(root: &RootKey, name: &str, sealed: &[u8]) -> Result<Vec<u8>, BrokenBackup> {
    let bytes = root.open_bytes(Purpose::Ledger, name, sealed);
    bytes.map_err(|_| BrokenBackup)
}

/// The generation that a file belongs to. `None` if it is one of none, such as a note.
pub fn generation_of(name: &str) -> Option<Id<Generation>> {
    name.split_once('/')?.0.parse().ok()
}

/// The place that this name gives a file with changes.
pub fn place_of(generation: &Id<Generation>, name: &str) -> Option<u64> {
    let place = name.strip_prefix(&changes_folder(generation))?;
    place.parse().ok()
}

/// The end of a change or a step, as it is written.
#[derive(Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Written {
    End {
        end: i64,
        at: i64,
        mark: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        by_hand: bool,
    },
    Step {
        step: String,
        sha256: String,
    },
}

const OWN: [&str; 2] = ["{\"end\":", "{\"step\":"];

fn json(value: &impl Serialize) -> Result<String, BrokenBackup> {
    serde_json::to_string(value).map_err(|_| BrokenBackup)
}

fn text(number: i64, said: &Said) -> Result<String, BrokenBackup> {
    match said {
        Said::Row { table, change } => Ok(Line::Change { table, change }.text()?.into_owned()),
        Said::Step { name, sha256 } => json(&Written::Step {
            step: name.clone(),
            sha256: sha256.clone(),
        }),
        Said::End(mark) => json(&Written::End {
            end: number,
            at: mark.at_ms,
            mark: mark.mark.clone(),
            by_hand: mark.is_by_hand,
        }),
        // After it a generation begins, so it stands in none.
        Said::Begin => Err(BrokenBackup),
    }
}

/// Packs and seals a file. The same lines with another nonce make another file.
pub fn close(
    root: &RootKey,
    head: &Head,
    lines: &[(i64, Said)],
    nonce: [u8; NONCE_BYTES],
) -> Result<Vec<u8>, BrokenBackup> {
    let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
    packed.write_all(json(head)?.as_bytes())?;
    for (number, said) in lines {
        packed.write_all(b"\n")?;
        packed.write_all(text(*number, said)?.as_bytes())?;
    }
    let sealed = root.seal_bytes(Purpose::Ledger, &head.name(), &packed.finish()?, nonce);
    sealed.map_err(|_| BrokenBackup)
}

/// A file that was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    pub head: Head,
    /// The ends have their number, and the others none.
    pub lines: Vec<(Option<i64>, Said)>,
    /// What the head of the next one has to name.
    pub sha256: String,
}

/// Opens the file with this name. It is broken if it was made for another one.
pub fn open(root: &RootKey, name: &str, sealed: &[u8]) -> Result<Opened, BrokenBackup> {
    let packed = root.open_bytes(Purpose::Ledger, name, sealed);
    let packed = packed.map_err(|_| BrokenBackup)?;
    let mut all = String::new();
    GzDecoder::new(packed.as_slice()).read_to_string(&mut all)?;
    let mut texts = all.lines();
    let head = texts.next().ok_or(BrokenBackup)?;
    let head: Head = serde_json::from_str(head).map_err(|_| BrokenBackup)?;
    if head.form != FORM || head.name() != name {
        return Err(BrokenBackup);
    }
    let lines = texts.map(read);
    Ok(Opened {
        head,
        lines: lines.collect::<Result<_, _>>()?,
        sha256: digest_hex(sealed),
    })
}

fn read(text: &str) -> Result<(Option<i64>, Said), BrokenBackup> {
    if !OWN.iter().any(|start| text.starts_with(start)) {
        let row = Line::read(text, |line| match line {
            Line::Change { table, change } => Some(Said::Row {
                table: table.to_owned(),
                change: change.clone(),
            }),
            Line::Table { .. } | Line::Row(_) | Line::Stock { .. } => None,
        });
        return row?.map(|row| (None, row)).ok_or(BrokenBackup);
    }
    let written = serde_json::from_str(text).map_err(|_| BrokenBackup)?;
    Ok(match written {
        Written::End {
            end,
            at,
            mark,
            by_hand,
        } => {
            let mark = Mark {
                at_ms: at,
                mark,
                is_by_hand: by_hand,
            };
            (Some(end), Said::End(mark))
        }
        Written::Step { step, sha256 } => (None, Said::Step { name: step, sha256 }),
    })
}

#[cfg(test)]
mod tests {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    use super::*;

    fn root(byte: u8) -> RootKey {
        RootKey::read(&URL_SAFE_NO_PAD.encode([byte; 32])).unwrap()
    }

    fn head(place: u64) -> Head {
        let generation = Id::example(1);
        Head::new((generation, place), None, Timestamp::UNIX_EPOCH)
    }

    fn lines() -> Vec<(i64, Said)> {
        let text = str::to_owned;
        let row = |change| Said::Row {
            table: text("people"),
            change,
        };
        let end = |is_by_hand| {
            Said::End(Mark {
                at_ms: 5,
                mark: text("AB"),
                is_by_hand,
            })
        };
        let changes = [
            Change::Put {
                was: None,
                row: text(r#"[["Ana\n"]]"#),
            },
            Change::Rest {
                key: text("[1]"),
                part: 2,
                text: text("\u{1}\"\n{\"end\":"),
            },
            Change::Gone { key: text("[1]") },
        ];
        let step = Said::Step {
            name: text("later"),
            sha256: text("00"),
        };
        let all = changes.map(row).into_iter();
        let all = all.chain([end(false), step, end(true)]);
        (7..).zip(all).collect()
    }

    #[test]
    fn a_file_says_what_was_put_into_it_and_opens_only_in_its_place() {
        let (head, lines) = (head(3), lines());
        let sealed = close(&root(1), &head, &lines, [7; NONCE_BYTES]).unwrap();
        let name = file_name(&head.generation, 3);
        assert!(name.ends_with("/changes/000000000003"));
        let opened = open(&root(1), &name, &sealed).unwrap();
        let of_ends = lines.into_iter().map(|(number, said)| {
            let is_end = matches!(said, Said::End(_));
            (is_end.then_some(number), said)
        });
        assert_eq!(opened.lines, of_ends.collect::<Vec<_>>());
        assert_eq!(
            (opened.head, opened.sha256),
            (head.clone(), digest_hex(&sealed))
        );

        let other = file_name(&head.generation, 4);
        assert_eq!(open(&root(1), &other, &sealed), Err(BrokenBackup));
        assert_eq!(open(&root(2), &name, &sealed), Err(BrokenBackup));
        let cut = &sealed[..sealed.len() - 1];
        assert_eq!(open(&root(1), &name, cut), Err(BrokenBackup));
    }

    #[test]
    fn a_sign_of_life_has_no_lines_and_is_never_the_same_twice() {
        let [one, two] = [1, 2].map(|nonce| {
            let nonce = [nonce; NONCE_BYTES];
            close(&root(1), &head(0), &[], nonce).unwrap()
        });
        assert_ne!(one, two);
        let opened = open(&root(1), &file_name(&Id::example(1), 0), &one).unwrap();
        assert_eq!(opened.lines, []);
    }

    #[test]
    fn what_begins_anew_stands_in_no_file() {
        let begin = [(1, Said::Begin)];
        let closed = close(&root(1), &head(0), &begin, [1; NONCE_BYTES]);
        assert_eq!(closed, Err(BrokenBackup));
    }

    #[test]
    fn the_names_sort_by_their_place() {
        let generation = Id::example(1);
        let names = [9, 10, 999_999_999_999].map(|place| file_name(&generation, place));
        assert!(names.is_sorted());
    }
}
