//! An authenticator app as the second factor, and the codes for the day the phone is lost.

use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::{
    AuthenticatorStarted, ConfirmAuthenticator, RecoveryCodes, RemoveAuthenticator,
    RenewRecoveryCodes, StartAuthenticator, Token,
};
use openmind_core::access::Need;
use openmind_core::id::{Id, Person};
use openmind_core::keys::Purpose;
use openmind_core::secret::Secret;
use openmind_core::sign_in::{Proof, STRONG_LASTS, after};
use openmind_core::totp;
use openmind_ports::database::DbFault;
use openmind_ports::effects::Notice;
use openmind_ports::repos::Repos;
use openmind_ports::repos::factors::Authenticator;

use super::ways_changed;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Stop};

const RECOVERY_CODES: usize = 10;
/// Sixteen letters: too many to guess, so they need no slow hash.
const RECOVERY_BYTES: usize = 10;

fn confirmed(app: &Authenticator) -> bool {
    app.confirmed_at.is_some()
}

/// Whether the code is right now for the app this person has confirmed. It uses the code up.
pub fn shows(
    person: &Id<Person>,
    code: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, Stop> {
    match repos.factors().authenticator(person)?.filter(confirmed) {
        Some(app) => fits(&app, person, code, repos, ask),
        None => Ok(false),
    }
}

fn fits(
    app: &Authenticator,
    person: &Id<Person>,
    code: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, Stop> {
    let root = &ask.secrets.root;
    let secret = root
        .open(
            Purpose::AuthenticatorSecret,
            person.as_str(),
            &app.secret_sealed,
        )
        .map_err(|_| DbFault::Corrupt {
            column: "secret_sealed",
        })?;
    let step = totp::check(&secret, code, app.last_step, ask.now);
    if let Some(step) = step {
        repos.factors().use_authenticator(person, step, ask.now)?;
    }
    Ok(step.is_some())
}

/// People type them with or without the spaces, and in small letters.
pub fn recovery_hash(person: &Id<Person>, typed: &str, ask: &Ask<'_>) -> String {
    let code: String = typed
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| letter.to_ascii_uppercase())
        .collect();
    let root = &ask.secrets.root;
    root.mark_text(Purpose::RecoveryCode, &format!("{person}:{code}"))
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

impl Command for StartAuthenticator {
    type Done = AuthenticatorStarted;
    const FACTS: Facts = Facts {
        name: "start_authenticator",
        path: "/api/v1/auth/authenticator/start",
        title: "Add an authenticator app",
        description: "Makes the secret for an authenticator app, for someone who signed in within the last 10 minutes. It counts only after a code from the app was sent.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AuthenticatorStarted, Stop> {
        let person = ask.person()?;
        let app = repos.factors().authenticator(person)?;
        if app.as_ref().is_some_and(confirmed) {
            return Err(ProblemCode::AlreadyThere.into());
        }
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let mailbox = repos.people().mailbox(person)?;
        let account = mailbox.map_or_else(
            || company.name.clone(),
            |mailbox| mailbox.email.as_str().to_owned(),
        );
        let secret = Secret::new(totp::base32(&ask.random::<{ totp::SECRET_BYTES }>()));
        let root = &ask.secrets.root;
        let sealed = root
            .seal(
                Purpose::AuthenticatorSecret,
                person.as_str(),
                &secret,
                ask.random(),
            )
            .map_err(|_| DbFault::TooLarge)?;
        repos.factors().start_authenticator(person, &sealed)?;
        let address = Secret::new(totp::address(&company.name, &account, &secret));
        Ok(AuthenticatorStarted {
            secret: Token(secret),
            address: Token(address),
        })
    }
}

impl Command for ConfirmAuthenticator {
    type Done = RecoveryCodes;
    const FACTS: Facts = Facts {
        name: "confirm_authenticator",
        path: "/api/v1/auth/authenticator/confirm",
        title: "Confirm my authenticator app",
        description: "Turns the authenticator app on as a second factor, and answers the recovery codes. Every other browser and phone is signed out.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            code: "123456".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::SignedIn))
    }

    /// Wrong codes need no limit: whoever asks was just shown the secret.
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<RecoveryCodes, Stop> {
        let person = ask.person()?;
        let app = repos.factors().authenticator(person)?;
        let app = app.ok_or(ProblemCode::NotFound)?;
        if confirmed(&app) {
            return Err(ProblemCode::AlreadyThere.into());
        }
        if !fits(&app, person, &self.code, repos, ask)? {
            return Err(ProblemCode::WrongCode.into());
        }
        if let Some(session) = ask.session {
            let until = after(ask.now, STRONG_LASTS);
            repos
                .sign_in()
                .strengthen(session, Proof::Authenticator, until)?;
        }
        repos
            .sign_in()
            .end_other_sessions(person, ask.session, ask.now)?;
        ways_changed(repos, ask, person, Notice::SecondFactorAdded)?;
        Ok(new_recovery_codes(person, repos, ask)?)
    }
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
        let app = repos.factors().authenticator(person)?;
        app.filter(confirmed).ok_or(ProblemCode::NotFound)?;
        Ok(new_recovery_codes(person, repos, ask)?)
    }
}

impl Command for RemoveAuthenticator {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_authenticator",
        path: "/api/v1/auth/authenticator/remove",
        title: "Remove my authenticator app",
        description: "Turns the authenticator app off, with its recovery codes. It needs the second factor of the last 10 minutes.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        let app = repos.factors().authenticator(person)?;
        app.filter(confirmed).ok_or(ProblemCode::NotFound)?;
        repos.factors().remove_authenticator(person)?;
        repos.factors().set_recovery_codes(person, &[])?;
        ways_changed(repos, ask, person, Notice::SecondFactorRemoved)?;
        Ok(Done {})
    }
}
