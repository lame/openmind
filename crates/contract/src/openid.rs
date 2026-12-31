//! Signing in on a website with its own server, by `OpenID` Connect. What that server sends has the
//! shapes of the standard, not of our API. Here is only what our own pages ask.

use openmind_core::openid::OpenIdScope;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;

/// What the website put into the address of our page, by the names of the standard.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetOpenIdAsked {
    /// The id of the website.
    pub client_id: String,
    /// Exactly one of the addresses to go back to that the studio wrote down.
    pub redirect_uri: String,
    /// `code`
    pub response_type: Option<String>,
    /// `query`, or nothing.
    pub response_mode: Option<String>,
    pub scope: Option<String>,
    /// Given back as it is.
    pub state: Option<String>,
    /// Given back in the ID token.
    pub nonce: Option<String>,
    pub code_challenge: Option<String>,
    /// `S256`
    pub code_challenge_method: Option<String>,
    pub prompt: Option<String>,
    /// In seconds.
    pub max_age: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OpenIdAsked {
    Ask(OpenIdQuestion),
    /// There is nothing to ask the person. The browser goes back at once, and the address says why.
    GoBack {
        address: Token,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OpenIdQuestion {
    /// What the studio calls the website.
    pub name: String,
    /// Such as `www.example.com`.
    pub host: String,
    pub scopes: Vec<OpenIdScope>,
    /// The website wants to be sure who is there now, and the last sign-in is too long ago.
    pub sign_in_again: bool,
    /// Where the browser goes if the person says no.
    pub refuse: Token,
}

/// The person's yes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AllowOpenId {
    pub asked: GetOpenIdAsked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OpenIdAllowed {
    /// Where the browser goes now.
    pub address: Token,
}

/// A website signed someone out, and asks whether they want to leave here too.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetOpenIdSignOut {
    pub client_id: Option<String>,
    #[schemars(with = "Option<String>")]
    pub id_token_hint: Option<Token>,
    pub post_logout_redirect_uri: Option<String>,
    /// Given back as it is.
    pub state: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OpenIdSignOut {
    /// What the studio calls the website. `None` if we do not know which one it is.
    pub name: Option<String>,
    /// Where the browser goes afterwards. `None` if the website named no address, or one that the
    /// studio did not write down.
    pub address: Option<String>,
}
