//! Signing in: how long things last, how often one may try, and what a code is.

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::access::Strength;
use crate::id::{Challenge, Id};
use crate::keys::{Purpose, RootKey, same};

pub const CODE_LASTS: SignedDuration = SignedDuration::from_mins(10);
/// Wrong tries for one code.
pub const TRIES: u8 = 5;
/// Codes sent to one address in [`CODES_WITHIN`].
pub const MOST_CODES: u32 = 5;
pub const CODES_WITHIN: SignedDuration = SignedDuration::from_hours(1);
/// Without use.
pub const SESSION_LASTS: SignedDuration = SignedDuration::from_hours(30 * 24);
pub const STRONG_LASTS: SignedDuration = SignedDuration::from_mins(10);
/// How often the last use of a session is written down.
pub const SEEN_EVERY: SignedDuration = SignedDuration::from_hours(1);

const CODES: u64 = 100_000_000;

/// The program a person signed in with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Client {
    Web,
    Ios,
    Android,
}

/// How a person proved who they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Proof {
    EmailCode,
    Passkey,
    Authenticator,
}

/// The eight digits of a sign-in. They are worked out from the challenge and the root key, so they
/// are stored nowhere.
pub fn code(root: &RootKey, challenge: &Id<Challenge>) -> String {
    let mark = root.mark(Purpose::SignInCode, challenge.as_str());
    let number = mark
        .first_chunk::<8>()
        .map_or(0, |bytes| u64::from_be_bytes(*bytes));
    format!("{:08}", number.checked_rem(CODES).unwrap_or_default())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChallengeFacts {
    pub tries_left: u8,
    pub expires_at: Timestamp,
    pub used: Used,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Used {
    No,
    Yes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeCheck {
    Right,
    /// One try is gone.
    Wrong,
    /// Used, too old, or tried too often. Even the right code no longer helps.
    Over,
}

/// People type a code with spaces, or paste it with a dash.
pub fn check_code(expected: &str, typed: &str, facts: ChallengeFacts, now: Timestamp) -> CodeCheck {
    if facts.used == Used::Yes || facts.tries_left == 0 || now >= facts.expires_at {
        return CodeCheck::Over;
    }
    let typed: String = typed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if same(expected.as_bytes(), typed.as_bytes()) {
        CodeCheck::Right
    } else {
        CodeCheck::Wrong
    }
}

/// A strong sign-in wears off, and the usual one stays.
pub fn strength(strong_until: Option<Timestamp>, now: Timestamp) -> Strength {
    if strong_until.is_some_and(|until| now < until) {
        Strength::Strong
    } else {
        Strength::Usual
    }
}

/// `at` and a while. The end of all time if it goes beyond it.
pub fn after(at: Timestamp, time: SignedDuration) -> Timestamp {
    at.saturating_add(time).unwrap_or(Timestamp::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::id_text;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    const NOW: Timestamp = Timestamp::UNIX_EPOCH;

    fn facts() -> ChallengeFacts {
        ChallengeFacts {
            tries_left: 5,
            expires_at: after(NOW, CODE_LASTS),
            used: Used::No,
        }
    }

    #[test]
    fn a_code_is_eight_digits_and_belongs_to_one_challenge() {
        let root = RootKey::read(&URL_SAFE_NO_PAD.encode([1; 32])).unwrap();
        let of = |number| code(&root, &id_text("cha", number, [0; 10]).parse().unwrap());
        assert_eq!(of(1), of(1));
        assert_ne!(of(1), of(2));
        for number in 0..200 {
            let code = of(number);
            assert!(code.len() == 8 && code.bytes().all(|byte| byte.is_ascii_digit()));
        }
    }

    #[test]
    fn spaces_do_not_matter_and_digits_do() {
        let check = |typed| check_code("01234567", typed, facts(), NOW);
        assert_eq!(check("01234567"), CodeCheck::Right);
        assert_eq!(check(" 0123 4567\n"), CodeCheck::Right);
        assert_eq!(check("0123-4567"), CodeCheck::Right);
        for typed in ["", "1234567", "01234568", "012345670"] {
            assert_eq!(check(typed), CodeCheck::Wrong, "{typed}");
        }
    }

    #[test]
    fn a_code_that_is_over_helps_nobody() {
        let check = |facts, now| check_code("01234567", "01234567", facts, now);
        let used = Used::Yes;
        assert_eq!(
            check(ChallengeFacts { used, ..facts() }, NOW),
            CodeCheck::Over
        );
        let tries_left = 0;
        assert_eq!(
            check(
                ChallengeFacts {
                    tries_left,
                    ..facts()
                },
                NOW
            ),
            CodeCheck::Over
        );
        let end = after(NOW, CODE_LASTS);
        assert_eq!(check(facts(), end), CodeCheck::Over);
        let last = end.saturating_sub(SignedDuration::from_secs(1)).unwrap();
        assert_eq!(check(facts(), last), CodeCheck::Right);
    }

    #[test]
    fn a_strong_sign_in_wears_off() {
        let until = after(NOW, STRONG_LASTS);
        assert_eq!(strength(Some(until), NOW), Strength::Strong);
        assert_eq!(strength(Some(until), until), Strength::Usual);
        assert_eq!(strength(None, NOW), Strength::Usual);
    }
}
