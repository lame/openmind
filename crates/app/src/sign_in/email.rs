//! Signing in by a code sent to an email address.

use jiff::Timestamp;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::{CodeSent, FinishEmailSignIn, SignInAnswer, StartEmailSignIn};
use openmind_core::access::Need;
use openmind_core::contact::Email;
use openmind_core::id::{Id, Person};
use openmind_core::keys::Purpose;
use openmind_core::locale::Locale;
use openmind_core::network::household_of;
use openmind_core::secret::Secret;
use openmind_core::sign_in::{
    CODE_LASTS, CODES_WITHIN, Client, CodeCheck, CodesSent, Proof, TRIES, after, check_code, code,
};
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::Repos;
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::sign_in::{ChallengeData, ChallengeKind, CodeAsked, NewChallenge};

use super::{add_person, first_step_done, started_by};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, SessionChange, Stop};
use crate::effects::address;
use crate::form::{Form, too_many};

impl Command for StartEmailSignIn {
    type Done = CodeSent;
    const FACTS: Facts = Facts {
        name: "start_email_sign_in",
        path: "/api/v1/auth/email/start",
        title: "Ask for a sign-in code",
        description: "Sends a code to an email address. The answer does not tell whether anyone has that address.",
        from: CalledFrom::OwnPages,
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
        let (email, language) = read_address(self, repos)?;
        let (subject, from) = (address_hash(&email, ask), from_hash(&email, ask));
        let asked = CodeAsked {
            subject: &subject,
            from: &from,
        };
        limit_codes(ChallengeKind::EmailCode, asked, repos, ask)?;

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
            from_hash: Some(from),
            data: ChallengeData {
                sealed: Some(sealed),
                language: Some(language.as_str().to_owned()),
                typed_at: Some(ask.origin.to_owned()),
                ..ChallengeData::default()
            },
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

/// Where the code goes, and in which language.
pub(super) fn read_address(
    typed: &StartEmailSignIn,
    repos: &dyn Repos,
) -> Result<(Email, Locale), Stop> {
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    let mut form = Form::default();
    let email: Result<Email, _> = form.read("email", &typed.email);
    let language = typed.language.as_deref();
    let language: Result<Locale, _> = language.map_or(Ok(company.default_locale), |language| {
        form.read("language", language)
    });
    form.finish()?;
    Ok((email?, language?))
}

pub fn address_hash(email: &Email, ask: &Ask<'_>) -> String {
    let root = &ask.secrets.root;
    root.mark_text(Purpose::AddressHash, email.as_str())
}

/// The address together with the network that asks. It tells nothing of the network by itself, not
/// even that two addresses were tried from the same one.
pub(super) fn from_hash(email: &Email, ask: &Ask<'_>) -> String {
    let about = format!("{} {}", household_of(ask.network), email.as_str());
    ask.secrets.root.mark_text(Purpose::NetworkHash, &about)
}

/// Nobody can fill a stranger's mailbox, guess at one address for long, or use up the codes of
/// someone who asks from elsewhere.
pub(super) fn limit_codes(
    kind: ChallengeKind,
    asked: CodeAsked<'_>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let window = ask.now.saturating_sub(CODES_WITHIN);
    let since = window.unwrap_or(Timestamp::MIN);
    repos.sign_in().forget_challenges(since)?;
    // A code ends a fixed time after it was sent, so its end tells when that was.
    let ending_after = after(since, CODE_LASTS);
    let sent = repos.sign_in().codes_sent(kind, asked, ending_after)?;
    check_sent(sent)
}

pub(super) fn check_sent(sent: CodesSent) -> Result<(), Stop> {
    if sent.allow_another() {
        Ok(())
    } else {
        Err(too_many(CODES_WITHIN))
    }
}

impl Command for FinishEmailSignIn {
    type Done = SignInAnswer;
    const FACTS: Facts = Facts {
        name: "finish_email_sign_in",
        path: "/api/v1/auth/email/finish",
        title: "Sign in with a code",
        description: "Signs in the person whose email address the code was sent to. Someone new becomes a client. Someone with a second factor has to show it next.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const SHOWN_ONCE: bool = true;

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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SignInAnswer, Stop> {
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
        let address = address(&ask.secrets.root, challenge.data.sealed.as_deref())?;
        let person = person_of(&address, repos, ask)?;
        first_step_done(repos, ask, person, (self.client, Proof::EmailCode))
    }

    fn session(done: &SignInAnswer) -> SessionChange {
        started_by(done)
    }
}

/// Who typed in the code that was sent to this address. So emails do arrive there.
pub(super) fn person_of(
    email: &Email,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Person>, Stop> {
    repos.consents().arrived(email)?;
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
