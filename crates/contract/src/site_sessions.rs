//! Signing in on a website of the studio, without leaving it.

use jiff::Timestamp;
use openmind_core::contact::Email;
use openmind_core::id::{Challenge, Id, Site, SiteSession};
use openmind_core::locale::Locale;
use openmind_core::looks::EmailedCode;
use openmind_core::secret::Secret;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::levels::LevelNow;
use crate::sign_in::Token;
use crate::sites::SiteAllows;
use crate::typed::{Typed, or_blank};

/// Sends a code to an email address. It opens this website only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartSiteSignIn {
    pub email: Typed<Email>,
    /// Of the email with the code. Without one, that of the company.
    #[serde(default, deserialize_with = "or_blank")]
    pub language: Option<Typed<Locale>>,
}

/// What the visitor shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum FinishSiteSignIn {
    /// The code from the email.
    Code {
        challenge_id: Id<Challenge>,
        code: Typed<EmailedCode>,
    },
    /// What our page put into the address when the person came back from it.
    Grant {
        grant_code: Token,
        /// The text whose `code_challenge` the person was sent with (RFC 7636).
        verifier: Token,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SiteSignIn {
    SignedIn(SignedInOnSite),
    /// The person has a second factor. Send them to this page, with `site_id`, `return_to`,
    /// `state`, `code_challenge` and `code_challenge_method=S256` in the address.
    Continue {
        url: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SignedInOnSite {
    /// To send as `Authorization: Bearer`. Keep it in `sessionStorage`, never in an address.
    pub token: Token,
    /// Stays the same when it is renewed. Another one is another sign-in, maybe of someone else.
    pub site_session_id: Id<SiteSession>,
    #[schemars(with = "String")]
    pub ends_at: Timestamp,
    /// Whether another one can be had after that, without asking the visitor.
    pub renews: bool,
    /// We have no name yet. Ask for it, and send it to `/me/update`.
    pub new_here: bool,
    #[serde(skip)]
    pub cookie: Option<SiteCookie>,
}

/// What the browser keeps for us, where no script can read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteCookie {
    pub site: Id<Site>,
    pub value: Secret,
}

/// Brings the next token. The browser adds what it needs, if the page asks with
/// `credentials: 'include'`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenewSiteSession {}

/// Signs the visitor out on this website.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndSiteSession {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteSessionOver {
    #[serde(skip)]
    pub site: Option<Id<Site>>,
}

/// Who is signed in on the website.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteVisitor {
    pub given_name: String,
    pub family_name: String,
    pub level: Option<LevelNow>,
    /// Forms to fill in before what they have booked. That is done on our own pages.
    pub forms_to_sign: u32,
}

/// What we see of the page that asks, so that whoever builds it can find out why it may not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteHere {
    /// `None` if the browser did not say.
    pub origin: Option<String>,
    /// Whether it is an address of a website that the studio wrote down.
    pub listed: bool,
    pub site_id: Option<Id<Site>>,
    pub allows: SiteAllows,
    /// Whether visitors stay signed in for weeks there.
    pub keeps_sign_in: bool,
}

/// What the website put into the address of our page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSiteSignInAsked {
    pub site_id: Id<Site>,
    /// The page to go back to, at one of the addresses of the website.
    pub return_to: String,
    /// Given back as it is.
    #[serde(default)]
    pub state: Option<String>,
    pub code_challenge: String,
    /// `S256`
    pub code_challenge_method: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteSignInAsked {
    /// What the studio calls the website.
    pub name: String,
    /// Such as `www.example.com`.
    pub host: String,
}

/// The person's yes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AllowSiteSignIn {
    pub asked: GetSiteSignInAsked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteSignInAllowed {
    /// Where the browser goes now.
    pub address: Token,
}

/// One website where the person is signed in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SiteSessionInfo {
    pub site_session_id: Id<SiteSession>,
    /// Such as `www.example.com`.
    pub host: String,
    #[schemars(with = "String")]
    pub created_at: Timestamp,
    /// Unless it is used again before.
    #[schemars(with = "String")]
    pub expires_at: Timestamp,
}

/// Signs the person who asks out on one website.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndMySiteSession {
    pub site_session_id: Id<SiteSession>,
}
