//! An authenticator app as the second factor.

use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::{
    AuthenticatorStarted, ConfirmAuthenticator, RecoveryCodes, RemoveAuthenticator,
    StartAuthenticator, Token,
};
use openmind_core::access::Need;
use openmind_core::id::{Id, Person};
use openmind_core::keys::Purpose;
use openmind_core::secret::Secret;
use openmind_core::sign_in::Proof;
use openmind_core::totp;
use openmind_ports::database::DbFault;
use openmind_ports::effects::Notice;
use openmind_ports::repos::Repos;
use openmind_ports::repos::factors::Authenticator;

use super::{end_all, recovery};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Stop};

pub fn confirmed(app: &Authenticator) -> bool {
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

/// It is sealed for one record. If it came from another that went into this one, it still says so.
fn secret_of(
    sealed: &str,
    column: &'static str,
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Secret, DbFault> {
    let root = &ask.secrets.root;
    let all = repos.joining().all_of(person)?.into_iter();
    let mut opened = all.filter_map(|one| {
        root.open(Purpose::AuthenticatorSecret, one.as_str(), sealed)
            .ok()
    });
    opened.next().ok_or(DbFault::Corrupt { column })
}

fn fits(
    app: &Authenticator,
    person: &Id<Person>,
    code: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, Stop> {
    let secret = secret_of(&app.secret_sealed, "secret_sealed", person, repos, ask)?;
    let step = totp::check(&secret, code, app.last_step, ask.now);
    if let Some(step) = step {
        repos.factors().use_authenticator(person, step, ask.now)?;
    }
    Ok(step.is_some())
}

impl Command for StartAuthenticator {
    type Done = AuthenticatorStarted;
    const FACTS: Facts = Facts {
        name: "start_authenticator",
        path: "/api/v1/auth/authenticator/start",
        title: "Add an authenticator app",
        description: "Makes the secret for an authenticator app, for someone who signed in within the last 10 minutes. It counts only after a code from the app was sent. Starting again while an app is on replaces it once the new one is confirmed, and needs the second factor of the last 10 minutes.",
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
        recovery::check_may_add(person, repos, ask)?;
        let app = repos.factors().authenticator(person)?;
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
        if app.as_ref().is_some_and(confirmed) {
            repos.factors().start_other_authenticator(person, &sealed)?;
        } else {
            repos.factors().start_authenticator(person, &sealed)?;
        }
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
        description: "Turns the authenticator app on as a second factor. With the first second factor come the recovery codes, every other browser and phone is signed out, and every program that acts for this person is stopped. Replacing an app signs out every other browser and phone too.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            code: "123456".into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::SignedIn))
    }

    /// Wrong codes need no limit: whoever asks was just shown the secret.
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<RecoveryCodes, Stop> {
        let person = ask.person()?;
        let before = recovery::check_may_add(person, repos, ask)?;
        let app = repos.factors().authenticator(person)?;
        let app = app.ok_or(ProblemCode::NotFound)?;
        if confirmed(&app) {
            return confirm_other(person, &app, self.code.as_typed(), repos, ask);
        }
        if !fits(&app, person, self.code.as_typed(), repos, ask)? {
            return Err(ProblemCode::WrongCode.into());
        }
        recovery::added(
            person,
            (Proof::Authenticator, Notice::SecondFactorAdded),
            before,
            repos,
            ask,
        )
    }
}

/// Turns a waiting app into the one that counts, with its first code.
fn confirm_other(
    person: &Id<Person>,
    app: &Authenticator,
    code: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<RecoveryCodes, Stop> {
    let waiting = app
        .next_sealed
        .as_deref()
        .ok_or(ProblemCode::AlreadyThere)?;
    let secret = secret_of(waiting, "next_sealed", person, repos, ask)?;
    let step = totp::check(&secret, code, 0, ask.now).ok_or(ProblemCode::WrongCode)?;
    repos
        .factors()
        .take_other_authenticator(person, step, ask.now)?;
    // The app changes mostly because the phone is gone, and it may be signed in.
    end_all(person, repos, ask)?;
    recovery::added(
        person,
        (Proof::Authenticator, Notice::SecondFactorAdded),
        recovery::Before::Some,
        repos,
        ask,
    )
}

impl Command for RemoveAuthenticator {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_authenticator",
        path: "/api/v1/auth/authenticator/remove",
        title: "Remove my authenticator app",
        description: "Turns the authenticator app off. It needs the second factor of the last 10 minutes. Whoever works here keeps at least one second factor.",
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
        recovery::removed(person, Notice::SecondFactorRemoved, repos, ask)?;
        Ok(Done {})
    }
}
