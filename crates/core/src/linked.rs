//! The apps of others that a studio connects to its own account there: which there are, whose
//! sign-in each uses, and which rights are enough.
//!
//! What is written here of a version never changes once studios are connected with it, because the
//! keys they gave carry its rights. An app that needs other rights, or writes in another way, gets a
//! new version beside the old one.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::secret::Secret;

/// A new one is a line here, and what it is in [`LinkedApp::facts`]. `OwnCalendar` is of one person,
/// for the times in which they work on their tasks.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LinkedApp {
    GoogleCalendar,
    Mailchimp,
    GoogleDrive,
    OwnCalendar,
}

/// Where a person says yes. One visit is enough for all apps of one provider.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum AppProvider {
    Google,
    Mailchimp,
}

#[derive(Clone, Copy, Debug)]
pub struct AppFacts {
    pub name: &'static str,
    pub provider: AppProvider,
    /// Each person connects their own account, and nobody else has to do with it. Otherwise it is the
    /// company's.
    pub is_personal: bool,
    /// What a new connection gets.
    pub newest: AppVersion,
    /// What connections made earlier may still have.
    pub older: &'static [AppVersion],
}

/// One way in which we work with an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppVersion {
    pub number: u16,
    /// All of them are needed.
    pub rights: &'static [&'static str],
}

impl AppVersion {
    /// Whether the person gave all that it needs. People can take single rights out.
    pub fn is_allowed_by(self, given: &[String]) -> bool {
        let mut needed = self.rights.iter();
        needed.all(|right| given.iter().any(|one| one == right))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AppProviderFacts {
    pub name: &'static str,
    /// Where the person goes to say yes.
    pub authorize: &'static str,
    /// What we ask for whatever the app, to tell whose account it is.
    pub rights: &'static [&'static str],
    /// Whether it knows PKCE, which ties the code to us.
    pub pkce: bool,
    /// Whether a person can paste a key of their account instead. Then no app has to be registered.
    pub takes_key: bool,
    /// What else goes along.
    pub more: &'static [(&'static str, &'static str)],
}

impl LinkedApp {
    pub const ALL: [Self; 4] = [
        Self::GoogleCalendar,
        Self::Mailchimp,
        Self::GoogleDrive,
        Self::OwnCalendar,
    ];

    pub fn facts(self) -> AppFacts {
        match self {
            Self::GoogleCalendar => AppFacts {
                name: "Google Calendar",
                provider: AppProvider::Google,
                is_personal: false,
                newest: AppVersion {
                    number: 1,
                    // Opens only calendars that this app made.
                    rights: &["https://www.googleapis.com/auth/calendar.app.created"],
                },
                older: &[],
            },
            Self::GoogleDrive => AppFacts {
                name: "Google Drive",
                provider: AppProvider::Google,
                is_personal: false,
                newest: AppVersion {
                    number: 1,
                    // Opens only files and folders that this app made.
                    rights: &["https://www.googleapis.com/auth/drive.file"],
                },
                older: &[],
            },
            Self::OwnCalendar => AppFacts {
                name: "Own calendar",
                provider: AppProvider::Google,
                is_personal: true,
                newest: AppVersion {
                    number: 1,
                    rights: &[
                        // Opens only calendars that this app made.
                        "https://www.googleapis.com/auth/calendar.app.created",
                        // Says when the person is busy, and nothing of what they do then.
                        "https://www.googleapis.com/auth/calendar.freebusy",
                    ],
                },
                older: &[],
            },
            Self::Mailchimp => AppFacts {
                name: "Mailchimp",
                provider: AppProvider::Mailchimp,
                is_personal: false,
                // Mailchimp knows no single rights.
                newest: AppVersion {
                    number: 1,
                    rights: &[],
                },
                older: &[],
            },
        }
    }

    /// All that a connection can have, the newest first.
    pub fn versions(self) -> Vec<AppVersion> {
        let facts = self.facts();
        [&[facts.newest], facts.older].concat()
    }
}

impl AppProvider {
    pub fn facts(self) -> AppProviderFacts {
        match self {
            Self::Google => AppProviderFacts {
                name: "Google",
                authorize: "https://accounts.google.com/o/oauth2/v2/auth",
                rights: &["openid", "email"],
                pkce: true,
                takes_key: false,
                more: &[
                    // The code comes back after the `#`, so it is in no log.
                    ("response_mode", "fragment"),
                    // Google gives a lasting key only with both.
                    ("access_type", "offline"),
                    ("prompt", "consent select_account"),
                ],
            },
            Self::Mailchimp => AppProviderFacts {
                name: "Mailchimp",
                authorize: "https://login.mailchimp.com/oauth2/authorize",
                rights: &[],
                pkce: false,
                takes_key: true,
                more: &[],
            },
        }
    }
}

/// The app that is registered with a provider, for this whole instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registration {
    pub id: String,
    pub secret: Secret,
}

/// How we got the keys of a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkVia {
    /// The app that is registered for this instance.
    OwnApp,
    /// A person pasted one.
    Key,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkState {
    Working,
    /// The provider refuses our keys. A person has to connect again.
    NeedsSignIn,
    /// Someone removed there what we write in, so we stopped.
    Paused,
    Removed,
}

/// Why the last try did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkTrouble {
    /// It is down or busy. We try again.
    NotReached,
    /// The keys no longer work.
    SignedOut,
    /// What we write in was removed there.
    PlaceGone,
    /// The app that is registered with the provider is no longer in the settings here.
    NotRegistered,
    /// The registered app may not use this interface. It has to be turned on at the provider.
    TurnedOffThere,
    /// It said no, and we do not know why.
    Refused,
    /// The fault is ours. The other apps go on.
    OurFault,
}

/// How someone stands in a list of people who get news.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberState {
    /// They get news from there.
    On,
    /// They said no.
    Left,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The compiler does not say that an app is missing in the list, and nobody would see it then.
    #[test]
    fn the_list_of_apps_has_them_all() {
        let schema = schemars::schema_for!(LinkedApp);
        let known = schema.as_value().pointer("/enum").unwrap();
        let listed = serde_json::to_value(LinkedApp::ALL).unwrap();
        assert_eq!(&listed, known);
    }

    #[test]
    fn an_app_needs_every_right_it_asks_for() {
        for app in LinkedApp::ALL {
            for version in app.versions() {
                let all: Vec<String> = version.rights.iter().map(|&one| one.into()).collect();
                assert!(version.is_allowed_by(&all));
                let one_less = all.get(1..);
                assert!(one_less.is_none_or(|some| !version.is_allowed_by(some)));
            }
        }
    }
}
