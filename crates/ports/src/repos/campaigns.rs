//! Emails to groups of clients.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::campaigns::{Audience, CampaignCounts, CampaignLetter};
use openmind_core::campaign::{CampaignState, DeliveryState};
use openmind_core::id::{Campaign, Id, MarketingPlan, MediaItem, Person, Studio};

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampaignRow {
    pub id: Id<Campaign>,
    pub studio: Id<Studio>,
    pub plan: Option<Id<MarketingPlan>>,
    pub name: String,
    pub audience: Audience,
    pub letters: BTreeMap<String, CampaignLetter>,
    /// The first stands above the words, the others below.
    pub pictures: Vec<Id<MediaItem>>,
    pub state: CampaignState,
    pub send_at: Option<Timestamp>,
    /// Where this instance was when it was approved, such as `https://studio.example`.
    pub origin: Option<String>,
    pub author: Id<Person>,
    pub approved_by: Option<Id<Person>>,
    pub version: u32,
}

/// When someone asks who fits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub now: Timestamp,
    /// The day by which passes end.
    pub today: Date,
}

/// Someone who fits a group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fits {
    pub person: Id<Person>,
    /// Where their emails go, if they arrive there.
    pub email: Option<String>,
    pub has_agreed: bool,
}

/// Who fits among some people.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Among {
    pub fits: Vec<Fits>,
    /// The last of all that were looked at. `None` if there is nobody after them.
    pub last: Option<Id<Person>>,
}

/// Someone whose turn it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitingPerson {
    pub person: Id<Person>,
    /// When it was first handed over, if it was. No answer came then.
    pub first_sent_at: Option<Timestamp>,
}

pub trait CampaignRepo {
    fn get(&self, campaign: &Id<Campaign>) -> Result<Option<CampaignRow>, DbFault>;
    /// Those of some studios, the newest first, each with what became of it.
    fn list(
        &self,
        studios: &[Id<Studio>],
        at_most: u16,
    ) -> Result<Vec<(CampaignRow, CampaignCounts)>, DbFault>;
    fn add(&self, campaign: &CampaignRow, at: Timestamp) -> Result<(), DbFault>;
    /// Everything but the studio and the author, if the version is still that of the row. Adds one
    /// to it.
    fn change(&self, campaign: &CampaignRow) -> Result<Saved, DbFault>;

    /// Who of the next people by their ids fits the group now, after this one and so many at most.
    fn among(
        &self,
        campaign: &CampaignRow,
        now: Moment,
        some: (Option<&Id<Person>>, u32),
    ) -> Result<Among, DbFault>;
    /// From now on [`line_up`](Self::line_up) has something to do.
    fn open_line(&self, campaign: &Id<Campaign>) -> Result<(), DbFault>;
    /// Looks at so many more people, and puts who fits and agreed in line, one for each address.
    /// Whether there are more to look at.
    fn line_up(&self, campaign: &CampaignRow, now: Moment, most: u32) -> Result<bool, DbFault>;
    /// The next in line, or one whose answer never came.
    fn next_in_line(&self, campaign: &Id<Campaign>) -> Result<Option<WaitingPerson>, DbFault>;
    /// Notes that it is about to be handed over. The first time stays.
    fn hand_over(
        &self,
        campaign: &Id<Campaign>,
        person: &Id<Person>,
        now: Timestamp,
    ) -> Result<(), DbFault>;
    /// It did not get through, for sure, so it is as if it had never been handed over.
    fn take_back(&self, campaign: &Id<Campaign>, person: &Id<Person>) -> Result<(), DbFault>;
    fn settle(
        &self,
        campaign: &Id<Campaign>,
        person: &Id<Person>,
        state: DeliveryState,
        now: Timestamp,
    ) -> Result<(), DbFault>;
    /// It was cancelled: whoever still waits is out of the line. One whose answer never came counts
    /// as failed.
    fn let_go(&self, campaign: &Id<Campaign>, now: Timestamp) -> Result<(), DbFault>;
    /// Nobody else gets it: all who still wait count as failed.
    fn give_up(&self, campaign: &Id<Campaign>, now: Timestamp) -> Result<(), DbFault>;
}
