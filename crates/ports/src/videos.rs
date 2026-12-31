//! The service that keeps videos and streams them.

use std::rc::Rc;

use async_trait::async_trait;
use jiff::{SignedDuration, Timestamp};
use openmind_core::cloud::CloudAccess;
use openmind_core::secret::Secret;

use crate::service::{ServiceFault, Written};

/// A video that someone is about to send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewUpload {
    /// Whose it is. Several companies can be in one account.
    pub company: String,
    /// What a person calls it.
    pub name: String,
    pub bytes: u64,
    /// A longer film is refused, and so much room is set aside for it.
    pub longest: SignedDuration,
    /// The latest moment that the upload can go on.
    pub until: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadPlace {
    /// The number of the video there.
    pub host_ref: String,
    /// Takes this one file, from whoever has the address.
    pub address: Secret,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostedState {
    /// The file is not all there.
    Waiting,
    Working,
    Ready,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostedVideo {
    pub host_ref: String,
    pub state: HostedState,
    pub percent: u8,
    pub seconds: Option<u32>,
    /// Plays only for whoever has a pass from us.
    pub is_locked: bool,
    /// The host name of its player, once it is known.
    pub player: Option<String>,
    pub name: String,
    /// The company that sent it. Empty for one that came in some other way.
    pub company: Option<String>,
    pub created_at: Timestamp,
}

#[async_trait(?Send)]
pub trait VideoHost {
    /// How many minutes of video still fit. `None`: there is no limit that we know of.
    async fn minutes_left(&self) -> Result<Option<u64>, ServiceFault>;
    /// Makes a place for one file. What comes there plays for nobody without a pass.
    async fn make_place(&self, upload: &NewUpload) -> Written<UploadPlace>;
    /// Everything in the account, also what is not ours.
    async fn all(&self) -> Result<Vec<HostedVideo>, ServiceFault>;
    async fn look(&self, host_ref: &str) -> Result<HostedVideo, ServiceFault>;
    /// From now on it plays only for whoever has a pass.
    async fn lock(&self, host_ref: &str) -> Written<()>;
    /// For good.
    async fn remove(&self, host_ref: &str) -> Written<()>;
    /// Lets whoever has it watch this one video, until then or a little longer.
    async fn pass(&self, host_ref: &str, until: Timestamp) -> Result<Secret, ServiceFault>;
}

pub trait VideoHosts {
    fn open(&self, access: CloudAccess) -> Rc<dyn VideoHost>;
}
