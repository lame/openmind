//! What someone has on their own home page.

use openmind_contract::favorites::{GetMyFavorites, MyFavorites, SetMyFavorites};

use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;

impl Office {
    fn favorites(&self, person: u8) -> Option<Vec<String>> {
        let found: MyFavorites = read(self.look::<GetMyFavorites>(person));
        found.keys
    }

    fn choose(&self, person: u8, keys: &[&str]) -> Outcome {
        let keys = keys.iter().map(|key| (*key).into()).collect();
        self.act(person, &SetMyFavorites { keys: Some(keys) })
    }
}

fn these(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|key| (*key).to_owned()).collect()
}

#[test]
fn each_person_has_their_own_in_the_order_they_chose() {
    let office = Office::open();
    assert_eq!(office.favorites(ANA), None);
    assert!(office.choose(ANA, &["sell", "today"]).is_ok());
    assert!(office.choose(BO, &["today"]).is_ok());
    assert_eq!(office.favorites(ANA), Some(these(&["sell", "today"])));
    assert_eq!(office.favorites(BO), Some(these(&["today"])));
    assert_eq!(office.favorites(CY), None);
    assert!(office.choose(ANA, &["today", "clients", "sell"]).is_ok());
    assert_eq!(
        office.favorites(ANA),
        Some(these(&["today", "clients", "sell"]))
    );
}

#[test]
fn none_at_all_is_a_choice_and_the_start_comes_back_when_asked_for() {
    let office = Office::open();
    assert!(office.choose(ANA, &[]).is_ok());
    assert_eq!(office.favorites(ANA), Some(these(&[])));
    assert!(office.act(ANA, &SetMyFavorites { keys: None }).is_ok());
    assert_eq!(office.favorites(ANA), None);
}

#[test]
fn twice_the_same_too_many_or_no_name_changes_nothing() {
    let office = Office::open();
    assert!(office.choose(ANA, &["sell"]).is_ok());
    let many: Vec<String> = (0..25).map(|number| format!("page-{number}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    for keys in [
        &["sell", "sell"][..],
        &many,
        &["https://else.example"],
        &[""],
    ] {
        let fields = wrong(office.choose(ANA, keys));
        assert!(
            matches!(&fields[..], [_, ..]) && fields.iter().all(|(field, _)| field == "keys"),
            "{fields:?}"
        );
    }
    assert!(office.choose(ANA, &many[..24]).is_ok());
}
