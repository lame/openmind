//! Who decides about an account that holds something worth money, and how someone gets into theirs
//! again.

use openmind_contract::me::Done;
use openmind_contract::people::LetClientIn;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::id::{Id, Merchant, Person};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::effects::Notice;
use openmind_ports::repos::directory::Reach;
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::contacts::{contact, emails, tell_each};
use crate::people::{known, reached};
use crate::run::require;
use crate::saved_cards::forget_all_of;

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
    // Their answers are kept, and nobody knows for which of the owners.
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

impl Command for LetClientIn {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "let_client_in",
        path: "/api/v1/people/contacts/let-in",
        title: "Let a client sign in with a new email",
        description: "For someone who can't sign in with their old email any more. An email that staff wrote down later does not open an account that keeps a card or answers to forms, until this is done. It forgets every saved card, so memberships then wait for another one, and tells every email of the client.",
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
        // signs in for a child.
        let is_of_use = matches!(row.reach, Reach::Email(_))
            && own.iter().all(|row| !row.signs_in)
            && directory.guardians(&person)?.is_empty();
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
