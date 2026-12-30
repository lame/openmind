//! The studio's own websites.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_contract::sites::SiteAllows;
use openmind_core::id::{Id, Order, Site, SiteKey, Studio};
use openmind_core::site::Origin;
use openmind_core::site_key::KeyFacts;

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteRow {
    pub id: Id<Site>,
    /// `None`: the whole company.
    pub studio: Option<Id<Studio>>,
    pub name: String,
    /// Each stands in one site only.
    pub origins: Vec<Origin>,
    pub returns: Vec<String>,
    pub allows: SiteAllows,
    pub version: u32,
}

/// The website where an order began, and what it wrote with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderFrom {
    pub site: Id<Site>,
    pub origin: String,
    pub data: BTreeMap<String, String>,
}

/// A key of a website's own server. The key itself is kept nowhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteKeyRow {
    pub facts: KeyFacts,
    pub name: String,
}

/// How the build of a website is started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteBuildRow {
    pub site: Id<Site>,
    pub host: String,
    pub address_sealed: String,
    /// The mark of what stood in the snapshot when the build was last started.
    pub seen: Option<String>,
    pub asked_at: Option<Timestamp>,
    /// `None`: there is no answer yet.
    pub went_well: Option<bool>,
}

pub trait SiteRepo {
    /// Of websites that are still there.
    fn builds(&self) -> Result<Vec<SiteBuildRow>, DbFault>;
    /// In place of the one before.
    fn keep_build(&self, build: &SiteBuildRow) -> Result<(), DbFault>;
    fn stop_build(&self, site: &Id<Site>) -> Result<(), DbFault>;
    /// Those that nobody ended and whose last day is after this time, of websites that are still
    /// there.
    fn site_keys(&self, since: Timestamp) -> Result<Vec<SiteKeyRow>, DbFault>;
    fn add_site_key(&self, key: &SiteKeyRow, at: Timestamp) -> Result<(), DbFault>;
    fn end_site_key(&self, key: &Id<SiteKey>, at: Timestamp) -> Result<(), DbFault>;
    /// Those that were not removed.
    fn list(&self) -> Result<Vec<SiteRow>, DbFault>;
    fn add(&self, site: &SiteRow, at: Timestamp) -> Result<(), DbFault>;
    /// Everything but the studio. Writes only if the version is still that of the row, and adds one
    /// to it.
    fn change(&self, site: &SiteRow) -> Result<Saved, DbFault>;
    fn note_order(&self, order: &Id<Order>, from: &OrderFrom) -> Result<(), DbFault>;
    /// `None`: it did not begin on a website.
    fn order_from(&self, order: &Id<Order>) -> Result<Option<OrderFrom>, DbFault>;
    /// It stays as a row, without its addresses.
    fn remove(&self, site: &Id<Site>, at: Timestamp) -> Result<(), DbFault>;
}
