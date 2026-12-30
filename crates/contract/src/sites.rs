//! The studio's own websites, and what a visitor may do on them.

use jiff::Timestamp;
use openmind_core::id::{Id, Site, SiteKey, Studio};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;

/// What the studio lets visitors do on the website itself. The rest happens on our pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SiteAllows {
    /// Sign in there, see their own classes and passes, and book.
    pub sign_in: bool,
    /// Buy there. It needs the sign-in.
    pub payment: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateSite {
    /// `None`: for the whole company.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    /// Where its pages are, each a whole `https` address without a path, such as
    /// `https://www.example.com`. No address that many people share, and none that another website
    /// here has. `www.` and the name without it are two.
    #[schemars(length(max = 10))]
    pub origins: Vec<String>,
    /// Whole addresses that our pages may send someone back to. They give no power to call us.
    #[serde(default)]
    #[schemars(length(max = 20))]
    pub returns: Vec<String>,
    pub allows: SiteAllows,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteCreated {
    pub site_id: Id<Site>,
}

/// Replaces everything but the studio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeSite {
    pub site_id: Id<Site>,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[schemars(length(max = 10))]
    pub origins: Vec<String>,
    #[serde(default)]
    #[schemars(length(max = 20))]
    pub returns: Vec<String>,
    pub allows: SiteAllows,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveSite {
    pub site_id: Id<Site>,
}

/// For a website whose pages are built ahead, such as with Hugo or Astro.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetSiteBuild {
    pub site_id: Id<Site>,
    /// The address that starts the build, which the host of the website gives: a "deploy hook" or
    /// "build hook". Whole, with `https`, without a `?`. Without it, no build is started any more.
    #[schemars(with = "Option<String>")]
    pub address: Option<Token>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BuildState {
    /// About to be started.
    Waiting,
    /// The host said yes. Whether the build went well is to be seen there.
    Started,
    /// The host said no, or nothing. If it was only down, it is tried again for some minutes. After that
    /// the next change starts it, or setting the address again.
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteBuildInfo {
    /// The address itself is not shown again.
    pub host: String,
    pub state: BuildState,
    /// When it was last started, or tried.
    #[schemars(with = "Option<String>")]
    pub at: Option<Timestamp>,
}

/// For the website's own server, if it has one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateSiteKey {
    pub site_id: Id<Site>,
    /// Where it is used, such as "Our server".
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    #[schemars(range(min = 1, max = 400))]
    pub days: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteKeyMade {
    pub site_key_id: Id<SiteKey>,
    /// It is shown only now. The server sends it in `Openmind-Site-Key`, with the address of the
    /// website in `Origin` and the network address of its visitor in `Openmind-Visitor`.
    pub key: Token,
    #[schemars(with = "String")]
    pub ends_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndSiteKey {
    pub site_key_id: Id<SiteKey>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteKeyInfo {
    pub site_key_id: Id<SiteKey>,
    pub name: String,
    #[schemars(with = "String")]
    pub ends_at: Timestamp,
    /// Within a month, or it is over already. Then the server needs a new one.
    pub ends_soon: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteOrigin {
    pub origin: String,
    /// Visitors stay signed in for weeks there, because this instance is under the same name. If
    /// not, their sign-in lasts for a day at most.
    pub keeps_sign_in: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteInfo {
    pub site_id: Id<Site>,
    pub studio_id: Option<Id<Studio>>,
    pub name: String,
    pub origins: Vec<SiteOrigin>,
    pub returns: Vec<String>,
    pub allows: SiteAllows,
    /// Of its own server, also those that ran out within the last month.
    pub keys: Vec<SiteKeyInfo>,
    /// `None`: nobody wants its build started.
    pub build: Option<SiteBuildInfo>,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Sites {
    pub items: Vec<SiteInfo>,
}
