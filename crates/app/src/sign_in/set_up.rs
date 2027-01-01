//! The first set-up.

use jiff::Timestamp;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::{Owner, SetUp, SignedIn};
use openmind_core::access::{HeldRole, Need, Role, RoleAt, Scope};
use openmind_core::contact::Email;
use openmind_core::keys::{Purpose, same};
use openmind_core::sign_in::{Client, Proof, SET_UP_LASTS, TRIES};
use openmind_core::slug::Slug;
use openmind_core::studio::StudioStyle;
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::sign_in::{ChallengeData, ChallengeKind, NewChallenge};
use openmind_ports::repos::team::NewGrant;
use openmind_ports::repos::{DomainEvent, NewCompany, Repos};

use super::{add_person, start_session, started};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, SessionChange, Stop};
use crate::card_accounts::made_up;
use crate::form::Form;

/// A shorter set-up code could be guessed, so it opens nothing.
pub const SHORTEST_SET_UP_CODE: usize = 16;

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
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            code: EXAMPLE_SET_UP_CODE.into(),
            owner: Owner {
                given_name: "Ana".into(),
                family_name: "Diaz".into(),
                email: "ana@example.com".into(),
            },
            company_name: "Harbour Yoga".into(),
            studio_name: None,
            studio_style: StudioStyle::Classes,
            language: "en".into(),
            time_zone: "America/New_York".into(),
            currency: "USD".into(),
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
        check_set_up_code(self.code.as_typed(), repos, ask)?;
        let (company, name, email) = checked(self, ask)?;
        repos.company().found(&company, ask.now)?;
        // Nobody can connect a real account there, so without this one it could never take a card.
        if repos.try_out().is_one()? {
            made_up(&company.merchant, repos, ask)?;
        }
        let event = DomainEvent::CompanyFounded {
            company: company.company,
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        // The address is not proven yet. The first code sent to it does that.
        let person = add_person(repos, ask, name, &email, None)?;
        let first = NewGrant {
            id: ask.new_id()?,
            person: person.clone(),
            role: RoleAt {
                role: HeldRole::Named(Role::Owner),
                at: Scope::Company,
            },
            by: None,
        };
        repos.team().give(&first, ask.now)?;
        start_session(
            repos,
            ask,
            person,
            (Client::Web, Proof::EmailCode),
            SET_UP_LASTS,
        )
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
            from_hash: None,
            data: ChallengeData::default(),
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
        given: form.words("owner.given_name", &input.owner.given_name),
        family: form.words("owner.family_name", &input.owner.family_name),
    };
    let email = form.take("owner.email", &input.owner.email);
    let name = form.words("company_name", &input.company_name);
    let studio = form.maybe_words("studio_name", input.studio_name.as_ref());
    let locale = form.take("language", &input.language);
    let time_zone = form.take("time_zone", &input.time_zone);
    let currency = form.take("currency", &input.currency);
    form.check(
        "currency",
        currency.as_ref().map_or(true, |one| one.has_cents()),
    );
    form.finish()?;
    let studio_name = studio.unwrap_or_else(|| name.clone());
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
