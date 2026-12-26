//! Signing in with another service, such as Google. The person goes there, comes back with a code,
//! and we change the code for an answer about them before the change begins.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use openmind_contract::outside::{FinishOutsideSignIn, OutsideStarted, StartOutsideSignIn};
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::{SignInAnswer, Token};
use openmind_core::access::Need;
use openmind_core::id::{Challenge, Id, Person};
use openmind_core::keys::{Purpose, same};
use openmind_core::outside::{
    Asked, Identity, Provider, Returns, Vouched, code_challenge, read_answer,
};
use openmind_core::secret::Secret;
use openmind_core::sign_in::{Client, Proof};
use openmind_ports::database::DbFault;
use openmind_ports::http::Url;
use openmind_ports::outside_sign_in::{CodeExchange, OutsideSignIn};
use openmind_ports::repos::outside::ProviderRow;
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::sign_in::{ChallengeData, ChallengeKind};
use openmind_ports::repos::{Repos, Store};
use openmind_ports::service::FaultKind;

use super::providers::{client_secret, return_address, row_of};
use super::{add_person, begin_challenge, first_step_done, open_challenge, started_by};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, SessionChange, Stop};
use crate::actions::Failed;
use crate::actions::Input;
use crate::form::LONGEST_NAME;
use crate::run::{failed, read};

/// Worked out from the challenge, so none of them is stored.
fn mark(purpose: Purpose, id: &Id<Challenge>, ask: &Ask<'_>) -> Secret {
    let bytes = ask.secrets.root.mark(purpose, id.as_str());
    Secret::new(URL_SAFE_NO_PAD.encode(bytes))
}

impl Command for StartOutsideSignIn {
    type Done = OutsideStarted;
    const FACTS: Facts = Facts {
        name: "start_outside_sign_in",
        path: "/api/v1/auth/outside/start",
        title: "Begin a sign-in with another service",
        description: "Gives the address at the other service to send the person to. They come back to the page /sign-in/return with a code.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            provider: Provider::Google,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OutsideStarted, Stop> {
        let row = row_of(self.provider, repos)?;
        let data = ChallengeData {
            provider: Some(self.provider),
            ..ChallengeData::default()
        };
        let id = begin_challenge(ChallengeKind::OutsideSignIn, data, repos, ask)?;
        let address = way_there(&row, &id, ask).ok_or(ProblemCode::ServiceUnavailable)?;
        Ok(OutsideStarted {
            address: address.as_str().to_owned(),
            browser_secret: Token(mark(Purpose::OutsideBrowser, &id, ask)),
            challenge_id: id,
        })
    }
}

fn way_there(row: &ProviderRow, id: &Id<Challenge>, ask: &Ask<'_>) -> Option<Url> {
    let facts = row.provider.facts();
    let mode = match facts.returns {
        Returns::Fragment => "fragment",
        Returns::FormPost => "form_post",
    };
    let verifier = mark(Purpose::OutsideVerifier, id, ask);
    let address = Url::parse(facts.authorize)?
        .query("response_type", "code")
        .query("response_mode", mode)
        .query("client_id", &row.client_id)
        .query("redirect_uri", &return_address(row.provider, ask.origin))
        .query("scope", facts.scope)
        .query("state", id.as_str())
        .query("nonce", mark(Purpose::OutsideNonce, id, ask).reveal())
        .query("code_challenge", &code_challenge(verifier.reveal()))
        .query("code_challenge_method", "S256");
    Some(address)
}

/// Asks the other service what an action needs to know from it, if this is such an action. The
/// answer goes into [`Ask::outside`].
pub async fn before(
    services: &dyn OutsideSignIn,
    store: &dyn Store,
    ask: &Ask<'_>,
    (path, input): (&str, &str),
) -> Result<Option<Identity>, Failed> {
    if path != FinishOutsideSignIn::FACTS.path {
        return Ok(None);
    }
    let identity = identify(services, store, ask, input).await;
    identity.map(Some).map_err(|stop| failed(stop, ask))
}

async fn identify(
    services: &dyn OutsideSignIn,
    store: &dyn Store,
    ask: &Ask<'_>,
    input: &str,
) -> Result<Identity, Stop> {
    let sent: FinishOutsideSignIn = read(Input::Json(input))?;
    let mut row = Err(DbFault::Unavailable.into());
    store.look(&mut |repos| {
        row = opened(&sent, repos, ask).and_then(|provider| row_of(provider, repos));
        Ok(())
    })?;
    let row = row?;
    let exchange = CodeExchange {
        provider: row.provider,
        client_secret: client_secret(&row, ask)?,
        code: sent.code.0,
        verifier: mark(Purpose::OutsideVerifier, &sent.challenge_id, ask),
        return_address: return_address(row.provider, ask.origin),
        client_id: row.client_id,
    };
    let answer = services.exchange(&exchange).await;
    let answer = answer.map_err(|fault| problem_of(fault.kind))?;
    let nonce = mark(Purpose::OutsideNonce, &sent.challenge_id, ask);
    let asked = Asked {
        provider: exchange.provider,
        client_id: &exchange.client_id,
        nonce: nonce.reveal(),
    };
    let identity = read_answer(&answer, asked, ask.now);
    Ok(identity.map_err(|_| ProblemCode::ServiceUnavailable)?)
}

/// Only a refused code is something the person can mend, by beginning again.
fn problem_of(fault: FaultKind) -> ProblemCode {
    match fault {
        FaultKind::Refused => ProblemCode::WrongCode,
        FaultKind::SignIn
        | FaultKind::RateLimited
        | FaultKind::Down
        | FaultKind::NotFound
        | FaultKind::ChangedFormat => ProblemCode::ServiceUnavailable,
    }
}

/// The service that a sign-in still open was begun with, if this is the browser that began it.
fn opened(sent: &FinishOutsideSignIn, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Provider, Stop> {
    let id = &sent.challenge_id;
    let ours = mark(Purpose::OutsideBrowser, id, ask);
    let brought = sent.browser_secret.0.reveal();
    if !same(ours.reveal().as_bytes(), brought.as_bytes()) {
        return Err(ProblemCode::CodeOver.into());
    }
    let row = open_challenge(ChallengeKind::OutsideSignIn, id, repos, ask)?;
    Ok(row.data.provider.ok_or(ProblemCode::CodeOver)?)
}

impl Command for FinishOutsideSignIn {
    type Done = SignInAnswer;
    const FACTS: Facts = Facts {
        name: "finish_outside_sign_in",
        path: "/api/v1/auth/outside/finish",
        title: "Sign in with another service",
        description: "Signs in the person the other service names. Someone new becomes a client. Someone with a second factor has to show it next.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const SHOWN_ONCE: bool = true;

    /// Its challenge does not exist, because a real one is made at a sign-in.
    fn example() -> Self {
        let token = |text: &str| Token(Secret::new(text.to_owned()));
        Self {
            challenge_id: Id::example(1),
            browser_secret: token("from-the-first-step"),
            code: token("from-the-service"),
            client: Client::Web,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SignInAnswer, Stop> {
        let provider = opened(self, repos, ask)?;
        let identity = ask
            .outside
            .filter(|identity| identity.provider == provider)
            .ok_or(ProblemCode::ServiceUnavailable)?;
        let person = person_of(identity, repos, ask)?;
        repos.sign_in().use_up(&self.challenge_id, ask.now)?;
        first_step_done(repos, ask, person, (self.client, Proof::Outside))
    }

    fn session(done: &SignInAnswer) -> SessionChange {
        started_by(done)
    }
}

fn person_of(identity: &Identity, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Id<Person>, Stop> {
    let (provider, subject) = (identity.provider, identity.subject.as_str());
    if let Some(known) = repos.outside().person(provider, subject)? {
        return Ok(known);
    }
    let vouched = identity.email.as_ref().ok_or(ProblemCode::UseEmailCode)?;
    let person = match repos.people().who_signs_in(&vouched.email)? {
        Some(_) if !vouched.surely_theirs => return Err(ProblemCode::UseEmailCode.into()),
        Some(person) => {
            let email = &vouched.email;
            repos.people().confirm_email(&person, email, ask.now)?;
            person
        }
        None => new_person(identity, vouched, repos, ask)?,
    };
    repos
        .outside()
        .add_identity(&person, provider, subject, ask.now)?;
    Ok(person)
}

fn new_person(
    identity: &Identity,
    vouched: &Vouched,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Person>, Stop> {
    let name = PersonName {
        given: short(&identity.given_name),
        family: short(&identity.family_name),
    };
    add_person(repos, ask, name, &vouched.email, Some(ask.now))
}

/// A name from elsewhere follows our rules too, and can be mended later.
fn short(name: &str) -> String {
    let plain = name.trim().chars().filter(|letter| !letter.is_control());
    plain.take(LONGEST_NAME).collect()
}
