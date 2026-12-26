//! The studio's own websites, and what a visitor may do on them.

use openmind_core::id::{Id, Site, Studio};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Sites {
    pub items: Vec<SiteInfo>,
}
