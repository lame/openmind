//! Who decides about an account that holds something worth money, and how someone gets into theirs
//! again.

use openmind_contract::me::Done;
use openmind_contract::people::LetClientIn;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::typed::Held;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::contact::Email;
use openmind_core::id::{ContactPoint, Id, Merchant, Person};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::effects::Notice;
use openmind_ports::repos::directory::{ContactRow, Reach, Written};
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, RuledBy, Stop};
use crate::contacts::{contact, emails, tell_each};
use crate::form::Form;
use crate::people::{known, reached};
use crate::run::require;
use crate::saved_cards::forget_all_of;
use crate::sign_in::{end_all, recovery};

const MANAGES: Permission = Permission::PassesAdjust;

fn manages_at(merchant: &Id<Merchant>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    for studio in repos.places().studios()? {
        let rules = repos.places().rules(&studio.id)?;
        let need = Need::Can(MANAGES, Scope::Studio(studio.id));
        if rules.is_some_and(|rules| rules.merchant == *merchant)
            && require(ask.actor, &need).is_ok()
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// In a company of several owners, whoever decides over what a client has is a manager at each of
/// those whose client it is, or a child that they look after.
fn manages_all_of(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let merchants = repos.books().merchants()?;
    if merchants.len() < 2 {
        return Ok(true);
    }
    let directory = repos.directory();
    let mut family = vec![person.clone()];
    let dependents = directory.dependents(person)?.into_iter();
    family.extend(dependents.map(|row| row.dependent));
    let mut is_known = false;
    for merchant in merchants {
        if is_client(&family, &merchant.id, repos)? {
            is_known = true;
            if !manages_at(&merchant.id, repos, ask)? {
                return Ok(false);
            }
        }
    }
    // They work here, or their answers are kept and nobody knows for which of the owners.
    Ok(is_known || !repos.people().is_shut(person)?)
}

fn is_client(
    family: &[Id<Person>],
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    for person in family {
        if repos.directory().is_client_of(person, merchant)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Adds that it takes a manager of these clients.
pub(crate) fn takes_manager_of(
    people: &[&Id<Person>],
    about: &mut About,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let Some(takes) = &mut about.takes else {
        return Ok(());
    };
    takes.push(MANAGES);
    for person in people {
        if !manages_all_of(person, repos, ask)? {
            about.takes_company.push(MANAGES);
            break;
        }
    }
    Ok(())
}

pub(crate) fn require_manager_of(
    people: &[&Id<Person>],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    require(ask.actor, &Need::CanSomewhere(MANAGES))?;
    for person in people {
        if !manages_all_of(person, repos, ask)? {
            require(ask.actor, &Need::Can(MANAGES, Scope::Company))?;
        }
    }
    Ok(())
}

/// Ends all with which someone gets into an account by now, on every device, at every website and
/// for every program. An address keeps that only if it is `but`.
pub(crate) fn end_ways_in(
    person: &Id<Person>,
    but: Option<&Id<ContactPoint>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    repos.directory().close_emails(person, but)?;
    repos.factors().remove_password(person)?;
    repos.desk_computers().remove_pin(person)?;
    recovery::take_all(person, repos)?;
    for service in repos.accounts().services_of(person)? {
        repos.outside().remove_identities(person, service)?;
    }
    repos.agents().end_grants(Some(person), ask.now)?;
    Ok(end_all(person, repos, ask)?)
}

/// The email of someone who works here, as they told it to who asks, where one is needed.
pub(crate) fn own_email(
    typed: &impl Held<Value = Option<Email>>,
    is_needed: bool,
) -> Result<Option<Email>, Refusal> {
    match (Form::default().take("email", typed)?, is_needed) {
        (Some(email), true) => Ok(Some(email)),
        (None, true) => Err(Refusal::fields(&[("email", FieldCode::Missing)])),
        (Some(_), false) => Err(Refusal::fields(&[("email", FieldCode::WrongForm)])),
        (None, false) => Ok(None),
    }
}

/// From now on this email opens the account, and nothing else does that did before. All of their
/// addresses hear of it.
pub(crate) fn open_only_with(
    person: &Id<Person>,
    email: &Email,
    notice: &Notice,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(), Stop> {
    let holder = repos.people().who_signs_in(email)?;
    let opened_already = holder.as_ref() == Some(person);
    if holder.is_some_and(|holder| holder != *person)
        || repos.people().is_proven_by_another(person, email)?
    {
        return Err(ProblemCode::AddressTaken.into());
    }
    let directory = repos.directory();
    let reach = Reach::Email(email.clone());
    let find = |rows: Vec<ContactRow>| rows.into_iter().find(|row| row.reach == reach);
    if find(directory.contacts(person)?).is_none() {
        directory.add_contact(person, &ask.new_id()?, &reach, Written::Later)?;
    }
    let own = directory.contacts(person)?;
    let row = find(own.clone()).ok_or(ProblemCode::NotFound)?;
    if !opened_already {
        // As for a client who is let in with a new one.
        if repos.joining().is_paying(person)? {
            return Err(ProblemCode::WrongMoment.into());
        }
        forget_all_of(person, repos, ask)?;
    }
    end_ways_in(person, Some(&row.id), repos, ask)?;
    directory.let_in(person, &row.id)?;
    directory.make_main(person, &row)?;
    tell_each(person, &emails(own), notice, (repos, ask))?;
    let person = person.clone();
    let event = DomainEvent::ContactsChanged { person };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

impl Command for LetClientIn {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "let_client_in",
        path: "/api/v1/people/contacts/let-in",
        title: "Let a client sign in with a new email",
        description: "For someone who can't sign in with their old email any more. An email that staff wrote down later does not open an account that keeps a card or answers to forms, or that of someone who works here, until this is done. It forgets every saved card, so memberships then wait for another one, and tells every email of the client.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            contact_point_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::CanSomewhere(Permission::PeopleEdit)))
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        let mut about = reached(&self.person_id, repos, self.risk())?;
        takes_manager_of(&[&self.person_id], &mut about, repos, ask)?;
        Ok(about)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = known(&self.person_id, repos)?.id;
        let row = contact(&person, &self.contact_point_id, repos, ask)?;
        require_manager_of(&[&person], repos, ask)?;
        let directory = repos.directory();
        let own = directory.contacts(&person)?;
        // Whoever has an address that signs them in proves the new one themselves, and a guardian
        // signs in for a child, but not for someone who works here.
        let is_of_use = matches!(row.reach, Reach::Email(_))
            && own.iter().all(|row| !row.signs_in)
            && (directory.guardians(&person)?.is_empty()
                || !repos.people().roles(&person)?.is_empty());
        if !is_of_use || repos.joining().is_paying(&person)? {
            return Err(ProblemCode::WrongMoment.into());
        }
        forget_all_of(&person, repos, ask)?;
        directory.let_in(&person, &row.id)?;
        tell_each(&person, &emails(own), &Notice::LetIn, (repos, ask))?;
        let event = DomainEvent::ContactsChanged { person };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
