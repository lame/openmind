//! How people are reached, and who looks after whom.

use openmind_contract::me::Done;
use openmind_contract::people::{
    AddContact, ContactAdded, ContactAddress, MakeMainContact, RemoveContact, RemoveGuardian,
    SetGuardian,
};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{ContactPoint, Id, Person};
use openmind_ports::decide::About;
use openmind_ports::effects::Notice;
use openmind_ports::repos::directory::{ContactRow, GuardianRow, Reach};
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, RuledBy, Stop};
use crate::form::Form;
use crate::people::{check_reach, known, reached};
use crate::sign_in::tell_at;

fn reach(address: &ContactAddress) -> Result<Reach, Refusal> {
    let mut form = Form::default();
    match address {
        ContactAddress::Email { email } => form.read("address.email", email).map(Reach::Email),
        ContactAddress::Phone { phone } => form.read("address.phone", phone).map(Reach::Phone),
    }
}

/// One of the ways to reach this person, if who asks may change them.
fn contact(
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
                phone: "+13055550123".to_owned(),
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
            tell_main(&person, &own, &Notice::EmailAdded, repos, ask)?;
        }
        repos
            .directory()
            .add_contact(&person, &contact_point_id, &reach)?;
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
        description: "Removes a way to reach someone. If it was the main one, another takes its place.",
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
        if let Reach::Email(address) = &row.reach {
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

impl Command for SetGuardian {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_guardian",
        path: "/api/v1/people/guardians/set",
        title: "Let someone look after another",
        description: "Lets a person book or pay for another, such as a parent for a child. The other no longer signs in alone.",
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

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        if repos.directory().get(&self.guardian_id)?.is_none() {
            return Ok(About::default());
        }
        reached(&self.dependent_id, repos, self.risk())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let directory = repos.directory();
        let guardian = known(&self.guardian_id, repos)?;
        let dependent = known(&self.dependent_id, repos)?.id;
        check_reach(&dependent, repos, ask)?;
        // Nobody looks after themselves, not even by way of the other.
        let mut own = directory.guardians(&guardian.id)?.into_iter();
        if guardian.id == dependent || own.any(|row| row.guardian == dependent) {
            return Err(Refusal::fields(&[("guardian_id", FieldCode::WrongForm)]).into());
        }
        directory.set_guardian(&GuardianRow {
            guardian: guardian.id,
            dependent: dependent.clone(),
            name: guardian.details.name,
            can_book: self.can_book,
            can_pay: self.can_pay,
        })?;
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

    fn example() -> Self {
        Self {
            guardian_id: Id::example(1),
            dependent_id: Id::example(2),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let (guardian, dependent) = (&self.guardian_id, &self.dependent_id);
        if repos.directory().remove_guardian(guardian, dependent)? == 0 {
            return Err(ProblemCode::NotFound.into());
        }
        note_family(dependent.clone(), repos, ask)
    }
}
