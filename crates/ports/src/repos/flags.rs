//! Feature flags, every setting they had, and segments.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::flags::{FlagChange, FlagState, FlagUseDay, SegmentKey};
use openmind_core::flag::{Environment, Purpose, Segment, Setting, ValueKind, Variation, Who};
use openmind_core::id::{Id, Person};

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq)]
pub struct FlagRow {
    pub key: String,
    pub name: String,
    pub description: String,
    pub purpose: Purpose,
    pub value_kind: ValueKind,
    pub variations: Vec<Variation>,
    pub for_sites: bool,
    /// A change of the live setting needs a second person. Turning it off never does.
    pub two_people: bool,
    pub tags: Vec<String>,
    pub keeper: Option<Id<Person>>,
    pub state: FlagState,
    pub created_at: Timestamp,
    pub version: u32,
}

/// The setting that counts now.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingRow {
    pub flag: String,
    pub environment: Environment,
    pub setting: Setting,
    pub version: u32,
    pub changed_at: Timestamp,
}

#[derive(Clone, Copy, Debug)]
pub struct NewSetting<'a> {
    pub flag: &'a str,
    pub environment: Environment,
    pub setting: &'a Setting,
    pub version: u32,
    pub note: &'a str,
    /// Nobody, when Openmind does it itself.
    pub by: Option<&'a Id<Person>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SegmentRow {
    pub key: String,
    pub name: String,
    pub description: String,
    pub segment: Segment,
    pub included: u32,
    pub excluded: u32,
    pub version: u32,
}

/// Each with the key of its flag or segment.
pub type ByKey<T> = Vec<(String, T)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    /// Only the flags that web pages may ask for.
    Sites,
    Staff,
}

#[derive(Clone, Copy, Debug)]
pub struct ShownOn<'a> {
    pub flag: &'a str,
    pub environment: Environment,
    pub variation: &'a str,
    pub day: Date,
}

pub trait FlagRepo {
    /// By key.
    fn flags(&self) -> Result<Vec<FlagRow>, DbFault>;
    fn flag(&self, key: &str) -> Result<Option<FlagRow>, DbFault>;
    fn add_flag(&self, flag: &FlagRow) -> Result<(), DbFault>;
    /// Everything but its key, its kind and whether it needs two people. Writes only if the version
    /// is still that of the row, and adds one to it.
    fn change_flag(&self, flag: &FlagRow) -> Result<Saved, DbFault>;
    fn set_two_people(&self, flag: &str, needs: bool) -> Result<(), DbFault>;

    /// The newest of each flag, of one environment or of all.
    fn settings(&self, environment: Option<Environment>) -> Result<Vec<SettingRow>, DbFault>;
    /// What decides now: without the flags that are archived and those that were never set. All, or
    /// only these.
    fn deciding(
        &self,
        environment: Environment,
        only: Option<&[String]>,
    ) -> Result<ByKey<Setting>, DbFault>;
    /// Of the flags that are not archived, by key. All, or only of these.
    fn variations(
        &self,
        audience: Audience,
        only: Option<&[String]>,
    ) -> Result<ByKey<Vec<Variation>>, DbFault>;
    /// Those before stay as they are.
    fn add_setting(&self, setting: &NewSetting<'_>, at: Timestamp) -> Result<(), DbFault>;
    /// The newest first.
    fn history(
        &self,
        flag: &str,
        environment: Environment,
        before: Option<u32>,
        most: u32,
    ) -> Result<Vec<FlagChange>, DbFault>;

    /// Without counting whom they name, which takes long in a large one.
    fn segment_rules(&self) -> Result<ByKey<Segment>, DbFault>;
    /// The segments that name someone, now or before.
    fn segments_with_names(&self) -> Result<Vec<String>, DbFault>;
    /// By key.
    fn segments(&self) -> Result<Vec<SegmentRow>, DbFault>;
    fn add_segment(&self, segment: &SegmentRow) -> Result<(), DbFault>;
    /// Everything but its key. Writes only if the version is still that of the row, and adds one to
    /// it.
    fn change_segment(&self, segment: &SegmentRow) -> Result<Saved, DbFault>;
    /// With everyone it names.
    fn remove_segment(&self, key: &str) -> Result<(), DbFault>;
    /// In place of what was said of it before.
    fn list_key(&self, segment: &str, key: &SegmentKey) -> Result<(), DbFault>;
    fn unlist_key(&self, segment: &str, kind: &str, key: &str) -> Result<(), DbFault>;
    fn keys(
        &self,
        segment: &str,
        after: Option<(&str, &str)>,
        most: u32,
    ) -> Result<Vec<SegmentKey>, DbFault>;
    /// The segments that name one of these now, and whether as in it. Out of it wins.
    fn naming(&self, who: &Who, now: Timestamp) -> Result<Vec<(String, bool)>, DbFault>;

    /// Adds to how often pages showed this variation on a day.
    fn note_shown(&self, shown: &ShownOn<'_>, times: u32) -> Result<(), DbFault>;
    /// From this day on, the newest day first.
    fn shown(
        &self,
        flag: &str,
        environment: Environment,
        since: Date,
    ) -> Result<Vec<FlagUseDay>, DbFault>;
    /// The last day on which a page said it of any flag.
    fn last_shown(&self, environment: Environment) -> Result<Option<String>, DbFault>;
    fn forget_shown(&self, before: Date) -> Result<(), DbFault>;
}
