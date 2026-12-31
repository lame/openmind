//! How far an import is, and what comes next. Each step is one short piece of work, so a studio that
//! is open meanwhile stays quick.

use std::collections::BTreeSet;

use jiff::Timestamp;
use jiff::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::columns::Columns;
use super::csv::{self, CsvFault, Rest};
use super::fetch::Fetch;
use super::read::Writing;
use super::{ImportPart, Verdict};
use crate::business::Business;
use crate::id::{Id, Membership, StoredFile};
use crate::money::Cents;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportState {
    /// Nothing of it is in the studio's own data.
    Open,
    /// It is, and the old system still runs the studio, or some lines of its business.
    Applied,
    /// All of the studio runs on Openmind.
    Moved,
    Undone,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Reads the old system directly, one question after the other.
    Fetch(Fetch),
    /// Reads the next rows of a file.
    Read {
        file: Id<StoredFile>,
        at: u64,
    },
    /// Finds what is not in the files any more.
    Sweep,
    /// Finds out what will become of each row.
    Check,
    /// Takes apart what the last apply put together, because bookings are paid anew after each.
    Prepare,
    Apply,
    /// Gives each membership the days that are paid.
    Lay {
        after: Option<Id<Membership>>,
    },
    /// Finds the pass that each booking to come was paid with. After the class with this place.
    Pay {
        after: Option<String>,
    },
    /// Answers what the old system answered since the last reading.
    Practise,
    /// The studio changes over.
    Switch,
    Undo,
}

/// What a file is about, as a person confirmed it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub part: ImportPart,
    /// Which column holds what, from 0.
    pub columns: Columns,
    pub writing: Writing,
}

/// The start of a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Head {
    pub separator: u8,
    /// Where the rows begin.
    pub starts: u64,
    pub headers: Vec<String>,
    pub sample: Vec<Vec<String>>,
}

/// A quick reading of some classes, for the notices that spoke of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Soon {
    /// When the quick reading began, then when it ended.
    pub at: Timestamp,
    /// When the quick reading began.
    pub began_at: Timestamp,
    pub round: u32,
    /// The classes of which the bookings were answered.
    pub classes: Vec<String>,
    /// The classes that did not fit, each with its first `heard_at`.
    #[serde(default)]
    pub left: Vec<(String, Timestamp)>,
    /// What it found comes over without a person.
    pub goes_on: bool,
    /// The day of the studio that the questions are counted on.
    pub day: Date,
    /// How many questions quick readings asked on that day.
    pub asked: u32,
    /// Whether a person's step took over from it, so it no longer runs.
    #[serde(default)]
    pub is_over: bool,
    /// Whether it stopped before it ended, so its rows were not looked at.
    #[serde(default)]
    pub stopped: bool,
}

/// The last time that the old system was read directly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fetched {
    pub at: Timestamp,
    pub round: u32,
    /// What it said everything of.
    pub covers: Vec<ImportPart>,
    /// When the reading began. `None` for one kept before it was written down.
    #[serde(default)]
    pub began_at: Option<Timestamp>,
    /// What it found comes over without a person.
    pub goes_on: bool,
    /// The last quick reading, which does not move the daily one.
    #[serde(default)]
    pub soon: Option<Soon>,
}

/// What a person signed before the switch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedOff {
    /// Since when the old system charges nobody.
    pub autopay_off_on: Option<Date>,
    /// Why what differs may stay so.
    pub note: Option<String>,
    /// The lines of business that change over now. `None`: all that still follow.
    #[serde(default)]
    pub lines: Option<BTreeSet<Business>>,
}

const SAMPLE_ROWS: usize = 20;

/// Reads the start of a file: the first row that has more than one cell names the columns, because
/// many reports begin with a title.
pub fn read_head(bytes: &[u8], rest: Rest) -> Result<Head, CsvFault> {
    let mut starts = csv::mark_length(bytes);
    let mut one_cell = None;
    // A title has no separator, so it tells nothing about it.
    while let Some(piece) = bytes.get(starts..).filter(|piece| !piece.is_empty()) {
        // The next line that says something shows the separator.
        let blank = piece.iter().take_while(|byte| b"\r\n".contains(byte));
        let blank = blank.count();
        let piece = piece.get(blank..).unwrap_or_default();
        starts = starts.saturating_add(blank);
        let separator = csv::separator(piece);
        let first = csv::rows(piece, separator, 1, rest)?;
        let Some(headers) = first.rows.into_iter().next() else {
            break;
        };
        let after = starts.saturating_add(first.used);
        let filled = headers.iter().filter(|cell| !cell.trim().is_empty());
        let (count, is_only) = (filled.count(), headers.len() == 1);
        let head = |sample| Head {
            separator,
            starts: u64::try_from(after).unwrap_or(u64::MAX),
            headers,
            sample,
        };
        if count > 1 {
            let piece = bytes.get(after..).unwrap_or_default();
            let sample = csv::rows(piece, separator, SAMPLE_ROWS, rest)?.rows;
            return Ok(head(sample));
        }
        if is_only && count == 1 && one_cell.is_none() {
            one_cell = Some(head(Vec::new()));
        }
        starts = after;
    }
    one_cell.ok_or(CsvFault::NotText)
}

/// How many of a part have a verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Count {
    pub part: ImportPart,
    pub verdict: Verdict,
    pub rows: u32,
    /// How many of them have something that a person should look at.
    pub troubled: u32,
}

/// Something that must be the same on both sides before the switch.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    People,
    /// In cents.
    Credit,
    GiftCards,
    PassVisits,
    Memberships,
    /// The sum of the next bills.
    NextBills,
    Bookings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Compared {
    pub measure: Measure,
    /// By the files of the old system, without what is over.
    pub theirs: i64,
    pub ours: i64,
}

impl Compared {
    pub fn is_off(&self) -> bool {
        self.theirs != self.ours
    }
}

/// What a pass is still worth: what the source says, or an equal share of its price for each visit
/// left. `None` when neither is known.
pub fn value_left(
    said: Option<Cents>,
    price: Option<Cents>,
    left: Option<u32>,
    total: Option<u32>,
) -> Option<Cents> {
    let share = || {
        let (left, total) = (left?, total?);
        let is_sound = total > 0 && left <= total;
        price
            .filter(|_| is_sound)
            .map(|price| price.portion(u64::from(left), u64::from(total)))
    };
    said.or_else(share)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_columns_come_after_a_title() {
        let text = "Clients of today\n\nID;Name\n7;Ana\n8;Bo\n";
        let head = read_head(text.as_bytes(), Rest::None).unwrap();
        assert_eq!(head.separator, b';');
        assert_eq!(head.headers, ["ID", "Name"]);
        assert_eq!(head.sample, [["7", "Ana"], ["8", "Bo"]]);
        assert_eq!(head.starts, 26);
    }

    #[test]
    fn a_file_of_one_column_or_none() {
        let head = read_head(b"Email\nana@example.com\n", Rest::None).unwrap();
        assert_eq!(head.headers, ["Email"]);
        assert_eq!(head.starts, 6);
        assert_eq!(read_head(b"", Rest::None), Err(CsvFault::NotText));
    }

    #[test]
    fn a_pass_is_worth_the_visits_left() {
        let cents = |amount| Cents::new(amount).ok();
        assert_eq!(
            value_left(None, cents(15_000), Some(4), Some(10)),
            cents(6_000)
        );
        assert_eq!(
            value_left(cents(5), cents(15_000), Some(4), Some(10)),
            cents(5)
        );
        assert_eq!(value_left(None, cents(15_000), Some(4), None), None);
        assert_eq!(value_left(None, cents(15_000), Some(11), Some(10)), None);
        assert_eq!(value_left(None, None, Some(4), Some(10)), None);
    }
}
