//! The codes for the day the phone is lost, and what every second factor has in common.

use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::{RecoveryCodes, RenewRecoveryCodes, Token};
use openmind_core::access::{Need, RoleAt};
use openmind_core::id::{Id, Person};
use openmind_core::keys::Purpose;
use openmind_core::secret::Secret;
use openmind_core::sign_in::{Factors, Proof, STRONG_LASTS, after, counting};
use openmind_core::totp;
use openmind_ports::database::DbFault;
use openmind_ports::effects::Notice;
use openmind_ports::repos::Repos;

use super::authenticator::confirmed;
use super::{end_all, ways_changed};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Stop};
use crate::agents::stop_all;
use crate::run::require;

const RECOVERY_CODES: usize = 10;
/// Sixteen letters: too many to guess, so they need no slow hash.
const RECOVERY_BYTES: usize = 10;

/// Whether the person has a second factor of any kind. The codes alone are none.
pub fn has_any(person: &Id<Person>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let app = repos.factors().authenticator(person)?;
    Ok(app.as_ref().is_some_and(confirmed) || !repos.factors().passkeys_of(person)?.is_empty())
}

/// Whether the person already had a second factor before this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Before {
    None,
    Some,
}

/// The roles that count, and those held back, without a sign-in, such as for an agent or a link.
pub(crate) fn roles_without_sign_in(
    person: &Id<Person>,
    repos: &dyn Repos,
) -> Result<(Vec<RoleAt>, Vec<RoleAt>), DbFault> {
    let roles = repos.people().roles(person)?;
    if roles.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let shown = if has_any(person, repos)? {
        Factors::Two
    } else {
        Factors::One
    };
    Ok(counting(roles, shown))
}

/// The roles that count without a sign-in, such as for an agent or a link. None without a second
/// factor.
pub(crate) fn roles_in_use(person: &Id<Person>, repos: &dyn Repos) -> Result<Vec<RoleAt>, DbFault> {
    Ok(roles_without_sign_in(person, repos)?.0)
}

/// Nobody adds another second factor with only one factor shown.
pub fn check_may_add(
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Before, Stop> {
    let before = if has_any(person, repos)? {
        Before::Some
    } else {
        Before::None
    };
    if before == Before::Some {
        require(ask.actor, &Need::Strong(Box::new(Need::SignedIn)))?;
    }
    Ok(before)
}

/// After a second factor was added. It was shown to work a moment ago, so this sign-in is strong.
pub fn added(
    person: &Id<Person>,
    (proof, notice): (Proof, Notice),
    before: Before,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<RecoveryCodes, Stop> {
    if let Some(session) = ask.session {
        let until = after(ask.now, STRONG_LASTS);
        repos.sign_in().strengthen(session, proof, until)?;
    }
    ways_changed(repos, ask, person, notice)?;
    if before == Before::None {
        // The first one. Sign-ins from before it needed only one factor, and so did letting a program in.
        // Whoever takes the only one away and adds another starts anew in the same way.
        end_all(person, repos, ask)?;
        stop_all(Some(person), repos, ask)?;
    }
    if repos.factors().recovery_codes_left(person)? > 0 {
        return Ok(RecoveryCodes { codes: Vec::new() });
    }
    Ok(new_recovery_codes(person, repos, ask)?)
}

/// Takes every second factor away, with the codes.
pub fn take_all(person: &Id<Person>, repos: &dyn Repos) -> Result<(), DbFault> {
    for passkey in repos.factors().passkeys_of(person)? {
        repos
            .factors()
            .remove_passkey(person, &passkey.key.credential_id)?;
    }
    repos.factors().remove_authenticator(person)?;
    repos.factors().set_recovery_codes(person, &[])
}

/// After a second factor was removed. With the last one go the codes.
pub fn removed(
    person: &Id<Person>,
    notice: Notice,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if !has_any(person, repos)? {
        if !repos.people().roles(person)?.is_empty() {
            return Err(ProblemCode::LastSecondFactor.into());
        }
        repos.factors().set_recovery_codes(person, &[])?;
    }
    ways_changed(repos, ask, person, notice)
}

/// People type them with or without the spaces, and in small letters.
fn recovery_hash(person: &Id<Person>, typed: &str, ask: &Ask<'_>) -> String {
    let code: String = typed
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| letter.to_ascii_uppercase())
        .collect();
    let root = &ask.secrets.root;
    root.mark_text(Purpose::RecoveryCode, &format!("{person}:{code}"))
}

/// Whether it is one of their codes. It uses the code up. One that was made for a record that went
/// into theirs still works.
pub fn shows(
    person: &Id<Person>,
    typed: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, DbFault> {
    for one in repos.joining().all_of(person)? {
        let hash = recovery_hash(&one, typed, ask);
        if repos.factors().use_recovery_code(person, &hash, ask.now)? > 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

fn new_recovery_codes(
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<RecoveryCodes, DbFault> {
    let codes: Vec<String> = std::iter::repeat_with(|| ask.random::<RECOVERY_BYTES>())
        .take(RECOVERY_CODES)
        .map(|bytes| in_groups(&totp::base32(&bytes)))
        .collect();
    let hashes: Vec<String> = codes
        .iter()
        .map(|code| recovery_hash(person, code, ask))
        .collect();
    repos.factors().set_recovery_codes(person, &hashes)?;
    let codes = codes.into_iter().map(|code| Token(Secret::new(code)));
    Ok(RecoveryCodes {
        codes: codes.collect(),
    })
}

/// Four letters and a space, which is easier to copy from paper.
fn in_groups(code: &str) -> String {
    let mut text = String::new();
    for (place, letter) in code.chars().enumerate() {
        if place > 0 && place.is_multiple_of(4) {
            text.push(' ');
        }
        text.push(letter);
    }
    text
}

impl Command for RenewRecoveryCodes {
    type Done = RecoveryCodes;
    const FACTS: Facts = Facts {
        name: "renew_recovery_codes",
        path: "/api/v1/auth/recovery-codes/renew",
        title: "Make new recovery codes",
        description: "Makes ten new recovery codes. The old ones no longer work.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<RecoveryCodes, Stop> {
        let person = ask.person()?;
        if !has_any(person, repos)? {
            return Err(ProblemCode::NotFound.into());
        }
        ways_changed(repos, ask, person, Notice::RecoveryCodesRenewed)?;
        Ok(new_recovery_codes(person, repos, ask)?)
    }
}
