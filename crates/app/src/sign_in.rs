//! The first set-up, and signing in by a code sent to an email address.

use jiff::Timestamp;
use openmind_contract::problem::{Param, ProblemCode};
use openmind_contract::sign_in::{
    CodeSent, FinishEmailSignIn, Owner, SetUp, SignedIn, StartEmailSignIn, Token,
};
use openmind_core::access::{Actor, Need, Role, RoleAt, Strength};
use openmind_core::contact::Email;
use openmind_core::id::{AuthSession, ContactPoint, Id, Person};
use openmind_core::keys::{Purpose, same, token, token_hash};
use openmind_core::locale::Locale;
use openmind_core::secret::Secret;
use openmind_core::sign_in::{
    CODE_LASTS, CODES_WITHIN, Client, CodeCheck, MOST_CODES, Proof, SEEN_EVERY, SESSION_LASTS,
    STRONG_LASTS, TRIES, after, check_code, code, strength,
};
use openmind_core::slug::Slug;
use openmind_core::studio::StudioStyle;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::people::{NewEmail, NewPerson, PersonName, SignsIn};
use openmind_ports::repos::sign_in::{ChallengeKind, NewChallenge, NewSession};
use openmind_ports::repos::{DomainEvent, Ending, NewCompany, Repos, Store};

use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, SessionChange, Stop};
use crate::effects::address;
use crate::form::{Form, LONGEST_NAME};

/// A shorter set-up code could be guessed, so it opens nothing.
const SHORTEST_SET_UP_CODE: usize = 16;

/// The set-up code of the examples, for tests. It is no secret.
pub const EXAMPLE_SET_UP_CODE: &str = "example-set-up-code";

impl Command for SetUp {
    type Done = SignedIn;
    const FACTS: Facts = Facts {
        name: "set_up",
        path: "/api/v1/set-up",
        title: "Set up a new instance",
        description: "Makes the company, its first studio and its owner, and signs the owner in. It works once, with the code the installer showed.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            code: EXAMPLE_SET_UP_CODE.to_owned(),
            owner: Owner {
                given_name: "Ana".to_owned(),
                family_name: "Diaz".to_owned(),
                email: "ana@example.com".to_owned(),
            },
            company_name: "Harbour Yoga".to_owned(),
            studio_name: None,
            studio_style: StudioStyle::Classes,
            language: "en".to_owned(),
            time_zone: "America/New_York".to_owned(),
            currency: "USD".to_owned(),
        }
    }

    /// The code is the permission.
    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SignedIn, Stop> {
        if repos.company().get()?.is_some() {
            return Err(ProblemCode::AlreadySetUp.into());
        }
        check_set_up_code(&self.code, repos, ask)?;
        let (company, name, email) = checked(self, ask)?;
        repos.company().found(&company, ask.now)?;
        let event = DomainEvent::CompanyFounded {
            company: company.company,
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        // The address is not proven yet. The first code sent to it does that.
        let person = add_person(repos, ask, name, &email, None)?;
        let grant = ask.new_id()?;
        repos
            .people()
            .add_company_role(&grant, &person, Role::Owner, ask.now)?;
        start_session(repos, ask, person, (Client::Web, Proof::EmailCode))
    }

    fn session(done: &SignedIn) -> SessionChange {
        started(done)
    }
}

/// Five wrong codes close the set-up until the installer sets a new code.
fn check_set_up_code(typed: &str, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let expected = ask
        .secrets
        .set_up_code
        .as_ref()
        .filter(|code| code.reveal().len() >= SHORTEST_SET_UP_CODE)
        .ok_or(ProblemCode::CodeOver)?;
    let about = |code: &str| ask.secrets.root.mark_text(Purpose::SetUpCode, code);
    let subject = about(expected.reveal());
    let kind = ChallengeKind::SetUp;
    if repos.sign_in().challenge_about(kind, &subject)?.is_none() {
        repos.sign_in().add_challenge(&NewChallenge {
            id: ask.new_id()?,
            kind,
            subject_hash: subject.clone(),
            sealed: None,
            language: None,
            tries_left: TRIES,
            expires_at: Timestamp::MAX,
        })?;
    }
    let challenge = repos
        .sign_in()
        .challenge_about(kind, &subject)?
        .filter(|challenge| challenge.facts.tries_left > 0)
        .ok_or(ProblemCode::CodeOver)?;
    if same(about(typed.trim()).as_bytes(), subject.as_bytes()) {
        return Ok(());
    }
    repos.sign_in().spend_try(&challenge.id)?;
    Err(Stop::RefusedAndNoted(ProblemCode::WrongCode.into()))
}

fn checked(input: &SetUp, ask: &Ask<'_>) -> Result<(NewCompany, PersonName, Email), Stop> {
    let mut form = Form::default();
    let person = PersonName {
        given: form.text("owner.given_name", &input.owner.given_name, LONGEST_NAME),
        family: form.maybe_text("owner.family_name", &input.owner.family_name, LONGEST_NAME),
    };
    let email = form.read("owner.email", &input.owner.email);
    let name = form.text("company_name", &input.company_name, LONGEST_NAME);
    let studio = input.studio_name.as_deref().unwrap_or_default();
    let studio = form.maybe_text("studio_name", studio, LONGEST_NAME);
    let locale = form.read("language", &input.language);
    let time_zone = form.read("time_zone", &input.time_zone);
    let currency = form.read("currency", &input.currency);
    form.finish()?;
    let studio_name = if studio.is_empty() {
        name.clone()
    } else {
        studio
    };
    let otherwise: Slug = "studio".parse().map_err(|_| ProblemCode::Unavailable)?;
    let company = NewCompany {
        company: ask.new_id()?,
        merchant: ask.new_id()?,
        studio: ask.new_id()?,
        studio_slug: Slug::of(&studio_name, &otherwise),
        name,
        studio_name,
        studio_style: input.studio_style,
        locale: locale?,
        time_zone: time_zone?,
        currency: currency?,
    };
    Ok((company, person, email?))
}

impl Command for StartEmailSignIn {
    type Done = CodeSent;
    const FACTS: Facts = Facts {
        name: "start_email_sign_in",
        path: "/api/v1/auth/email/start",
        title: "Ask for a sign-in code",
        description: "Sends a code to an email address. The answer does not tell whether anyone has that address.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            email: "ana@example.com".to_owned(),
            language: Some("en".to_owned()),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CodeSent, Stop> {
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let mut form = Form::default();
        let email: Result<Email, _> = form.read("email", &self.email);
        let language = self.language.as_deref();
        let language: Result<Locale, _> = language.map_or(Ok(company.default_locale), |language| {
            form.read("language", language)
        });
        form.finish()?;
        let (email, language) = (email?, language?);
        let subject = address_hash(&email, ask);
        limit_codes(&subject, repos, ask)?;

        let id = ask.new_id()?;
        let plain = Secret::new(email.as_str().to_owned());
        let root = &ask.secrets.root;
        let sealed = root
            .seal(Purpose::SignInAddress, "", &plain, ask.random())
            .map_err(|_| DbFault::TooLarge)?;
        let expires_at = after(ask.now, CODE_LASTS);
        repos.sign_in().add_challenge(&NewChallenge {
            id: Id::clone(&id),
            kind: ChallengeKind::EmailCode,
            subject_hash: subject,
            sealed: Some(sealed),
            language: Some(language.as_str().to_owned()),
            tries_left: TRIES,
            expires_at,
        })?;
        let effect = NewEffect {
            id: ask.new_id()?,
            once_key: format!("sign_in_code:{id}"),
            lane: format!("challenge:{id}"),
            effect: Effect::SendSignInCode(Id::clone(&id)),
            merchant: None,
            run_after: ask.now,
            give_up_at: expires_at,
        };
        repos.effects().add(&effect, ask.now)?;
        Ok(CodeSent {
            challenge_id: id,
            minutes: u8::try_from(CODE_LASTS.as_mins()).unwrap_or(u8::MAX),
        })
    }
}

fn address_hash(email: &Email, ask: &Ask<'_>) -> String {
    let root = &ask.secrets.root;
    root.mark_text(Purpose::AddressHash, email.as_str())
}

/// Nobody can fill a stranger's mailbox, or guess at one address for long.
fn limit_codes(subject: &str, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let window = ask.now.saturating_sub(CODES_WITHIN);
    let since = window.unwrap_or(Timestamp::MIN);
    repos.sign_in().forget_challenges(since)?;
    // A code ends a fixed time after it was sent, so its end tells when that was.
    let ending_after = after(since, CODE_LASTS);
    let kind = ChallengeKind::EmailCode;
    if repos
        .sign_in()
        .count_challenges(kind, subject, ending_after)?
        < MOST_CODES
    {
        return Ok(());
    }
    let mut refusal: Refusal = ProblemCode::TooManyRequests.into();
    let minutes = Param::Number(CODES_WITHIN.as_mins());
    refusal.params.insert("minutes".to_owned(), minutes);
    Err(refusal.into())
}

impl Command for FinishEmailSignIn {
    type Done = SignedIn;
    const FACTS: Facts = Facts {
        name: "finish_email_sign_in",
        path: "/api/v1/auth/email/finish",
        title: "Sign in with a code",
        description: "Signs in the person whose email address the code was sent to. Someone new becomes a client.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    /// Its challenge does not exist, because a real one is made at a sign-in.
    fn example() -> Self {
        Self {
            challenge_id: Id::example(1),
            code: "0123 4567".to_owned(),
            client: Client::Web,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SignedIn, Stop> {
        let challenge = repos
            .sign_in()
            .challenge(ChallengeKind::EmailCode, &self.challenge_id)?
            .ok_or(ProblemCode::CodeOver)?;
        let expected = code(&ask.secrets.root, &challenge.id);
        match check_code(&expected, &self.code, challenge.facts, ask.now) {
            CodeCheck::Over => return Err(ProblemCode::CodeOver.into()),
            CodeCheck::Wrong => {
                repos.sign_in().spend_try(&challenge.id)?;
                return Err(Stop::RefusedAndNoted(ProblemCode::WrongCode.into()));
            }
            CodeCheck::Right => repos.sign_in().use_up(&challenge.id, ask.now)?,
        }
        let person = person_of(
            &address(&ask.secrets.root, challenge.sealed.as_deref())?,
            repos,
            ask,
        )?;
        start_session(repos, ask, person, (self.client, Proof::EmailCode))
    }

    fn session(done: &SignedIn) -> SessionChange {
        started(done)
    }
}

fn person_of(email: &Email, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Id<Person>, Stop> {
    if let Some(person) = repos.people().who_signs_in(email)? {
        repos.people().confirm_email(&person, email, ask.now)?;
        return Ok(person);
    }
    // Their name is asked for next.
    let nameless = PersonName {
        given: String::new(),
        family: String::new(),
    };
    add_person(repos, ask, nameless, email, Some(ask.now))
}

fn add_person(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    name: PersonName,
    email: &Email,
    verified_at: Option<Timestamp>,
) -> Result<Id<Person>, Stop> {
    let id: Id<Person> = ask.new_id()?;
    let person = NewPerson {
        id: id.clone(),
        name,
        locale: None,
    };
    repos.people().add(&person, ask.now)?;
    let contact: Id<ContactPoint> = ask.new_id()?;
    repos.people().add_email(&NewEmail {
        id: contact,
        person: id.clone(),
        email: email.clone(),
        signs_in: SignsIn::Yes,
        verified_at,
    })?;
    let event = DomainEvent::PersonJoined { person: id.clone() };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(id)
}

fn start_session(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    person: Id<Person>,
    (client, proof): (Client, Proof),
) -> Result<SignedIn, Stop> {
    let secret = token(ask.random());
    let session: Id<AuthSession> = ask.new_id()?;
    repos.sign_in().add_session(
        &NewSession {
            id: session.clone(),
            person: person.clone(),
            token_hash: token_hash(secret.reveal()),
            client,
            proof,
            strong_until: Some(after(ask.now, STRONG_LASTS)),
            expires_at: after(ask.now, SESSION_LASTS),
        },
        ask.now,
    )?;
    let event = DomainEvent::SignedIn {
        person: person.clone(),
        session,
        proof,
    };
    repos.events().add(&event, ask.actor, ask.now)?;
    let name = repos.people().name(&person)?;
    let (token, cookie) = match client {
        Client::Web => (None, Some(secret)),
        Client::Ios | Client::Android => (Some(Token(secret)), None),
    };
    Ok(SignedIn {
        person_id: person,
        needs_name: name.is_none_or(|name| name.given.is_empty()),
        token,
        cookie,
    })
}

fn started(done: &SignedIn) -> SessionChange {
    let cookie = done.cookie.clone();
    cookie.map_or(SessionChange::None, SessionChange::Start)
}

/// Who a request comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub actor: Actor,
    pub session: Option<Id<AuthSession>>,
}

impl Caller {
    pub const VISITOR: Self = Self {
        actor: Actor::Visitor,
        session: None,
    };
}

/// The person whose session a token is, with the roles they have now. A visitor if it is no
/// longer good for anything.
pub fn caller(store: &dyn Store, token: Option<&str>, now: Timestamp) -> Result<Caller, DbFault> {
    let Some(token) = token else {
        return Ok(Caller::VISITOR);
    };
    let hash = token_hash(token);
    let mut found = None;
    store.look(&mut |repos| {
        found = match repos.sign_in().session(&hash, now)? {
            None => None,
            Some(session) => {
                let roles = repos.people().roles(&session.person)?;
                Some((session, roles))
            }
        };
        Ok(())
    })?;
    let Some((session, roles)) = found else {
        return Ok(Caller::VISITOR);
    };
    if after(session.last_seen_at, SEEN_EVERY) <= now {
        store.change(&mut |repos| {
            let expires_at = after(now, SESSION_LASTS);
            repos.sign_in().seen(&session.id, now, expires_at)?;
            Ok(Ending::Keep)
        })?;
    }
    Ok(Caller {
        actor: Actor::Person {
            strength: may_be_strong(&roles, session.proof, strength(session.strong_until, now)),
            id: session.person,
            roles,
        },
        session: Some(session.id),
    })
}

/// A code by email is strong enough for a client's own affairs. Staff need more, because their
/// mailbox may be open on the desk.
fn may_be_strong(roles: &[RoleAt], proof: Proof, strength: Strength) -> Strength {
    match proof {
        Proof::Passkey | Proof::Authenticator => strength,
        Proof::EmailCode if roles.is_empty() => strength,
        Proof::EmailCode => Strength::Usual,
    }
}
