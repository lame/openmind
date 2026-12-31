//! What a website's own server gets for a person who signed in: the code that the person brings it,
//! and what it may be told. The sign-in itself is one of [`super::site_sessions`].

use jiff::Timestamp;
use openmind_core::id::{Id, Person, Site, SiteSession};
use openmind_core::openid::OpenIdScope;
use openmind_core::sign_in::Used;

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenIdCode {
    pub code_hash: String,
    pub site: Id<Site>,
    pub person: Id<Person>,
    /// Exactly where the person was sent back to.
    pub callback: String,
    pub scopes: Vec<OpenIdScope>,
    pub nonce: Option<String>,
    /// PKCE, S256. Either this or the nonce is there.
    pub challenge: Option<String>,
    /// When the person last showed us who they are.
    pub signed_in_at: Timestamp,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenIdCodeRow {
    pub code: OpenIdCode,
    pub used: Used,
    /// What it began.
    pub session: Option<Id<SiteSession>>,
}

pub trait OpenIdRepo {
    fn add_openid_code(&self, new: &OpenIdCode, at: Timestamp) -> Result<(), DbFault>;
    fn openid_code(&self, code_hash: &str) -> Result<Option<OpenIdCodeRow>, DbFault>;
    /// The one that a sign-in began with.
    fn openid_code_of(&self, session: &Id<SiteSession>) -> Result<Option<OpenIdCode>, DbFault>;
    fn use_openid_code(
        &self,
        code_hash: &str,
        session: &Id<SiteSession>,
        at: Timestamp,
    ) -> Result<(), DbFault>;
    /// Those that were over by then, if what they began is over too.
    fn forget_openid_codes(&self, ended_before: Timestamp) -> Result<(), DbFault>;
}
