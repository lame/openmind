//! Two records of one person become one. It cannot be undone, so staff see both beside each other
//! first, and a program can only propose it.

use openmind_contract::joining::{
    CompareRecords, Double, Doubles, JoinRecords, KeepApart, ListDoubles, RecordSide,
    RecordsCompared,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Id, Person};
use openmind_core::joining::Alike;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::effects::Notice;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::joining::{DoubleRow, Holdings};
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::contacts::{emails, tell_each};
use crate::letting_in::{end_ways_in, require_manager_of, takes_manager_of};
use crate::people::{address, check_reach, known, line, reached};
use crate::photos;
use crate::saved_cards::forget_all_of;
use crate::sign_in::end_all;

const MOST_DOUBLES: usize = 100;

fn different(field: &str, one: &Id<Person>, two: &Id<Person>) -> Result<(), Refusal> {
    if one == two {
        Err(Refusal::wrong(field))
    } else {
        Ok(())
    }
}

fn side(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<RecordSide, Stop> {
    let row = known(person, repos)?;
    let holds = repos.joining().holdings(person, ask.now)?;
    let contacts = repos.directory().contacts(person)?.into_iter();
    Ok(RecordSide {
        person_id: row.id,
        given_name: row.details.name.given,
        family_name: row.details.name.family,
        born_on: row.details.born_on.map(|day| day.to_string()),
        archived: row.presence == Presence::Archived,
        contacts: contacts.map(|row| address(row.reach)).collect(),
        since: holds.since,
        signs_in: holds.signs_in,
        coming: holds.coming,
        visits: holds.visits,
        passes: holds.passes,
        memberships: holds.memberships,
        has_credit: holds.has_credit,
        has_card: holds.has_card,
    })
}

fn is_worth_something(holds: &Holdings) -> bool {
    let has_money = holds.has_card || holds.has_credit;
    let has_paid = holds.passes > 0 || holds.memberships > 0;
    has_money || has_paid || holds.has_answers || holds.looks_after
}

/// What there is to take over by it. Then a manager looks at it, not the desk alone.
fn takes_manager(
    [one, two]: [&Id<Person>; 2],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, DbFault> {
    let joining = repos.joining();
    Ok(is_worth_something(&joining.holdings(one, ask.now)?)
        || is_worth_something(&joining.holdings(two, ask.now)?))
}

/// No card comes to someone else by it. The one that stays keeps its own, unless whoever signed in as
/// the other gets in there from now on.
fn forget_cards(
    keep: &Id<Person>,
    other: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    if repos.joining().holdings(other, ask.now)?.signs_in {
        forget_all_of(keep, repos, ask)?;
    }
    forget_all_of(other, repos, ask)
}

impl Query for CompareRecords {
    type Answer = RecordsCompared;
    const FACTS: Facts = Facts {
        name: "compare_records",
        path: "/api/v1/people/compare",
        title: "Two records beside each other",
        description: "What two records of people hold, and what stands in the way of joining them, before someone says that they are the same person.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            keep_id: Id::example(1),
            other_id: Id::example(2),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<RecordsCompared, Stop> {
        different("other_id", &self.keep_id, &self.other_id)?;
        Ok(RecordsCompared {
            keep: side(&self.keep_id, repos, ask)?,
            other: side(&self.other_id, repos, ask)?,
            takes_manager: takes_manager([&self.keep_id, &self.other_id], repos, ask)?,
            obstacles: repos.joining().obstacles(&self.keep_id, &self.other_id)?,
        })
    }
}

impl Command for JoinRecords {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "join_records",
        path: "/api/v1/people/join",
        title: "Join two records of one person",
        description: "Moves bookings, passes, memberships, purchases, forms, notes and family of one record to another. It cannot be undone. Compare the two first. A saved card does not go along, and every address of both is told. If one has a card, credit, a pass, a membership, answers to forms or someone to look after, it takes passes.adjust too.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Access;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            keep_id: Id::example(1),
            other_id: Id::example(2),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::CanSomewhere(Permission::PeopleEdit)))
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        if repos.directory().get(&self.other_id)?.is_none() {
            return Ok(About::default());
        }
        let mut about = reached(&self.keep_id, repos, self.risk())?;
        let both = [&self.keep_id, &self.other_id];
        if about.takes.is_some() && takes_manager(both, repos, ask)? {
            takes_manager_of(&both, &mut about, repos, ask)?;
        }
        Ok(about)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        different("other_id", &self.keep_id, &self.other_id)?;
        let keep = known(&self.keep_id, repos)?;
        let other = known(&self.other_id, repos)?.id;
        // Whoever signs in as the one that goes then signs in as the one that stays.
        check_reach(&keep.id, repos, ask)?;
        if takes_manager([&keep.id, &other], repos, ask)? {
            require_manager_of(&[&keep.id, &other], repos, ask)?;
        }
        if !repos.joining().obstacles(&keep.id, &other)?.is_empty() {
            return Err(ProblemCode::CannotJoin.into());
        }
        if !repos.people().roles(&keep.id)?.is_empty() {
            // Nothing that opened the other opens the account of someone who works here.
            end_ways_in(&other, None, repos, ask)?;
        }
        repos.agents().end_grants(Some(&other), ask.now)?;
        repos
            .site_sessions()
            .end_site_sessions_of(&other, ask.now)?;
        let directory = repos.directory();
        let mut told = emails(directory.contacts(&keep.id)?);
        told.extend(emails(directory.contacts(&other)?));
        tell_each(&keep.id, &told, &Notice::RecordsJoined, (repos, ask))?;
        forget_cards(&keep.id, &other, repos, ask)?;
        if repos.photos().photo(&keep.id)?.is_some() {
            photos::forget(&other, repos, ask)?;
        }
        repos.joining().join(&keep.id, &other, ask.now)?;
        let person = keep.id;
        if repos.accounts().block(&person)?.is_some() {
            // Staff kept one of the two out, and that counts for the one that stays.
            repos.agents().end_grants(Some(&person), ask.now)?;
            end_all(&person, repos, ask)?;
        }
        // They come still, if either of them did.
        repos
            .directory()
            .set_presence(&person, Presence::Active, ask.now)?;
        let event = DomainEvent::RecordsJoined { person, other };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

fn same_pair(one: &DoubleRow, two: &DoubleRow) -> bool {
    one.one.id == two.one.id && one.two.id == two.two.id
}

fn double(row: DoubleRow) -> Double {
    Double {
        one: line(row.one),
        two: line(row.two),
        alike: row.alike,
    }
}

impl Query for ListDoubles {
    type Answer = Doubles;
    const FACTS: Facts = Facts {
        name: "list_doubles",
        path: "/api/v1/people/doubles",
        title: "Records that look alike",
        description: "Pairs of records that may be of the same person, because they share an address or a name.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Doubles, Stop> {
        let most = u32::try_from(MOST_DOUBLES).unwrap_or(u32::MAX);
        // One pair can share an address and a name. It is listed once, for the address.
        let mut rows = repos.joining().doubles(Alike::Address, most)?;
        let mut by_name = repos.joining().doubles(Alike::Name, most)?;
        by_name.retain(|row| !rows.iter().any(|known| same_pair(known, row)));
        rows.append(&mut by_name);
        rows.truncate(MOST_DOUBLES);
        Ok(Doubles {
            items: rows.into_iter().map(double).collect(),
        })
    }
}

impl Command for KeepApart {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "keep_apart",
        path: "/api/v1/people/doubles/apart",
        title: "Say that two records are of different people",
        description: "Leaves a pair out of the list of records that look alike.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            one_id: Id::example(1),
            two_id: Id::example(2),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        different("two_id", &self.one_id, &self.two_id)?;
        let one = known(&self.one_id, repos)?.id;
        let two = known(&self.two_id, repos)?.id;
        repos
            .joining()
            .keep_apart((&one, &two), ask.person()?, ask.now)?;
        Ok(Done {})
    }
}
