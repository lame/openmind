//! A merchant's account at Stripe, as far as we can tell from the keys that open it.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::secret::Secret;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccountState {
    /// It works. Stripe does not tell us its news yet, so we ask for them.
    Connecting,
    Working,
    /// Stripe refuses the key. Until there is a new one, nobody pays by card.
    NeedsSignIn,
    Paused,
    Removed,
}

impl AccountState {
    /// Whether a card can be charged.
    pub fn takes_cards(self) -> bool {
        match self {
            Self::Connecting | Self::Working => true,
            Self::NeedsSignIn | Self::Paused | Self::Removed => false,
        }
    }
}

/// Whether real money moves. Stripe has a separate world to try things in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MoneyKind {
    Real,
    Test,
}

/// The name that a page shows Stripe. It is not a secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicKey(String);

impl PublicKey {
    pub fn read(text: &str) -> Option<Self> {
        kind(text, "pk").map(|_| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_of_the_account_of(&self, other: &Self) -> bool {
        // The test world of an account has the same name, and is another account to us.
        self.money() == other.money()
            && are_of_one_account(&self.0, &other.0).unwrap_or(self == other)
    }

    pub fn money(&self) -> MoneyKind {
        if self.0.starts_with("pk_test_") {
            MoneyKind::Test
        } else {
            MoneyKind::Real
        }
    }
}

/// Whether both are of one account. The keys of today name it in the same place. Of others we only
/// know that when they are the same.
fn are_of_one_account(one: &str, other: &str) -> Option<bool> {
    let account = |key: &str| {
        let body = key.splitn(3, '_').nth(2)?;
        let is_of_today = body.starts_with("51") && body.len() >= 40;
        is_of_today.then(|| body.get(..16).map(str::to_owned))?
    };
    Some(account(one)? == account(other)?)
}

/// The two keys of one account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountKeys {
    pub secret: Secret,
    pub public: PublicKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrongKeys {
    /// Not a restricted key. One that opens the whole account is refused too: we never need it, and
    /// it does the most harm when it is lost.
    Secret,
    /// Not a public key, or not of the same world or account as the other.
    Public,
}

impl fmt::Display for WrongKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Secret => "not a restricted key",
            Self::Public => "not the public key that belongs to it",
        })
    }
}

impl std::error::Error for WrongKeys {}

impl AccountKeys {
    pub fn read(secret: &Secret, public: &str) -> Result<Self, WrongKeys> {
        let opens = kind(secret.reveal().trim(), "rk").ok_or(WrongKeys::Secret)?;
        let is_other = are_of_one_account(secret.reveal().trim(), public.trim()) == Some(false);
        let public = PublicKey::read(public.trim());
        let public = public.filter(|key| key.money() == opens && !is_other);
        Ok(Self {
            secret: Secret::new(secret.reveal().trim().to_owned()),
            public: public.ok_or(WrongKeys::Public)?,
        })
    }
}

/// A key is `<what it is>_<live or test>_<letters and digits>`.
fn kind(key: &str, what: &str) -> Option<MoneyKind> {
    let rest = key.strip_prefix(what)?;
    let live = rest
        .strip_prefix("_live_")
        .map(|body| (MoneyKind::Real, body));
    let test = || {
        rest.strip_prefix("_test_")
            .map(|body| (MoneyKind::Test, body))
    };
    let (money, body) = live.or_else(test)?;
    let plain = body
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    (plain && (8..=240).contains(&body.len())).then_some(money)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(secret: &str, public: &str) -> Result<MoneyKind, WrongKeys> {
        let keys = AccountKeys::read(&Secret::new(secret.to_owned()), public);
        keys.map(|keys| keys.public.money())
    }

    #[test]
    fn the_two_keys_belong_to_one_account() {
        let key = |what: &str, account: &str, rest: &str| {
            format!("{what}_live_51{account}{}", rest.repeat(40))
        };
        let (one, other) = ("AbCdEfGhIjKlMn", "AbCdEfGhIjKlMo");
        let secret = key("rk", one, "x");
        let public = |account| key("pk", account, "y");
        assert_eq!(keys(&secret, &public(one)), Ok(MoneyKind::Real));
        assert_eq!(keys(&secret, &public(other)), Err(WrongKeys::Public));
        let read = |key: String| PublicKey::read(&key).unwrap();
        let renewed = read(key("pk", one, "z"));
        assert!(renewed.is_of_the_account_of(&read(public(one))));
        assert!(!renewed.is_of_the_account_of(&read(public(other))));
        let test = read(key("pk", one, "y").replace("_live_", "_test_"));
        assert!(!test.is_of_the_account_of(&renewed));
        // An old kind of key does not say whose it is.
        let old = read("pk_live_4Example".to_owned());
        assert!(old.is_of_the_account_of(&old) && !old.is_of_the_account_of(&renewed));
        assert_eq!(keys(&secret, "pk_live_4Example"), Ok(MoneyKind::Real));
    }

    #[test]
    fn the_two_keys_belong_to_one_world() {
        let (live, test) = ("rk_live_51Example", "rk_test_51Example");
        let (public_live, public_test) = ("pk_live_51Example", "pk_test_51Example");
        assert_eq!(keys(live, public_live), Ok(MoneyKind::Real));
        assert_eq!(
            keys(&format!(" {test}\n"), public_test),
            Ok(MoneyKind::Test)
        );
        assert_eq!(keys(live, public_test), Err(WrongKeys::Public));
        assert_eq!(keys(test, public_live), Err(WrongKeys::Public));
        assert_eq!(keys(live, test), Err(WrongKeys::Public));
    }

    #[test]
    fn a_key_that_opens_everything_is_refused() {
        for secret in [
            "sk_live_51Example",
            "pk_live_51Example",
            "",
            "rk_live_",
            "rk_live_a b c d e",
        ] {
            assert_eq!(
                keys(secret, "pk_live_51Example"),
                Err(WrongKeys::Secret),
                "{secret}"
            );
        }
    }

    #[test]
    fn only_a_connected_account_takes_cards() {
        use AccountState::{Connecting, NeedsSignIn, Paused, Removed, Working};
        assert!(Connecting.takes_cards() && Working.takes_cards());
        assert!(
            ![NeedsSignIn, Paused, Removed]
                .into_iter()
                .any(AccountState::takes_cards)
        );
    }
}
