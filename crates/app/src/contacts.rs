//! How people are reached, and who looks after whom.

use std::collections::BTreeSet;

use openmind_contract::me::Done;
use openmind_contract::people::{
    AddContact, ContactAdded, ContactAddress, MakeMainContact, RemoveContact, RemoveGuardian,
    SetGuardian,
};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::contact::Email;
use openmind_core::id::{ContactPoint, Id, Person};
use openmind_ports::decide::About;
use openmind_ports::effects::Notice;
use openmind_ports::repos::directory::{ContactRow, GuardianRow, Reach, Written};
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, RuledBy, Stop};
use crate::form::Form;
use crate::letting_in::{require_manager_of, takes_manager_of};
use crate::people::{check_reach, known, reached};
use crate::run::require;
use crate::sign_in::{tell, tell_at};

fn reach(address: &ContactAddress) -> Result<Reach, Refusal> {
    let mut form = Form::default();
    match address {
        ContactAddress::Email { email } => form.take("address.email", email).map(Reach::Email),
        ContactAddress::Phone { phone } => form.take("address.phone", phone).map(Reach::Phone),
    }
}

/// One of the ways to reach this person, if who asks may change them.
pub(crate) fn contact(
    person: &Id<Person>,
    id: &Id<ContactPoint>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<ContactRow, Stop> {
    check_reach(&known(person, repos)?.id, repos, ask)?;
    let mut rows = repos.directory().contacts(person)?.into_iter();
    let row = rows.find(|row| row.id == *id);
    Ok(row.ok_or(ProblemCode::NotFound)?)
}

/// Tells the main address, as it is before the change, so that nobody takes over in silence.
fn tell_main(
    person: &Id<Person>,
    own: &[ContactRow],
    notice: &Notice,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    for row in own.iter().filter(|row| row.is_main) {
        if let Reach::Email(address) = &row.reach {
            tell_at(address, (person, notice.clone()), repos, ask)?;
        }
    }
    Ok(())
}

/// Every email address among these, once each.
pub(crate) fn emails(rows: Vec<ContactRow>) -> BTreeSet<Email> {
    let emails = rows.into_iter().filter_map(|row| match row.reach {
        Reach::Email(email) => Some(email),
        Reach::Phone(_) => None,
    });
    emails.collect()
}

/// Tells each of these addresses of someone, so that whichever of them they read says it.
pub(crate) fn tell_each(
    person: &Id<Person>,
    emails: &BTreeSet<Email>,
    notice: &Notice,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(), Stop> {
    for email in emails {
        tell_at(email, (person, notice.clone()), repos, ask)?;
    }
    Ok(())
}

fn note(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let person = person.clone();
    let event = DomainEvent::ContactsChanged { person };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

impl Command for AddContact {
    type Done = ContactAdded;
    const FACTS: Facts = Facts {
        name: "add_contact",
        path: "/api/v1/people/contacts/add",
        title: "Add an email or a phone number",
        description: "Adds a way to reach someone. An email can become a way into the account, so an agent can only propose one.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            address: ContactAddress::Phone {
                phone: "+13055550123".into(),
            },
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    /// An email can become a way into the account, so an agent never adds one alone. A phone
    /// number signs nobody in.
    fn risk(&self) -> Risk {
        match self.address {
            ContactAddress::Email { .. } => Self::RISK,
            ContactAddress::Phone { .. } => Risk::Change,
        }
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        reached(&self.person_id, repos, self.risk())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ContactAdded, Stop> {
        let person = known(&self.person_id, repos)?.id;
        check_reach(&person, repos, ask)?;
        let reach = reach(&self.address)?;
        let own = repos.directory().contacts(&person)?;
        if own.iter().any(|row| row.reach == reach) {
            return Err(ProblemCode::AlreadyThere.into());
        }
        let contact_point_id = ask.new_id()?;
        if matches!(reach, Reach::Email(_)) {
            ask.check_not_at_desk()?;
            tell_main(&person, &own, &Notice::EmailAdded, repos, ask)?;
        }
        repos
            .directory()
            .add_contact(&person, &contact_point_id, &reach, Written::Later)?;
        note(&person, repos, ask)?;
        Ok(ContactAdded { contact_point_id })
    }
}

impl Command for RemoveContact {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_contact",
        path: "/api/v1/people/contacts/remove",
        title: "Remove an email or a phone number",
        description: "Removes a way to reach someone. If it was the main one, another takes its place. For an email that someone signs in with, it takes passes.adjust too.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            contact_point_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        let mut about = reached(&self.person_id, repos, self.risk())?;
        let own = repos.directory().contacts(&self.person_id)?;
        let is_it = |row: &ContactRow| row.id == self.contact_point_id && row.signs_in;
        if own.iter().any(is_it) {
            takes_manager_of(&[&self.person_id], &mut about, repos, ask)?;
        }
        Ok(about)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = &self.person_id;
        let row = contact(person, &self.contact_point_id, repos, ask)?;
        if row.signs_in {
            // Without it, another address could open the account.
            require_manager_of(&[person], repos, ask)?;
        }
        if let Reach::Email(address) = &row.reach {
            ask.check_not_at_desk()?;
            tell_at(address, (person, Notice::EmailRemoved), repos, ask)?;
        }
        repos.directory().remove_contact(person, &row)?;
        note(person, repos, ask)
    }
}

impl Command for MakeMainContact {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "make_main_contact",
        path: "/api/v1/people/contacts/make-main",
        title: "Choose the main email or phone number",
        description: "Messages go to it from now on.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            contact_point_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        reached(&self.person_id, repos, self.risk())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = &self.person_id;
        let row = contact(person, &self.contact_point_id, repos, ask)?;
        if matches!(row.reach, Reach::Email(_)) && !row.is_main {
            ask.check_not_at_desk()?;
            let own = repos.directory().contacts(person)?;
            tell_main(person, &own, &Notice::MainEmailChanged, repos, ask)?;
        }
        repos.directory().make_main(person, &row)?;
        note(person, repos, ask)
    }
}

fn note_family(person: Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::GuardiansChanged { person };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

/// Who gives the roles. Nobody else makes themselves someone's guardian, because it opens the passes
/// of the other.
fn gives_roles() -> Need {
    Need::Can(Permission::RolesEdit, Scope::Company)
}

/// Tells the one who is looked after, whoever else looks after them, and the new guardian.
fn tell_family(
    new: &GuardianRow,
    others: &[GuardianRow],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let directory = repos.directory();
    let (guardian, dependent) = (&new.guardian, &new.dependent);
    let mut own = emails(directory.contacts(dependent)?);
    // A child often has the address of a parent, who hears of it in their own words.
    for one in others.iter().chain([new]) {
        for email in emails(directory.contacts(&one.guardian)?) {
            own.remove(&email);
        }
    }
    tell_each(dependent, &own, &Notice::GuardianSet, (repos, ask))?;
    for other in others.iter().filter(|other| other.guardian != *guardian) {
        tell(&other.guardian, Notice::GuardianAdded, repos, ask)?;
    }
    Ok(tell(guardian, Notice::LooksAfter, repos, ask)?)
}

/// Someone works here no longer. Whom they were let look after while they did, they look after no
/// more.
pub(crate) fn end_with_role(
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let directory = repos.directory();
    let mut ended = directory.dependents(person)?;
    ended.retain(|row| row.with_role);
    for row in &ended {
        directory.remove_guardian(person, &row.dependent)?;
        note_family(row.dependent.clone(), repos, ask)?;
    }
    if !ended.is_empty() {
        tell(person, Notice::LooksAfterNoMore, repos, ask)?;
    }
    Ok(())
}

impl Command for SetGuardian {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_guardian",
        path: "/api/v1/people/guardians/set",
        title: "Let someone look after another",
        description: "Lets a person book or pay for another, such as a parent for a child. The other no longer signs in alone, and all of them are told. Only owners and admins can name themselves. For someone who works here, it ends with their last role.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            guardian_id: Id::example(1),
            dependent_id: Id::example(2),
            can_book: true,
            can_pay: true,
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        if repos.directory().get(&self.guardian_id)?.is_none() {
            return Ok(About::default());
        }
        let mut about = reached(&self.dependent_id, repos, self.risk())?;
        if about.takes.is_some() && ask.person().ok() == Some(&self.guardian_id) {
            about.takes_company.push(Permission::RolesEdit);
        }
        Ok(about)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        ask.check_not_at_desk()?;
        let directory = repos.directory();
        let guardian = known(&self.guardian_id, repos)?;
        let dependent = known(&self.dependent_id, repos)?.id;
        check_reach(&dependent, repos, ask)?;
        if guardian.id == *ask.person()? {
            require(ask.actor, &gives_roles())?;
        }
        // Nobody looks after themselves, not even by way of the other.
        let mut own = directory.guardians(&guardian.id)?.into_iter();
        if guardian.id == dependent || own.any(|row| row.guardian == dependent) {
            return Err(Refusal::fields(&[("guardian_id", FieldCode::WrongForm)]).into());
        }
        let new = GuardianRow {
            with_role: !repos.people().roles(&guardian.id)?.is_empty(),
            guardian: guardian.id,
            dependent: dependent.clone(),
            name: guardian.details.name,
            can_book: self.can_book,
            can_pay: self.can_pay,
        };
        let others = directory.guardians(&dependent)?;
        directory.set_guardian(&new)?;
        tell_family(&new, &others, repos, ask)?;
        note_family(dependent, repos, ask)
    }
}

impl Command for RemoveGuardian {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_guardian",
        path: "/api/v1/people/guardians/remove",
        title: "Stop looking after another",
        description: "The person no longer books or pays for the other.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            guardian_id: Id::example(1),
            dependent_id: Id::example(2),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        reached(&self.dependent_id, repos, self.risk())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        ask.check_not_at_desk()?;
        let (guardian, dependent) = (&self.guardian_id, &self.dependent_id);
        check_reach(&known(dependent, repos)?.id, repos, ask)?;
        if repos.directory().remove_guardian(guardian, dependent)? == 0 {
            return Err(ProblemCode::NotFound.into());
        }
        tell(guardian, Notice::LooksAfterNoMore, repos, ask)?;
        note_family(dependent.clone(), repos, ask)
    }
}
