//! The studio's own websites.

use jiff::Timestamp;
use openmind_contract::sites::SiteAllows;
use openmind_core::id::{Id, Site, Studio};
use openmind_core::site::Origin;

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

pub trait SiteRepo {
    /// Those that were not removed.
    fn list(&self) -> Result<Vec<SiteRow>, DbFault>;
    fn add(&self, site: &SiteRow, at: Timestamp) -> Result<(), DbFault>;
    /// Everything but the studio. Writes only if the version is still that of the row, and adds one
    /// to it.
    fn change(&self, site: &SiteRow) -> Result<Saved, DbFault>;
    /// It stays as a row, without its addresses.
    fn remove(&self, site: &Id<Site>, at: Timestamp) -> Result<(), DbFault>;
}
