//! Emails to groups of clients.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::campaigns::{Audience, AudienceCounts, CampaignCounts, CampaignLetter};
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

    /// Who fits the group now.
    fn count(&self, campaign: &CampaignRow, now: Moment) -> Result<AudienceCounts, DbFault>;
    /// Puts everyone who fits and agreed in line, one for each address.
    fn line_up(&self, campaign: &CampaignRow, now: Moment) -> Result<(), DbFault>;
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
