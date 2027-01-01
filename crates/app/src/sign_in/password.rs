//! Signing in with a password. Who forgot it signs in with an emailed code and sets another.

use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sign_in::{PasswordSignIn, SetPassword, SignInAnswer, Token};
use openmind_core::access::Need;
use openmind_core::contact::Email;
use openmind_core::id::{Challenge, Id, Person};
use openmind_core::password::{PasswordHash, WeakPassword, check_strength, waste_time};
use openmind_core::secret::Secret;
use openmind_core::sign_in::{
    CODES_WITHIN, Client, PASSWORD_TRIES, PASSWORD_TRIES_IN_ALL, Proof, Used, after,
};
use openmind_ports::database::DbFault;
use openmind_ports::effects::Notice;
use openmind_ports::repos::Repos;
use openmind_ports::repos::sign_in::{ChallengeData, ChallengeKind, ChallengeRow, NewChallenge};

use super::email::{address_hash, from_hash};
use super::{end_all, first_step_done, started_by, ways_changed};
use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, SessionChange, Stop};
use crate::agents::stop_all;
use crate::form::{Form, too_many};

fn example_password() -> Token {
    Token(Secret::new("three blue teapots".to_owned()))
}

impl Command for PasswordSignIn {
    type Done = SignInAnswer;
    const FACTS: Facts = Facts {
        name: "sign_in_with_password",
        path: "/api/v1/auth/password/sign-in",
        title: "Sign in with a password",
        description: "Signs a person in. The answer does not tell whether the address or the password was wrong. Someone with a second factor has to show it next.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            email: "ana@example.com".to_owned(),
            password: example_password(),
            client: Client::Web,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SignInAnswer, Stop> {
        let mut form = Form::default();
        let email: Result<Email, _> = form.read("email", &self.email);
        form.finish()?;
        let email = email?;
        let from_here = tries(from_hash(&email, ask), PASSWORD_TRIES, repos, ask)?;
        let in_all = tries(address_hash(&email, ask), PASSWORD_TRIES_IN_ALL, repos, ask)?;
        let Some(person) = whose(&email, &self.password.0, repos)? else {
            count_wrong(from_here, repos, ask)?;
            count_wrong(in_all, repos, ask)?;
            return Err(Stop::RefusedAndNoted(ProblemCode::WrongPassword.into()));
        };
        // Those from elsewhere were someone else's, and still count.
        if let Some(tries) = from_here.row {
            repos.sign_in().use_up(&tries.id, ask.now)?;
        }
        first_step_done(repos, ask, person, (self.client, Proof::Password))
    }

    fn session(done: &SignInAnswer) -> SessionChange {
        started_by(done)
    }
}

/// The wrong tries of the last hour about one thing.
struct Tries {
    subject: String,
    most: u8,
    /// `None`: there were none yet.
    row: Option<ChallengeRow>,
}

/// Refuses when there were too many.
fn tries(subject: String, most: u8, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Tries, Stop> {
    let row = repos
        .sign_in()
        .challenge_about(ChallengeKind::Password, &subject)?
        .filter(|row| row.facts.used == Used::No && row.facts.expires_at > ask.now);
    match &row {
        Some(row) if row.facts.tries_left == 0 => Err(too_many(CODES_WITHIN)),
        Some(_) | None => Ok(Tries { subject, most, row }),
    }
}

fn count_wrong(tries: Tries, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    if let Some(row) = tries.row {
        return repos.sign_in().spend_try(&row.id);
    }
    let id: Id<Challenge> = ask.new_id()?;
    repos.sign_in().add_challenge(&NewChallenge {
        id: id.clone(),
        kind: ChallengeKind::Password,
        subject_hash: tries.subject,
        from_hash: None,
        data: ChallengeData::default(),
        tries_left: tries.most,
        expires_at: after(ask.now, CODES_WITHIN),
    })?;
    repos.sign_in().spend_try(&id)
}

/// Takes the same time whether or not anyone has the address or a password.
fn whose(
    email: &Email,
    password: &Secret,
    repos: &dyn Repos,
) -> Result<Option<Id<Person>>, DbFault> {
    let person = repos.people().who_signs_in(email)?;
    let hash = match &person {
        Some(person) => repos.factors().password(person)?,
        None => None,
    };
    let Some(hash) = hash else {
        waste_time(password);
        return Ok(None);
    };
    Ok(person.filter(|_| hash.fits(password)))
}

impl Command for SetPassword {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_password",
        path: "/api/v1/auth/password/set",
        title: "Set my password",
        description: "Sets or replaces the password of the person who asks, who must have signed in within the last 10 minutes. Every other browser and phone is signed out, and every program that acts for this person is stopped.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            password: example_password(),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        check_strength(&self.password.0)
            .map_err(|weak| Refusal::fields(&[("password", weakness(weak))]))?;
        let hash = PasswordHash::make(&self.password.0, ask.random())
            .map_err(|_| ProblemCode::Unavailable)?;
        repos.factors().set_password(person, &hash, ask.now)?;
        end_all(person, repos, ask)?;
        // Whoever knew the old one may have connected a program.
        stop_all(Some(person), repos, ask)?;
        ways_changed(repos, ask, person, Notice::PasswordChanged)?;
        Ok(Done {})
    }
}

fn weakness(weak: WeakPassword) -> FieldCode {
    match weak {
        WeakPassword::TooShort => FieldCode::TooShort,
        WeakPassword::TooLong => FieldCode::TooLong,
        WeakPassword::WellKnown => FieldCode::WellKnown,
    }
}
