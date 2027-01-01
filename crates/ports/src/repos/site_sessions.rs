//! Who is signed in on the studio's websites, and the codes on their way there. Apart from
//! [`super::sign_in`], so that neither can be taken for the other.

use jiff::Timestamp;
use openmind_core::id::{Challenge, Id, Person, Site, SiteSession};
use openmind_core::sign_in::{ChallengeFacts, CodesSent};
use openmind_core::site::Origin;

use super::sign_in::CodeAsked;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteSessionRow {
    pub id: Id<SiteSession>,
    pub site: Id<Site>,
    pub person: Id<Person>,
    /// The one page address where it counts.
    pub origin: Origin,
    /// The number of the newest cookie. `None`: there is none, and the token is all.
    pub renewal: Option<u32>,
    pub renewed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
}

/// Where a code or a grant can be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SitePlace {
    pub site: Id<Site>,
    pub origin: Origin,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewSiteCode {
    pub id: Id<Challenge>,
    pub place: SitePlace,
    /// A keyed hash of the address.
    pub subject_hash: String,
    /// The same of the address together with the network that asked for the code.
    pub from_hash: String,
    pub address_sealed: String,
    pub language: String,
    pub tries_left: u8,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteCodeRow {
    pub place: SitePlace,
    pub address_sealed: String,
    pub language: Option<String>,
    pub facts: ChallengeFacts,
}

/// Someone pressed the button on our page, and goes back to the website with its code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewSiteGrant {
    pub id: Id<Challenge>,
    pub place: SitePlace,
    pub code_hash: String,
    pub person: Id<Person>,
    /// PKCE, S256.
    pub challenge: String,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteGrantRow {
    pub id: Id<Challenge>,
    pub place: SitePlace,
    pub person: Id<Person>,
    pub challenge: String,
    pub facts: ChallengeFacts,
}

pub trait SiteSessionRepo {
    fn add_code(&self, new: &NewSiteCode, at: Timestamp) -> Result<(), DbFault>;
    fn code(&self, id: &Id<Challenge>) -> Result<Option<SiteCodeRow>, DbFault>;
    /// Those that went to this address since then, for any website.
    fn site_codes_sent(&self, asked: CodeAsked<'_>, since: Timestamp)
    -> Result<CodesSent, DbFault>;
    fn add_grant(&self, new: &NewSiteGrant, at: Timestamp) -> Result<(), DbFault>;
    fn grant(&self, code_hash: &str) -> Result<Option<SiteGrantRow>, DbFault>;
    fn spend_site_try(&self, id: &Id<Challenge>) -> Result<(), DbFault>;
    fn use_up_site(&self, id: &Id<Challenge>, at: Timestamp) -> Result<(), DbFault>;
    /// Codes and grants that were over by then. Those for a saved card stay with their order.
    fn forget_codes(&self, ended_before: Timestamp) -> Result<(), DbFault>;

    fn add_site_session(&self, new: &SiteSessionRow) -> Result<(), DbFault>;
    /// Only one of an active person that is neither ended nor too old.
    fn site_session(
        &self,
        id: &Id<SiteSession>,
        now: Timestamp,
    ) -> Result<Option<SiteSessionRow>, DbFault>;
    fn site_sessions_of(
        &self,
        person: &Id<Person>,
        now: Timestamp,
    ) -> Result<Vec<SiteSessionRow>, DbFault>;
    /// Writes down the newest cookie: since when it counts, and until when the sign-in does.
    fn renew(
        &self,
        id: &Id<SiteSession>,
        number: u32,
        when: (Timestamp, Timestamp),
    ) -> Result<(), DbFault>;
    fn end_site_session(&self, id: &Id<SiteSession>, at: Timestamp) -> Result<(), DbFault>;
    /// Also those that are about to begin, by a code from our own page.
    fn end_site_sessions_of(&self, person: &Id<Person>, at: Timestamp) -> Result<(), DbFault>;
    /// Ends those on this website that began at another address than these.
    fn end_elsewhere(
        &self,
        site: &Id<Site>,
        origins: &[Origin],
        at: Timestamp,
    ) -> Result<(), DbFault>;
}
