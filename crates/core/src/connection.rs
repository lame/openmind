//! Whether a browser made a connection that a quantum computer could open later.
//!
//! The Worker runs after the connection was made. So it can't better one, only refuse to use it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How a browser reached us.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Connection {
    /// What was sent stays closed to a quantum computer too.
    PostQuantum,
    /// A quantum computer could open later what someone recorded of it today.
    Older,
    /// Nobody told us, or it is no browser.
    Unknown,
}

/// What becomes of a client whose browser has an older connection. Staff are always refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OlderClients {
    #[default]
    Warn,
    Refuse,
}

/// Whose browser it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BrowserOf {
    Staff,
    Client,
    /// Nobody has signed in.
    Visitor,
}

/// Who asks, as far as it says whether a browser does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Asks {
    /// Nobody is known. It may be a service that calls us.
    #[default]
    Anyone,
    /// Someone who signs in or has done so, with a browser or an app. They choose what they come with.
    Person,
    /// A program that acts for someone, by a token of its own. Some take the name of a browser.
    Program,
}

/// What a request says of its connection, and of who made it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen<'a> {
    pub asks: Asks,
    /// The exchange of keys, as Cloudflare names it. `None` where nothing is known of the connection.
    pub key_exchange: Option<&'a str>,
    pub user_agent: Option<&'a str>,
    pub has_origin: bool,
    pub has_cookie: bool,
}

/// A TLS connection whose exchange Cloudflare did not see. That does not prove it was an old one.
const NOT_SEEN: &str = "UNK";
/// In the name of each exchange that withstands quantum computers.
const WITHSTANDS: &str = "MLKEM";

impl Seen<'_> {
    /// Services that call us, such as one that tells of a payment, choose their connection
    /// themselves, and would stop working. Every browser begins its name in the same way.
    pub fn connection(self) -> Connection {
        match self.key_exchange {
            Some(name) if self.is_browser() && name.contains(WITHSTANDS) => Connection::PostQuantum,
            Some(name) if self.is_browser() && !name.is_empty() && name != NOT_SEEN => {
                Connection::Older
            }
            _ => Connection::Unknown,
        }
    }

    fn is_browser(self) -> bool {
        let has_name = || {
            self.user_agent
                .is_some_and(|name| name.starts_with("Mozilla/"))
        };
        self.has_origin
            || self.has_cookie
            || match self.asks {
                Asks::Anyone => has_name(),
                Asks::Person => true,
                Asks::Program => false,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BROWSER: Option<&str> = Some("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)");

    #[test]
    fn a_connection_is_older_only_when_that_is_known() {
        for (key_exchange, connection) in [
            (Some("X25519MLKEM768"), Connection::PostQuantum),
            (Some("SecP256r1MLKEM768"), Connection::PostQuantum),
            (Some("X25519"), Connection::Older),
            (Some("P-256"), Connection::Older),
            // No exchange with a name, or no encryption at all.
            (Some("NONE"), Connection::Older),
            // An early draft, which no browser of today makes.
            (Some("X25519Kyber768Draft00"), Connection::Older),
            (Some("UNK"), Connection::Unknown),
            (Some(""), Connection::Unknown),
            (None, Connection::Unknown),
        ] {
            let seen = Seen {
                key_exchange,
                user_agent: BROWSER,
                ..Seen::default()
            };
            assert_eq!(seen.connection(), connection, "{key_exchange:?}");
        }
    }

    #[test]
    fn only_a_browser_counts() {
        let service = Seen {
            key_exchange: Some("X25519"),
            user_agent: Some("Stripe/1.0 (+https://stripe.com/docs/webhooks)"),
            ..Seen::default()
        };
        let nameless = Seen {
            user_agent: None,
            ..service
        };
        assert_eq!(service.connection(), Connection::Unknown);
        assert_eq!(nameless.connection(), Connection::Unknown);
        for browser in [
            Seen {
                user_agent: BROWSER,
                ..service
            },
            Seen {
                has_origin: true,
                ..service
            },
            Seen {
                has_cookie: true,
                ..service
            },
        ] {
            assert_eq!(browser.connection(), Connection::Older, "{browser:?}");
        }
        let app = Seen {
            asks: Asks::Person,
            ..service
        };
        assert_eq!(app.connection(), Connection::Older);
        let program = Seen {
            asks: Asks::Program,
            user_agent: Some("Mozilla/5.0 (compatible; made-up-agent/1.0)"),
            ..service
        };
        assert_eq!(program.connection(), Connection::Unknown);
    }
}
