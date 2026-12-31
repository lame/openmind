//! The studio's videos, and who may watch them.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_contract::videos::VideoCopy;
use openmind_core::id::{Id, Pass, Person, Product, Video};
use openmind_core::video::{VideoAccess, VideoState};

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoRow {
    pub id: Id<Video>,
    /// Its number at the service that keeps it.
    pub host_ref: String,
    /// The host name of its player, once it is known.
    pub player: Option<String>,
    pub copy: BTreeMap<String, VideoCopy>,
    pub state: VideoState,
    pub percent: u8,
    pub seconds: Option<u32>,
    pub access: VideoAccess,
    pub created_at: Timestamp,
    pub version: u32,
}

pub trait VideoRepo {
    /// The newest first, without those that were taken away.
    fn all(&self) -> Result<Vec<VideoRow>, DbFault>;
    /// Also one that was taken away.
    fn get(&self, video: &Id<Video>) -> Result<Option<VideoRow>, DbFault>;
    /// What the service calls each of ours, also of those that were taken away.
    fn host_refs(&self) -> Result<Vec<String>, DbFault>;
    fn add(&self, video: &VideoRow) -> Result<(), DbFault>;
    /// What people wrote: its words and who may watch. Writes only if the version is still that of
    /// the row, and adds one to it.
    fn change(&self, video: &VideoRow) -> Result<Saved, DbFault>;
    /// How it stands at the service.
    fn note_state(&self, video: &VideoRow) -> Result<(), DbFault>;
    fn usual(&self) -> Result<Option<VideoAccess>, DbFault>;
    fn set_usual(&self, access: &VideoAccess) -> Result<(), DbFault>;
    /// What each pass of this person was sold as.
    fn products_of_passes(
        &self,
        person: &Id<Person>,
    ) -> Result<BTreeMap<Id<Pass>, Id<Product>>, DbFault>;
}
