//! The first set-up.

use jiff::Timestamp;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::{Owner, SetUp, SignedIn};
use openmind_core::access::{HeldRole, Need, Role, RoleAt, Scope};
use openmind_core::contact::Email;
use openmind_core::keys::{Purpose, same};
use openmind_core::money::Currency;
use openmind_core::sign_in::{Client, Proof, TRIES};
use openmind_core::slug::Slug;
use openmind_core::studio::StudioStyle;
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::sign_in::{ChallengeData, ChallengeKind, NewChallenge};
use openmind_ports::repos::team::NewGrant;
use openmind_ports::repos::{DomainEvent, NewCompany, Repos};

use super::{add_person, start_session, started};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, SessionChange, Stop};
use crate::card_accounts::made_up;
use crate::form::{Form, LONGEST_NAME};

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
        given: form.text("owner.given_name", &input.owner.given_name, LONGEST_NAME),
        family: form.maybe_text("owner.family_name", &input.owner.family_name, LONGEST_NAME),
    };
    let email = form.read("owner.email", &input.owner.email);
    let name = form.text("company_name", &input.company_name, LONGEST_NAME);
    let studio = input.studio_name.as_deref().unwrap_or_default();
    let studio = form.maybe_text("studio_name", studio, LONGEST_NAME);
    let locale = form.read("language", &input.language);
    let time_zone = form.read("time_zone", &input.time_zone);
    let currency = form.read::<Currency>("currency", &input.currency);
    form.check(
        "currency",
        currency.as_ref().map_or(true, |one| one.has_cents()),
    );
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
