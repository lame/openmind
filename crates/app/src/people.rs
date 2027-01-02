//! The people a company knows, as its staff look them up and keep them.

use std::collections::BTreeMap;

use jiff::civil::Date;
use openmind_contract::bookings::PassInfo;
use openmind_contract::me::Done;
use openmind_contract::people::{
    ArchivePerson, ChangePerson, Contact, ContactAddress, CreatePerson, GetPerson, Glance,
    Guardianship, HeldClientLevel, ListPeople, People, PersonCreated, PersonDetails, PersonLine,
    PersonRecord, RestorePerson, StaffInList,
};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{Actor, ApiScope, HeldRole, Need, Permission, Role, RoleAt, Scope};
use openmind_core::id::{Id, Person};
use openmind_core::pass::PassState;
use openmind_core::search::starts;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::directory::{
    ContactRow, Details, DirectoryLine, DirectoryRow, GuardianRow, Page, Presence, Reach, Whom,
    Written,
};
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::schedule::UsedBy;
use openmind_ports::repos::{DomainEvent, Repos, Saved};

use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::Form;
use crate::memberships::is_member;
use crate::passes::told;
use crate::passes::worth::earliest_today;
use crate::photos::for_staff;
use crate::plan::check_unused;
use crate::run::require;

const USUAL_PAGE: u32 = 50;
const LONGEST_PAGE: u32 = 200;

/// Someone the staff can see.
pub fn known(person: &Id<Person>, repos: &dyn Repos) -> Result<DirectoryRow, Stop> {
    let row = repos.directory().get(person)?;
    Ok(row.ok_or(ProblemCode::NotFound)?)
}

fn is_owner(roles: &[RoleAt]) -> bool {
    let mut roles = roles.iter();
    roles.any(|held| held.role == HeldRole::Named(Role::Owner))
}

/// Whoever can change how someone is reached can soon sign in as them. So for someone who works
/// here, that is only for who could give them their role, and for an owner only for an owner.
pub fn check_reach(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let held = repos.people().roles(person)?;
    if held.is_empty() {
        return Ok(());
    }
    let gives_roles = Need::Can(Permission::RolesEdit, Scope::Company);
    require(ask.actor, &Need::Strong(Box::new(gives_roles)))?;
    let by_owner = matches!(ask.actor, Actor::Person { roles, .. } if is_owner(roles));
    if is_owner(&held) && !by_owner {
        return Err(ProblemCode::NotAllowed.into());
    }
    Ok(())
}

/// Someone whose way to be reached is changed.
pub fn reached(person: &Id<Person>, repos: &dyn Repos, risk: Risk) -> Result<About, Stop> {
    if repos.directory().get(person)?.is_none() {
        return Ok(About::default());
    }
    let held = repos.people().roles(person)?;
    let is_of_staff = !held.is_empty();
    // Whoever can change how a colleague is reached can soon sign in as them.
    let takes_company = is_of_staff.then_some(Permission::RolesEdit);
    Ok(About {
        owner: Some(person.clone()),
        takes_company: takes_company.into_iter().collect(),
        needs_strong: is_of_staff,
        needs_person: is_of_staff,
        role: is_owner(&held).then_some(RoleAt {
            role: HeldRole::Named(Role::Owner),
            at: Scope::Company,
        }),
        ..about::takes(vec![Permission::PeopleEdit], risk)
    })
}

pub(crate) fn line(row: DirectoryLine) -> PersonLine {
    let photo = for_staff(&row.id, row.photo.as_ref());
    PersonLine {
        person_id: row.id,
        given_name: row.name.given,
        family_name: row.name.family,
        email: row.email.map(|email| email.as_str().to_owned()),
        phone: row.phone.map(|phone| phone.as_str().to_owned()),
        tag_ids: row.tags,
        archived: row.presence == Presence::Archived,
        photo,
        glance: None,
    }
}

/// Adds to each line what they come with, and when they last came.
fn glanced(mut people: People, repos: &dyn Repos, ask: &Ask<'_>) -> Result<People, DbFault> {
    let whose: Vec<_> = people
        .items
        .iter()
        .map(|one| one.person_id.clone())
        .collect();
    let today = earliest_today(repos, ask.now)?;
    let last = repos.directory().last_visits(&whose, ask.now, today)?;
    let mut passes: BTreeMap<Id<Person>, Vec<PassInfo>> = BTreeMap::new();
    for pass in repos.passes().open_of(&whose)? {
        let person = pass.person.clone();
        let pass = told(pass, today);
        // A member also has the pass of the next period ahead of it.
        let is_open = matches!(pass.state, PassState::Active | PassState::Paused);
        if is_open && pass.left != Some(0) && pass.from.is_none() {
            passes.entry(person).or_default().push(pass);
        }
    }
    for held in passes.values_mut() {
        held.sort_by_key(|pass| pass.state == PassState::Paused);
    }
    for line in &mut people.items {
        line.glance = Some(Glance {
            passes: passes.remove(&line.person_id).unwrap_or_default(),
            last_visit: last.get(&line.person_id).copied(),
        });
    }
    Ok(people)
}

/// The same line for one person. For a record that was joined with another, it is the other one.
pub(crate) fn one(person: &Id<Person>, repos: &dyn Repos) -> Result<PersonLine, Stop> {
    let id = repos.joining().now_of(person)?;
    let row = known(&id, repos)?;
    let contacts = repos.directory().contacts(&id)?;
    let main = || contacts.iter().filter(|contact| contact.is_main);
    let email = main().find_map(|contact| match &contact.reach {
        Reach::Email(email) => Some(email.as_str().to_owned()),
        Reach::Phone(_) => None,
    });
    let phone = main().find_map(|contact| match &contact.reach {
        Reach::Phone(phone) => Some(phone.as_str().to_owned()),
        Reach::Email(_) => None,
    });
    let photo = repos.photos().photo(&id)?;
    Ok(PersonLine {
        photo: for_staff(&id, photo.as_ref().map(|file| &file.id)),
        given_name: row.details.name.given,
        family_name: row.details.name.family,
        email,
        phone,
        tag_ids: repos.tags().of(&id)?,
        archived: row.presence == Presence::Archived,
        person_id: id,
        glance: None,
    })
}

/// One more than was asked for says that there is a page after this one.
fn page(mut rows: Vec<DirectoryLine>, most: u32) -> People {
    let most = usize::try_from(most).unwrap_or(usize::MAX);
    let more = rows.len() > most;
    rows.truncate(most);
    let next = rows.last().filter(|_| more).map(|row| row.id.clone());
    People {
        items: rows.into_iter().map(line).collect(),
        next,
    }
}

impl Query for ListPeople {
    type Answer = People;
    const FACTS: Facts = Facts {
        name: "list_people",
        path: "/api/v1/people",
        title: "Look people up",
        description: "Everyone by family name, those with a tag, or those a search finds by name, email or the end of a phone number.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            at_a_glance: true,
            ..Self::default()
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleView)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<People, Stop> {
        let most = self.limit.unwrap_or(USUAL_PAGE);
        if !(1..=LONGEST_PAGE).contains(&most) {
            return Err(Refusal::fields(&[("limit", FieldCode::WrongForm)]).into());
        }
        let page_asked = Page {
            after: self.after.as_ref(),
            most: most.saturating_add(1),
        };
        let directory = repos.directory();
        let whom = match self.staff {
            StaffInList::Too => Whom::Everyone,
            StaffInList::Without => Whom::Clients,
            StaffInList::Only => Whom::Staff,
        };
        let people = match (self.search.as_deref(), &self.tag_id) {
            (Some(typed), _) => found(typed, most, repos)?,
            (None, Some(tag)) => page(directory.list_tagged(tag, page_asked)?, most),
            (None, None) => page(directory.list(page_asked, whom)?, most),
        };
        if self.at_a_glance {
            Ok(glanced(people, repos, ask)?)
        } else {
            Ok(people)
        }
    }
}

/// The best of what was found. There is no next page: more letters find the right one sooner.
pub(crate) fn found(typed: &str, most: u32, repos: &dyn Repos) -> Result<People, DbFault> {
    let starts = starts(typed);
    let rows = if starts.is_empty() {
        Vec::new()
    } else {
        repos.directory().find(&starts, most)?
    };
    Ok(People {
        items: rows.into_iter().map(line).collect(),
        next: None,
    })
}

fn details(row: Details) -> PersonDetails {
    PersonDetails {
        given_name: row.name.given.into(),
        family_name: row.name.family.into(),
        pronouns: row.pronouns.into(),
        born_on: row.born_on.map(|day| day.to_string().into()),
        language: row.locale.map(|locale| locale.as_str().into()),
    }
}

pub(crate) fn address(reach: Reach) -> ContactAddress {
    match reach {
        Reach::Email(email) => ContactAddress::Email {
            email: email.as_str().into(),
        },
        Reach::Phone(phone) => ContactAddress::Phone {
            phone: phone.as_str().into(),
        },
    }
}

/// How they are reached. `is_shut`: an email that was written down later does not let them in.
pub(crate) fn contact(row: ContactRow, is_shut: bool) -> Contact {
    let is_email = matches!(row.reach, Reach::Email(_));
    Contact {
        kept_closed: is_shut && is_email && row.was_added_later && !row.signs_in,
        contact_point_id: row.id,
        address: address(row.reach),
        main: row.is_main,
        signs_in: row.signs_in,
    }
}

pub(crate) fn guardianship(row: GuardianRow, of: &Id<Person>) -> Guardianship {
    Guardianship {
        person_id: if row.guardian == *of {
            row.dependent
        } else {
            row.guardian
        },
        given_name: row.name.given,
        family_name: row.name.family,
        can_book: row.can_book,
        can_pay: row.can_pay,
    }
}

fn levels(person: &Id<Person>, repos: &dyn Repos) -> Result<Vec<HeldClientLevel>, DbFault> {
    let held = repos.levels().held_by(person)?.into_iter();
    let held = held.map(|(id, held)| HeldClientLevel {
        person_level_id: id,
        client_level_id: held.level,
        name: held.name,
        last_day: held.last_day,
    });
    Ok(held.collect())
}

impl Query for GetPerson {
    type Answer = PersonRecord;
    const FACTS: Facts = Facts {
        name: "get_person",
        path: "/api/v1/people/one",
        title: "One person",
        description: "What the company knows about one person: how to reach them, their family here, tags and levels. For a record that was joined with another, it is the other one.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleView)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<PersonRecord, Stop> {
        let id = &repos.joining().now_of(&self.person_id)?;
        let row = known(id, repos)?;
        let directory = repos.directory();
        let family = |rows: Vec<GuardianRow>| {
            let rows = rows.into_iter();
            rows.map(|row| guardianship(row, id)).collect()
        };
        let is_shut = repos.people().is_shut(id)?;
        let contacts = directory.contacts(id)?.into_iter();
        let photo = repos.photos().photo(id)?;
        Ok(PersonRecord {
            person_id: id.clone(),
            details: details(row.details),
            photo: for_staff(id, photo.as_ref().map(|file| &file.id)),
            archived: row.presence == Presence::Archived,
            is_staff: !repos.people().roles(id)?.is_empty(),
            contacts: contacts.map(|row| contact(row, is_shut)).collect(),
            guardians: family(directory.guardians(id)?),
            dependents: family(directory.dependents(id)?),
            tag_ids: repos.tags().of(id)?,
            levels: levels(id, repos)?,
            version: row.version,
        })
    }
}

/// What was typed about a person. `more` reads the rest of the form, so all that is wrong is told
/// at once.
fn checked<T>(
    typed: &PersonDetails,
    today: Date,
    more: impl FnOnce(&mut Form) -> T,
) -> Result<(Details, T), Refusal> {
    let mut form = Form::default();
    let name = PersonName {
        given: form.words("details.given_name", &typed.given_name),
        family: form.words("details.family_name", &typed.family_name),
    };
    let pronouns = form.words("details.pronouns", &typed.pronouns);
    let born_on = form.take("details.born_on", &typed.born_on);
    let born = born_on.as_ref().ok().and_then(Option::as_ref);
    form.check("details.born_on", born.is_none_or(|day| *day <= today));
    let locale = form.take("details.language", &typed.language);
    let more = more(&mut form);
    form.finish()?;
    let details = Details {
        name,
        pronouns,
        born_on: born_on?,
        locale: locale?,
    };
    Ok((details, more))
}

fn today(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Date, DbFault> {
    Ok(repos.company().time_zone()?.day(ask.now))
}

fn example_details() -> PersonDetails {
    PersonDetails {
        given_name: "Bea".into(),
        family_name: "Chen".into(),
        pronouns: "".into(),
        born_on: None,
        language: None,
    }
}

impl Command for CreatePerson {
    type Done = PersonCreated;
    const FACTS: Facts = Facts {
        name: "create_person",
        path: "/api/v1/people/create",
        title: "Add a person",
        description: "Adds someone, with an email and a phone number if they gave one. Look them up first, because they may be here already.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            details: example_details(),
            email: Some("bea@example.com".into()),
            phone: None,
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PersonCreated, Stop> {
        let read = |form: &mut Form| {
            (
                form.take("email", &self.email),
                form.take("phone", &self.phone),
            )
        };
        let (details, (email, phone)) = checked(&self.details, today(repos, ask)?, read)?;
        let person: Id<Person> = ask.new_id()?;
        repos.directory().add(&person, &details, ask.now)?;
        let reaches = [email?.map(Reach::Email), phone?.map(Reach::Phone)];
        for reach in reaches.iter().flatten() {
            repos
                .directory()
                .add_contact(&person, &ask.new_id()?, reach, Written::WithRecord)?;
        }
        let person_id = person.clone();
        let event = DomainEvent::PersonJoined { person };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(PersonCreated { person_id })
    }
}

impl Command for ChangePerson {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_person",
        path: "/api/v1/people/change",
        title: "Change a person",
        description: "Replaces the name, pronouns, day of birth and language of someone.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            details: example_details(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = known(&self.person_id, repos)?;
        let (details, ()) = checked(&self.details, today(repos, ask)?, |_| ())?;
        let person = row.id.clone();
        let row = DirectoryRow {
            details,
            version: self.version,
            ..row
        };
        if repos.directory().change(&row, ask.now)? == Saved::SomeoneElseChangedIt {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        let event = DomainEvent::PersonChanged { person };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

/// In something that is still to come, or every week.
fn has_place(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let coming = repos.bookings().coming(person, ask.now, 100)?;
    if coming.iter().any(|visit| visit.booking.state.is_live()) {
        return Ok(true);
    }
    let today = repos.company().time_zone()?.day(ask.now);
    Ok(!repos.standing().standing_of(person, today)?.is_empty())
}

impl Command for ArchivePerson {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_person",
        path: "/api/v1/people/archive",
        title: "Archive a person",
        description: "Leaves someone out of the lists and signs them out for good. What they did here stays, and they can be brought back. Whoever holds a role loses that first, and what they have booked is cancelled first.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = known(&self.person_id, repos)?.id;
        if !repos.people().roles(&person)?.is_empty() {
            return Err(ProblemCode::InUse.into());
        }
        check_unused(UsedBy::Person(&person), repos, ask)?;
        if has_place(&person, repos, ask)? || is_member(&person, repos)? {
            return Err(ProblemCode::InUse.into());
        }
        repos
            .directory()
            .set_presence(&person, Presence::Archived, ask.now)?;
        let event = DomainEvent::PersonArchived { person };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

impl Command for RestorePerson {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "restore_person",
        path: "/api/v1/people/restore",
        title: "Bring a person back",
        description: "Puts someone who was archived back in the lists.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = known(&self.person_id, repos)?.id;
        repos
            .directory()
            .set_presence(&person, Presence::Active, ask.now)?;
        let event = DomainEvent::PersonRestored { person };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
