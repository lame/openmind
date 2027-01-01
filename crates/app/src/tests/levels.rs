//! The levels of clients, given by hand.

use openmind_contract::levels::{
    ArchiveClientLevel, ClientLevelCreated, ClientLevelGiven, ClientLevels, CreateClientLevel,
    EndClientLevel, GiveClientLevel, OrderClientLevels, RenameClientLevel,
};
use openmind_core::id::ClientLevel;

use super::office::{ANA, BO, CY, Office};
use super::second_factor::read;
use super::*;
use crate::levels::ListClientLevels;

impl Office {
    fn level(&self, name: &str) -> Id<ClientLevel> {
        let name = name.to_owned();
        let made: ClientLevelCreated =
            read(self.act(ANA, &CreateClientLevel { name: name.into() }));
        made.client_level_id
    }

    fn give_level(&self, by: u8, level: &Id<ClientLevel>, last_day: Option<&str>) -> Outcome {
        let give = GiveClientLevel {
            person_id: id(CY),
            client_level_id: level.clone(),
            last_day: last_day.map(Into::into),
        };
        self.act(by, &give)
    }

    /// The level that counts for Cy now.
    fn counts(&self) -> Option<String> {
        self.me(CY).level.map(|level| level.name)
    }

    fn names(&self) -> Vec<String> {
        let levels: ClientLevels = read(self.look::<ListClientLevels>(ANA));
        levels.items.into_iter().map(|level| level.name).collect()
    }
}

#[test]
fn the_highest_level_counts_until_its_last_day_is_over_where_the_studio_is() {
    let mut office = Office::open();
    let (member, gold) = (office.level("Member"), office.level("Gold"));
    assert_eq!(office.counts(), None);
    assert!(office.give_level(ANA, &member, None).is_ok());
    assert!(office.give_level(ANA, &gold, Some("2027-01-06")).is_ok());
    // In New York it is still the 6th.
    office.now = "2027-01-07T04:59:00Z".parse().unwrap();
    assert_eq!(office.counts().as_deref(), Some("Gold"));
    office.now = "2027-01-07T05:00:00Z".parse().unwrap();
    assert_eq!(office.counts().as_deref(), Some("Member"));
    let over = office.give_level(ANA, &gold, Some("2027-01-06"));
    assert_eq!(code(over), Some(ProblemCode::WrongFields));
    let no_day = office.give_level(ANA, &gold, Some("soon"));
    assert_eq!(code(no_day), Some(ProblemCode::WrongFields));
}

#[test]
fn a_level_given_again_replaces_itself_and_can_be_ended() {
    let office = Office::open();
    let gold = office.level("Gold");
    assert!(office.give_level(ANA, &gold, Some("2027-01-06")).is_ok());
    let again: ClientLevelGiven = read(office.give_level(ANA, &gold, None));
    assert_eq!(office.me(CY).level.unwrap().last_day, None);
    let end = EndClientLevel {
        person_level_id: again.person_level_id,
    };
    assert!(office.act(ANA, &end).is_ok());
    assert_eq!(office.counts(), None);
    assert_eq!(code(office.act(ANA, &end)), Some(ProblemCode::NotFound));
}

#[test]
fn the_order_is_the_whole_list_or_nothing() {
    let office = Office::open();
    let (member, gold) = (office.level("Member"), office.level("Gold"));
    for level in [&member, &gold] {
        assert!(office.give_level(ANA, level, None).is_ok());
    }
    let order = |client_level_ids| OrderClientLevels { client_level_ids };
    for part in [vec![gold.clone()], vec![gold.clone(), gold.clone()]] {
        let refused = office.act(ANA, &order(part));
        assert_eq!(code(refused), Some(ProblemCode::ChangedMeanwhile));
    }
    assert!(office.act(ANA, &order(vec![gold, member])).is_ok());
    assert_eq!(office.names(), ["Gold", "Member"]);
    assert_eq!(office.counts().as_deref(), Some("Member"));
}

#[test]
fn a_level_has_a_name_of_its_own_and_leaves_with_everyone_who_has_it() {
    let office = Office::open();
    let (member, gold) = (office.level("Member"), office.level("Gold"));
    let rename = |name: &str| RenameClientLevel {
        client_level_id: gold.clone(),
        name: name.to_owned().into(),
    };
    let taken = office.act(ANA, &rename("member"));
    assert_eq!(taken.unwrap_err().problem.fields[0].code, FieldCode::Taken);
    assert!(office.act(ANA, &rename("GOLD")).is_ok());
    assert!(office.give_level(ANA, &member, None).is_ok());
    let client_level_id = member;
    assert!(
        office
            .act(ANA, &ArchiveClientLevel { client_level_id })
            .is_ok()
    );
    assert_eq!(office.counts(), None);
    assert_eq!(office.names(), ["GOLD"]);
}

#[test]
fn the_desk_gives_levels_but_does_not_make_them() {
    let office = Office::open();
    let gold = office.level("Gold");
    let refused = office.give_level(BO, &gold, None);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert!(office.give(ANA, BO, Role::FrontDesk, Some(1)).is_ok());
    assert!(office.give_level(BO, &gold, None).is_ok());
    let make = office.act(BO, &CreateClientLevel::example());
    assert_eq!(code(make), Some(ProblemCode::NotAllowed));
}
