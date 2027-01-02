//! The second step of a sign-in, and the same step again before something serious.

use jiff::Timestamp;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::{
    FinishSecondStep, SecondProof, SecondStep, SecondWay, SignedIn, StartConfirm,
};
use openmind_core::access::Need;
use openmind_core::id::{AuthSession, Id, Person};
use openmind_core::keys::Purpose;
use openmind_core::sign_in::{
    CODE_LASTS, CODES_WITHIN, Client, MOST_FAILED_STEPS, Proof, STRONG_LASTS, TRIES, Used, after,
};
use openmind_ports::database::DbFault;
use openmind_ports::effects::Notice;
use openmind_ports::repos::Repos;
use openmind_ports::repos::sign_in::{ChallengeData, ChallengeKind, ChallengeRow, NewChallenge};

use super::{authenticator, passkey, recovery, start_session, started, ways_changed};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, SessionChange, Stop};
use crate::form::too_many;

/// The second factors a person has. None: the first step is enough.
pub fn ways(repos: &dyn Repos, person: &Id<Person>) -> Result<Vec<SecondWay>, DbFault> {
    let mut ways = Vec::new();
    if !repos.factors().passkeys_of(person)?.is_empty() {
        ways.push(SecondWay::Passkey);
    }
    let app = repos.factors().authenticator(person)?;
    if app.as_ref().is_some_and(authenticator::confirmed) {
        ways.push(SecondWay::Authenticator);
    }
    if !ways.is_empty() && repos.factors().recovery_codes_left(person)? > 0 {
        ways.push(SecondWay::RecoveryCode);
    }
    Ok(ways)
}

pub(super) fn begin(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    person: Id<Person>,
    session: Option<Id<AuthSession>>,
) -> Result<SecondStep, Stop> {
    limit(&person, repos, ask)?;
    let ways = ways(repos, &person)?;
    let id = ask.new_id()?;
    let passkey = passkey::ask_for(&id, &person, repos, ask)?;
    repos.sign_in().add_challenge(&NewChallenge {
        id: Id::clone(&id),
        kind: ChallengeKind::SecondStep,
        subject_hash: subject(&person, ask),
        from_hash: None,
        data: ChallengeData {
            person: Some(person),
            session,
            ..ChallengeData::default()
        },
        tries_left: TRIES,
        expires_at: after(ask.now, CODE_LASTS),
    })?;
    Ok(SecondStep {
        challenge_id: id,
        ways,
        passkey,
    })
}

fn subject(person: &Id<Person>, ask: &Ask<'_>) -> String {
    let root = &ask.secrets.root;
    // Counted apart, so that whoever knows a PIN keeps nobody out anywhere else.
    if ask.actor.is_at_desk() {
        return root.mark_text(Purpose::SecondStep, &format!("{} desk", person.as_str()));
    }
    root.mark_text(Purpose::SecondStep, person.as_str())
}

/// Whoever knows a password or reads a mailbox still cannot guess at six digits for long.
fn limit(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let since = ask.now.saturating_sub(CODES_WITHIN);
    let ending_after = after(since.unwrap_or(Timestamp::MIN), CODE_LASTS);
    let subject = subject(person, ask);
    let failed = repos
        .sign_in()
        .count_failed(ChallengeKind::SecondStep, &subject, ending_after)?;
    if failed < MOST_FAILED_STEPS {
        Ok(())
    } else {
        Err(too_many(CODES_WITHIN))
    }
}

impl Command for FinishSecondStep {
    type Done = SignedIn;
    const FACTS: Facts = Facts {
        name: "finish_second_step",
        path: "/api/v1/auth/second-step/finish",
        title: "Show the second factor",
        description: "Ends a sign-in that asked for a second step, or makes a sign-in strong again for 10 minutes.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const SHOWN_ONCE: bool = true;

    /// Its challenge does not exist, because a real one is made at a sign-in.
    fn example() -> Self {
        Self {
            challenge_id: Id::example(1),
            proof: SecondProof::Authenticator {
                code: "123456".into(),
            },
            client: Client::Web,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SignedIn, Stop> {
        let challenge = repos
            .sign_in()
            .challenge(ChallengeKind::SecondStep, &self.challenge_id)?
            .filter(|challenge| is_open(challenge, ask))
            .ok_or(ProblemCode::CodeOver)?;
        let person = challenge.data.person.ok_or(ProblemCode::CodeOver)?;
        if challenge.facts.tries_left == TRIES {
            // Many could be begun before the first is tried.
            limit(&person, repos, ask)?;
        }
        let Some(proof) = proven(&person, self, repos, ask)? else {
            repos.sign_in().spend_try(&challenge.id)?;
            return Err(Stop::RefusedAndNoted(ProblemCode::WrongCode.into()));
        };
        repos.sign_in().use_up(&challenge.id, ask.now)?;
        if proof == Proof::RecoveryCode {
            // Whoever has one may have found the paper it stands on.
            ways_changed(repos, ask, &person, Notice::RecoveryCodeUsed)?;
        }
        match challenge.data.session {
            None => start_session(repos, ask, person, (self.client, proof), STRONG_LASTS),
            Some(session) => {
                let until = after(ask.now, STRONG_LASTS);
                repos.sign_in().strengthen(&session, proof, until)?;
                Ok(SignedIn {
                    person_id: person,
                    needs_name: false,
                    token: None,
                    cookie: None,
                })
            }
        }
    }

    fn session(done: &SignedIn) -> SessionChange {
        started(done)
    }
}

/// One that was begun by someone signed in is only for that same sign-in.
fn is_open(challenge: &ChallengeRow, ask: &Ask<'_>) -> bool {
    let facts = challenge.facts;
    let session = challenge.data.session.as_ref();
    facts.used == Used::No
        && facts.tries_left > 0
        && facts.expires_at > ask.now
        && (session.is_none() || session == ask.session)
}

fn proven(
    person: &Id<Person>,
    sent: &FinishSecondStep,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<Proof>, Stop> {
    let (right, proof) = match &sent.proof {
        SecondProof::Passkey(shown) => {
            let owner = passkey::owner(&sent.challenge_id, shown, repos, ask)?;
            (owner.as_ref() == Some(person), Proof::Passkey)
        }
        SecondProof::Authenticator { code } => (
            authenticator::shows(person, code.as_typed(), repos, ask)?,
            Proof::Authenticator,
        ),
        SecondProof::RecoveryCode { code } => {
            let is_right = recovery::shows(person, code.as_typed(), repos, ask)?;
            (is_right, Proof::RecoveryCode)
        }
    };
    Ok(right.then_some(proof))
}

impl Command for StartConfirm {
    type Done = SecondStep;
    const FACTS: Facts = Facts {
        name: "start_confirm",
        path: "/api/v1/auth/second-step/start",
        title: "Show my second factor again",
        description: "Begins the second step again for someone who is signed in, before something that needs a strong sign-in.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SecondStep, Stop> {
        let person = ask.person()?;
        let session = ask.session.ok_or(ProblemCode::NotFound)?;
        if ways(repos, person)?.is_empty() {
            return Err(ProblemCode::NotFound.into());
        }
        begin(repos, ask, person.clone(), Some(session.clone()))
    }
}
