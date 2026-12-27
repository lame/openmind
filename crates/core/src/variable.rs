//! The variables and secrets of an instance: which there are, for whom each value counts, and what
//! a value has to look like.
//!
//! `live` and `test` are the environments of docs/design/21-flags.md: `live` is what visitors see,
//! and `test` is everything else.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::contact::Email;
use crate::secret::Secret;
use crate::signed::is_key_in_base64;

/// Long enough for a private key in text.
const LONGEST_VALUE: usize = 4_000;
/// One part of a web address.
const LONGEST_DEPLOYMENT: usize = 63;
const NEWS_KEY_START: &str = "whsec_";

/// Closed, because a value that nothing reads would only look as if it did something. A new one is
/// a line here, one in [`Variable::ALL`] and [`Variable::form`], and its words in the web app.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Variable {
    /// Where codes, bookings and receipts come from.
    EmailFrom,
    /// Where news and offers come from.
    MarketingFrom,
    /// Opens the account at Resend that sends news and offers.
    ResendKey,
    /// The app registered with Google, to connect apps of Google.
    GoogleAppId,
    GoogleAppSecret,
    /// The app registered with Mailchimp. A pasted key works without.
    MailchimpAppId,
    MailchimpAppSecret,
    /// Given by Mindbody to whoever runs this instance, to read the studios that allow it.
    MindbodyAppKey,
    /// Shows that news of emails that came back are from Resend.
    ResendNewsKey,
}

/// What a value has to look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueForm {
    /// `studio@example.com`
    Address,
    /// The same, or `Studio <news@studio.example>`.
    NamedAddress,
    /// One word that ends with this, where that is known.
    EndsWith(&'static str),
    /// Never shown again. It begins with this, where that is known.
    Key(&'static str),
}

impl Variable {
    pub const ALL: [Self; 9] = [
        Self::EmailFrom,
        Self::MarketingFrom,
        Self::ResendKey,
        Self::GoogleAppId,
        Self::GoogleAppSecret,
        Self::MailchimpAppId,
        Self::MailchimpAppSecret,
        Self::MindbodyAppKey,
        Self::ResendNewsKey,
    ];

    /// As it is called at Cloudflare too.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EmailFrom => "EMAIL_FROM",
            Self::MarketingFrom => "MARKETING_FROM",
            Self::ResendKey => "RESEND_KEY",
            Self::GoogleAppId => "GOOGLE_APP_ID",
            Self::GoogleAppSecret => "GOOGLE_APP_SECRET",
            Self::MailchimpAppId => "MAILCHIMP_APP_ID",
            Self::MailchimpAppSecret => "MAILCHIMP_APP_SECRET",
            Self::MindbodyAppKey => "MINDBODY_APP_KEY",
            Self::ResendNewsKey => "RESEND_NEWS_KEY",
        }
    }

    /// `None` for one that another release knows.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.as_str() == name)
    }

    pub fn form(self) -> ValueForm {
        match self {
            Self::EmailFrom => ValueForm::Address,
            Self::MarketingFrom => ValueForm::NamedAddress,
            Self::ResendKey => ValueForm::Key("re_"),
            Self::GoogleAppId => ValueForm::EndsWith(".apps.googleusercontent.com"),
            Self::MailchimpAppId => ValueForm::EndsWith(""),
            Self::GoogleAppSecret | Self::MailchimpAppSecret | Self::MindbodyAppKey => {
                ValueForm::Key("")
            }
            Self::ResendNewsKey => ValueForm::Key(NEWS_KEY_START),
        }
    }

    pub fn is_secret(self) -> bool {
        matches!(self.form(), ValueForm::Key(_))
    }

    /// The value without the spaces around it. `None` if it can't be right.
    pub fn read(self, typed: &str) -> Option<Secret> {
        let text = typed.trim();
        let fits = !text.is_empty()
            && text.len() <= LONGEST_VALUE
            && !text.contains(char::is_control)
            && self.form().takes(text)
            && self.has_good_key(text);
        fits.then(|| Secret::new(text.to_owned()))
    }

    /// With half of a key, nothing that Resend says would be believed, and nobody would see why.
    fn has_good_key(self, text: &str) -> bool {
        let key = text.strip_prefix(NEWS_KEY_START);
        self != Self::ResendNewsKey || key.is_some_and(is_key_in_base64)
    }
}

impl ValueForm {
    fn takes(self, text: &str) -> bool {
        let is_address = |text: &str| text.parse::<Email>().is_ok();
        let is_word = |rest: &str| !rest.is_empty() && !rest.contains(char::is_whitespace);
        match self {
            Self::Address => is_address(text),
            Self::NamedAddress => {
                match text.strip_suffix('>').and_then(|rest| rest.split_once('<')) {
                    Some((name, address)) => !name.trim().is_empty() && is_address(address),
                    None => is_address(text),
                }
            }
            Self::EndsWith(end) => text.strip_suffix(end).is_some_and(is_word),
            Self::Key(start) => text.strip_prefix(start).is_some_and(is_word),
        }
    }
}

/// The name of one test deployment, as it stands in its address: `pr-12`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Deployment(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotADeployment;

impl Deployment {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// From the host that it was opened at: `pr-12.app.example.com`, or, where Cloudflare puts the
    /// name of the Worker behind it, `pr-12-openmind-api.studio.workers.dev`.
    pub fn at(host: &str, worker: &str) -> Option<Self> {
        let (label, rest) = host.split_once('.')?;
        let behind = label
            .strip_suffix(worker)
            .and_then(|name| name.strip_suffix('-'));
        // An address of numbers has no name.
        let is_name = !rest
            .bytes()
            .all(|byte| byte == b'.' || byte.is_ascii_digit());
        behind.unwrap_or(label).parse().ok().filter(|_| is_name)
    }

    /// The same deployment, opened at another address. Its name never changes, but each upload has an
    /// address too: `a1b2c3-pr-12.app.example.com`, or `a1b2c3-openmind-api.studio.workers.dev`,
    /// which names it nowhere. So only a shorter name takes the place of a longer one.
    #[must_use]
    pub fn also_at(self, other: Self) -> Self {
        let was_an_upload = self
            .0
            .strip_suffix(&other.0)
            .is_some_and(|front| front.ends_with('-'));
        if was_an_upload { other } else { self }
    }
}

impl FromStr for Deployment {
    type Err = NotADeployment;

    fn from_str(text: &str) -> Result<Self, NotADeployment> {
        let fits = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        let good = (1..=LONGEST_DEPLOYMENT).contains(&text.len())
            && text.bytes().all(fits)
            && !text.starts_with('-')
            && !text.ends_with('-');
        good.then(|| Self(text.to_owned())).ok_or(NotADeployment)
    }
}

/// For whom a value counts.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// What visitors see. There is one deployment.
    Live,
    /// Every test deployment that has no value of its own.
    Test,
    /// One test deployment.
    Deployment(Deployment),
}

const OF_TEST: &str = "test/";

impl Place {
    /// Where to look for a value, the first place first. A test deployment never gets what is live,
    /// or a try-out would write to real people.
    pub fn looks_in(&self) -> Vec<Self> {
        match self {
            Self::Live => vec![Self::Live],
            Self::Test => vec![Self::Test],
            Self::Deployment(_) => vec![self.clone(), Self::Test],
        }
    }
}

/// `live`, `test` or `test/pr-12`.
impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Live => f.write_str("live"),
            Self::Test => f.write_str("test"),
            Self::Deployment(name) => write!(f, "{OF_TEST}{}", name.as_str()),
        }
    }
}

impl FromStr for Place {
    type Err = NotADeployment;

    fn from_str(text: &str) -> Result<Self, NotADeployment> {
        match text {
            "live" => Ok(Self::Live),
            "test" => Ok(Self::Test),
            _ => text
                .strip_prefix(OF_TEST)
                .ok_or(NotADeployment)?
                .parse()
                .map(Self::Deployment),
        }
    }
}

/// The value of each variable that has one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Values(BTreeMap<Variable, Secret>);

impl Values {
    pub fn get(&self, variable: Variable) -> Option<&Secret> {
        self.0.get(&variable)
    }

    pub fn iter(&self) -> impl Iterator<Item = (Variable, &Secret)> {
        self.0.iter().map(|(variable, value)| (*variable, value))
    }

    /// These, and where one is missing, that of `others`.
    #[must_use]
    pub fn or(mut self, others: &Self) -> Self {
        for (variable, value) in others.iter() {
            self.0.entry(variable).or_insert_with(|| value.clone());
        }
        self
    }
}

impl FromIterator<(Variable, Secret)> for Values {
    fn from_iter<T: IntoIterator<Item = (Variable, Secret)>>(all: T) -> Self {
        Self(all.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deployment(name: &str) -> Deployment {
        name.parse().unwrap()
    }

    #[test]
    fn each_variable_has_the_name_it_has_over_the_wire() {
        for variable in Variable::ALL {
            let wire = serde_json::to_value(variable).unwrap();
            assert_eq!(wire, variable.as_str());
            assert_eq!(Variable::named(variable.as_str()), Some(variable));
        }
        assert_eq!(Variable::named("ROOT_SECRET"), None);
    }

    #[test]
    fn a_value_that_cannot_be_right_is_refused() {
        for (variable, typed, fits) in [
            (Variable::EmailFrom, " studio@example.com ", true),
            (Variable::EmailFrom, "Studio <studio@example.com>", false),
            (Variable::EmailFrom, "studio", false),
            (Variable::MarketingFrom, "news@example.com", true),
            (Variable::MarketingFrom, "Studio <news@example.com>", true),
            (Variable::MarketingFrom, "<news@example.com>", false),
            (Variable::MarketingFrom, "Studio <news>", false),
            (Variable::MarketingFrom, "Studio\n<news@example.com>", false),
            (Variable::ResendKey, "re_made_up", true),
            (Variable::ResendKey, "re_", false),
            (Variable::ResendKey, "re_made up", false),
            (Variable::ResendKey, "sk_made_up", false),
            (Variable::ResendKey, "", false),
            (
                Variable::GoogleAppId,
                "1-a.apps.googleusercontent.com",
                true,
            ),
            (Variable::GoogleAppId, "made_up_secret", false),
            (Variable::GoogleAppId, ".apps.googleusercontent.com", false),
            (Variable::GoogleAppSecret, "made_up_secret", true),
            (Variable::GoogleAppSecret, "made up", false),
        ] {
            assert_eq!(variable.read(typed).is_some(), fits, "{typed:?}");
        }
        let long = format!("re_{}", "a".repeat(LONGEST_VALUE));
        assert_eq!(Variable::ResendKey.read(&long), None);
        for (key, is_good) in [
            ("whsec_AAAA", true),
            ("whsec_AAA", false),
            ("whsec_", false),
        ] {
            assert_eq!(
                Variable::ResendNewsKey.read(key).is_some(),
                is_good,
                "{key}"
            );
        }
        let kept = Variable::EmailFrom.read(" studio@example.com ").unwrap();
        assert_eq!(kept.reveal(), "studio@example.com");
    }

    #[test]
    fn a_test_deployment_never_looks_at_what_is_live() {
        let one = Place::Deployment(deployment("pr-12"));
        assert_eq!(one.looks_in(), [one.clone(), Place::Test]);
        assert_eq!(Place::Test.looks_in(), [Place::Test]);
        assert_eq!(Place::Live.looks_in(), [Place::Live]);
    }

    #[test]
    fn a_place_is_the_same_after_it_was_written() {
        for text in ["live", "test", "test/pr-12"] {
            assert_eq!(text.parse::<Place>().unwrap().to_string(), text);
        }
        for text in [
            "", "Live", "test/", "test/A", "test/-a", "test/a-", "live/a", "test/a/b",
        ] {
            assert_eq!(text.parse::<Place>(), Err(NotADeployment), "{text}");
        }
    }

    #[test]
    fn a_deployment_is_known_by_its_address() {
        for (host, name) in [
            ("pr-12-openmind-api.studio.workers.dev", Some("pr-12")),
            ("pr-12.app.example.com", Some("pr-12")),
            ("openmind-api.studio.workers.dev", Some("openmind-api")),
            ("127.0.0.1", None),
            ("localhost", None),
            ("Pr.example.com", None),
        ] {
            let found = Deployment::at(host, "openmind-api");
            assert_eq!(found.as_ref().map(Deployment::as_str), name, "{host}");
        }
    }

    #[test]
    fn what_is_missing_comes_from_the_others() {
        let secret = |text: &str| Secret::new(text.to_owned());
        let own = Values::from_iter([(Variable::EmailFrom, secret("own"))]);
        let others = Values::from_iter([
            (Variable::EmailFrom, secret("other")),
            (Variable::ResendKey, secret("key")),
        ]);
        let all = own.or(&others);
        assert_eq!(all.get(Variable::EmailFrom), Some(&secret("own")));
        assert_eq!(all.get(Variable::ResendKey), Some(&secret("key")));
        assert_eq!(all.get(Variable::MarketingFrom), None);
        assert!(!format!("{all:?}").contains("own"));
    }

    #[test]
    fn an_upload_of_a_test_deployment_goes_by_its_name() {
        let named = |name: &str| name.parse::<Deployment>().unwrap();
        for (known, other, name) in [
            ("pr-12", "a1b2c3-pr-12", "pr-12"),
            ("a1b2c3-pr-12", "pr-12", "pr-12"),
            ("pr-12", "pr-12", "pr-12"),
            // At workers.dev the address of an upload says only its id.
            ("pr-12", "a1b2c3", "pr-12"),
            ("xpr-12", "pr-12", "xpr-12"),
        ] {
            assert_eq!(named(known).also_at(named(other)), named(name), "{known}");
        }
    }
}
