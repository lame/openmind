//! Signing in: how long things last, how often one may try, and what a code is.

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::access::{RoleAt, Strength};
use crate::id::{Challenge, Id};
use crate::keys::{Purpose, RootKey, same};

pub const CODE_LASTS: SignedDuration = SignedDuration::from_mins(10);
/// Wrong tries for one code.
pub const TRIES: u8 = 5;
/// Second steps begun with a right first step and then failed, in [`CODES_WITHIN`].
pub const MOST_FAILED_STEPS: u32 = 3;
/// Wrong passwords for one address from one network in [`CODES_WITHIN`]. Other ways to sign in stay
/// open, and so do other networks: a stranger who tries must not keep the person out.
pub const PASSWORD_TRIES: u8 = 10;
/// The same from all networks together, so that nobody can guess from many of them.
pub const PASSWORD_TRIES_IN_ALL: u8 = 50;
/// Codes sent to one address in [`CODES_WITHIN`], asked for from one network.
const MOST_CODES: u32 = 5;
/// The same from all networks together, so that nobody can fill a mailbox from many of them.
const MOST_CODES_IN_ALL: u32 = 20;
pub const CODES_WITHIN: SignedDuration = SignedDuration::from_hours(1);
/// Without use.
pub const SESSION_LASTS: SignedDuration = SignedDuration::from_hours(30 * 24);
pub const STRONG_LASTS: SignedDuration = SignedDuration::from_mins(10);
/// How long whoever set up a new instance may add their first second factor without signing in
/// again. Until an email service is connected, no code could reach them, and nobody can connect one
/// before that factor is there.
pub const SET_UP_LASTS: SignedDuration = SignedDuration::from_hours(24);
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
    Password,
    /// Another service, such as Google, said who they are.
    Outside,
    Passkey,
    Authenticator,
    RecoveryCode,
    /// A PIN at a computer that the studio trusts. It opens the work at the desk, and never more.
    DeskPin,
}

/// How many factors a sign-in showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Factors {
    One,
    Two,
}

impl Proof {
    /// How many factors this way of proving who someone is shows.
    pub fn factors(self) -> Factors {
        match self {
            Self::Passkey | Self::Authenticator | Self::RecoveryCode => Factors::Two,
            // A PIN counts only together with its computer, where `desk_computer` decides.
            Self::EmailCode | Self::Password | Self::Outside | Self::DeskPin => Factors::One,
        }
    }
}

/// Splits the roles a person holds into those that count and those held back by a sign-in with one
/// factor.
pub fn counting(roles: Vec<RoleAt>, shown: Factors) -> (Vec<RoleAt>, Vec<RoleAt>) {
    match shown {
        Factors::Two => (roles, Vec::new()),
        Factors::One => (Vec::new(), roles),
    }
}

/// Whether someone is one of the studio's people or a client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Works {
    Here,
    No,
}

/// The eight digits of a sign-in. They are worked out from the challenge and the root key, so they
/// are stored nowhere.
pub fn code(root: &RootKey, challenge: &Id<Challenge>) -> String {
    digits(root, Purpose::SignInCode, challenge)
}

/// The same for a saved card that pays one order. It signs nobody in.
pub fn card_code(root: &RootKey, challenge: &Id<Challenge>) -> String {
    digits(root, Purpose::CardCode, challenge)
}

fn digits(root: &RootKey, purpose: Purpose, challenge: &Id<Challenge>) -> String {
    let mark = root.mark(purpose, challenge.as_str());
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

/// Codes that were sent to one address in [`CODES_WITHIN`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodesSent {
    /// Asked for from the network that asks now.
    pub from_here: u32,
    pub in_all: u32,
}

impl CodesSent {
    pub fn allow_another(self) -> bool {
        self.from_here < MOST_CODES && self.in_all < MOST_CODES_IN_ALL
    }
}

/// How much a sign-in is worth now. It wears off, and the usual one stays. One factor is enough for
/// a client's own affairs. Staff need two, because their mailbox may be open on the desk.
pub fn strength(
    works: Works,
    proof: Proof,
    strong_until: Option<Timestamp>,
    now: Timestamp,
) -> Strength {
    if strong_until.is_none_or(|until| until <= now) {
        return Strength::Usual;
    }
    match (proof.factors(), works) {
        (Factors::Two, _) | (Factors::One, Works::No) => Strength::Strong,
        (Factors::One, Works::Here) => Strength::Fresh,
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
    fn one_network_gets_fewer_codes_than_all_of_them() {
        for (from_here, in_all, expected) in [
            (0, 0, true),
            (4, 19, true),
            (5, 5, false),
            (0, 19, true),
            (0, 20, false),
        ] {
            let sent = CodesSent { from_here, in_all };
            assert_eq!(sent.allow_another(), expected, "{sent:?}");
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
    fn staff_need_two_factors_and_every_strong_sign_in_wears_off() {
        let until = after(NOW, STRONG_LASTS);
        for (works, proof, expected) in [
            (Works::No, Proof::EmailCode, Strength::Strong),
            (Works::No, Proof::Password, Strength::Strong),
            (Works::Here, Proof::EmailCode, Strength::Fresh),
            (Works::Here, Proof::Password, Strength::Fresh),
            (Works::Here, Proof::Outside, Strength::Fresh),
            (Works::Here, Proof::Authenticator, Strength::Strong),
            (Works::Here, Proof::Passkey, Strength::Strong),
        ] {
            assert_eq!(strength(works, proof, Some(until), NOW), expected);
            assert_eq!(strength(works, proof, Some(until), until), Strength::Usual);
            assert_eq!(strength(works, proof, None, NOW), Strength::Usual);
        }
    }

    #[test]
    fn every_way_of_proving_who_someone_is_shows_one_or_two_factors() {
        for (proof, expected) in [
            (Proof::EmailCode, Factors::One),
            (Proof::Password, Factors::One),
            (Proof::Outside, Factors::One),
            (Proof::Passkey, Factors::Two),
            (Proof::Authenticator, Factors::Two),
            (Proof::RecoveryCode, Factors::Two),
            (Proof::DeskPin, Factors::One),
        ] {
            assert_eq!(proof.factors(), expected, "{proof:?}");
        }
    }

    #[test]
    fn roles_count_only_with_two_factors() {
        use crate::access::{HeldRole, Role, RoleAt, Scope};
        let roles = vec![RoleAt {
            role: HeldRole::Named(Role::Owner),
            at: Scope::Company,
        }];
        assert_eq!(
            counting(roles.clone(), Factors::Two),
            (roles.clone(), vec![])
        );
        assert_eq!(counting(roles.clone(), Factors::One), (vec![], roles));
    }
}
