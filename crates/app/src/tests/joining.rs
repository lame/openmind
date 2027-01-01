//! Two records of one person become one, and nothing that either had is lost.

use openmind_contract::bookings::Bookings;
use openmind_contract::consents::{Consents, GetPersonConsents, SetPersonConsents};
use openmind_contract::history::{ClientHistory, GetClientHistory};
use openmind_contract::joining::{
    CompareRecords, Doubles, JoinRecords, KeepApart, ListDoubles, RecordsCompared,
};
use openmind_contract::notes::WriteNote;
use openmind_contract::people::{GetPerson, PersonRecord, SetGuardian};
use openmind_core::consent::ConsentState;
use openmind_core::history::HistoryKind;
use openmind_core::id::Person;
use openmind_core::joining::{Alike, Obstacle};

use super::booking::{Desk, EVE, FLO, GUS};
use super::office::{ANA, BO, CY, Office};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::live::{newest, news};

/// Flo's record goes into Eve's.
fn join(desk: &Desk, by: u8) -> Outcome {
    let join = JoinRecords {
        keep_id: id(EVE),
        other_id: id(FLO),
    };
    desk.act(by, &join)
}

fn compared(desk: &Desk) -> RecordsCompared {
    let asked = format!(
        "keep_id={}&other_id={}",
        id::<Person>(EVE),
        id::<Person>(FLO)
    );
    let office = &desk.classes.office;
    read(office.ask::<CompareRecords>(CY, pairs(&asked)))
}

fn record(office: &Office, person: u8) -> PersonRecord {
    let asked = format!("person_id={}", id::<Person>(person));
    read(office.ask::<GetPerson>(CY, pairs(&asked)))
}

/// Eve signs in with an email. Flo has the same phone number and an email of her own.
const ADDRESSES: &str = "
INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary) VALUES
  ('cnt_00000000910000000000000000', 'per_00000000050000000000000000', 'email', 'eve@example.com', 0, 1),
  ('cnt_00000000920000000000000000', 'per_00000000050000000000000000', 'phone', '+12025550123', 0, 1),
  ('cnt_00000000930000000000000000', 'per_00000000060000000000000000', 'phone', '+12025550123', 0, 1),
  ('cnt_00000000940000000000000000', 'per_00000000060000000000000000', 'email', 'eve@example.com', 1, 0),
  ('cnt_00000000950000000000000000', 'per_00000000060000000000000000', 'email', 'flo@example.com', 0, 1);";

#[test]
fn all_that_one_had_is_the_others() {
    let desk = Desk::open();
    for (person, visits, day) in [(EVE, 5, "2027-01-08"), (FLO, 3, "2027-01-09")] {
        desk.give_pass(person, visits);
        assert!(desk.book(person, &desk.class(day, 3)).is_ok());
    }
    let before = compared(&desk);
    assert_eq!(before.obstacles, []);
    assert_eq!((before.keep.coming, before.other.coming), (1, 1));

    assert!(join(&desk, ANA).is_ok());
    let bookings: Bookings = desk.bookings(EVE);
    assert_eq!(bookings.coming.len(), 2);
    assert_eq!(desk.passes(EVE).len(), 2);
    assert_eq!(code(join(&desk, ANA)), Some(ProblemCode::NotFound));
}

#[test]
fn an_address_of_both_stands_once_and_signs_in_as_before() {
    let desk = Desk::open();
    desk.classes.office.studio.script(ADDRESSES);
    let before = compared(&desk);
    assert_eq!((before.keep.signs_in, before.other.signs_in), (false, true));
    assert!(join(&desk, CY).is_ok());
    let hers = record(&desk.classes.office, EVE);
    let mut contacts: Vec<_> = hers
        .contacts
        .iter()
        .map(|one| {
            let address = serde_json::to_string(&one.address).unwrap();
            (address, one.main, one.signs_in)
        })
        .collect();
    contacts.sort();
    let expected = [
        (
            r#"{"type":"email","email":"eve@example.com"}"#.to_owned(),
            true,
            true,
        ),
        (
            r#"{"type":"email","email":"flo@example.com"}"#.to_owned(),
            false,
            false,
        ),
        (
            r#"{"type":"phone","phone":"+12025550123"}"#.to_owned(),
            true,
            false,
        ),
    ];
    assert_eq!(contacts, expected);
    // Whoever still has the old link comes to the same record.
    assert_eq!(record(&desk.classes.office, FLO), hers);
}

#[test]
fn a_no_to_news_stays_a_no() {
    let says = |person, yes| SetPersonConsents {
        person_id: id(person),
        marketing_email: yes,
    };
    for (eve, flo) in [(true, false), (false, true)] {
        let desk = Desk::open();
        assert!(desk.act(CY, &says(EVE, eve)).is_ok());
        assert!(desk.act(CY, &says(FLO, flo)).is_ok());
        assert!(join(&desk, CY).is_ok());
        let asked = format!("person_id={}", id::<Person>(EVE));
        let office = &desk.classes.office;
        let now: Consents = read(office.ask::<GetPersonConsents>(CY, pairs(&asked)));
        assert_eq!(now.marketing_email, ConsentState::Refused);
    }
}

#[test]
fn what_stands_in_the_way_is_said() {
    let desk = Desk::open();
    desk.classes.office.studio.script(ADDRESSES);
    let class = desk.class("2027-01-08", 3);
    for person in [EVE, FLO] {
        desk.give_pass(person, 5);
        assert!(desk.book(person, &class).is_ok());
    }
    let looks_after = SetGuardian {
        guardian_id: id(EVE),
        dependent_id: id(FLO),
        can_book: true,
        can_pay: false,
    };
    assert!(desk.act(CY, &looks_after).is_ok());
    desk.classes.office.studio.script(
        "UPDATE contact_points SET sign_in = 1, value = 'x@example.com'
         WHERE contact_point_id = 'cnt_00000000910000000000000000';
         INSERT INTO staff_profiles VALUES
           ('per_00000000060000000000000000', 'flo', '{}', NULL, 1, 0);",
    );
    let found = compared(&desk).obstacles;
    let expected = [
        Obstacle::WorksHere,
        Obstacle::Family,
        Obstacle::BothSignIn,
        Obstacle::SameSession,
    ];
    assert_eq!(found, expected);
    assert_eq!(code(join(&desk, ANA)), Some(ProblemCode::CannotJoin));
}

#[test]
fn nobody_gets_a_role_by_it() {
    let desk = Desk::open();
    // Whoever signs in as Eve would sign in as Bo, who works here.
    let into_staff = JoinRecords {
        keep_id: id(BO),
        other_id: id(EVE),
    };
    let by_desk = desk.act(CY, &into_staff);
    assert_eq!(code(by_desk), Some(ProblemCode::NotAllowed));
    assert!(desk.act(ANA, &into_staff).is_ok());
    let twice = JoinRecords {
        keep_id: id(GUS),
        other_id: id(GUS),
    };
    assert_eq!(code(desk.act(ANA, &twice)), Some(ProblemCode::WrongFields));
}

#[test]
fn the_history_and_the_notes_of_both_are_there() {
    let desk = Desk::open();
    let note = WriteNote {
        person_id: id(FLO),
        ..WriteNote::example()
    };
    assert!(desk.act(CY, &note).is_ok());
    assert!(join(&desk, CY).is_ok());
    let count = desk.classes.office.studio.count(
        "SELECT count(*) AS n FROM notes WHERE person_id = 'per_00000000050000000000000000'",
    );
    assert_eq!(count, 1);
    let asked = format!("person_id={}", id::<Person>(EVE));
    let office = &desk.classes.office;
    let told: ClientHistory = read(office.ask::<GetClientHistory>(CY, pairs(&asked)));
    assert_eq!(told.items[0].what, HistoryKind::RecordsJoined);
}

#[test]
fn what_was_said_of_the_one_that_goes_is_still_told() {
    let desk = Desk::open();
    let tagged = SetPersonConsents {
        person_id: id(FLO),
        marketing_email: true,
    };
    assert!(desk.act(CY, &tagged).is_ok());
    assert!(join(&desk, CY).is_ok());
    let asked = format!("person_id={}", id::<Person>(EVE));
    let office = &desk.classes.office;
    let told: ClientHistory = read(office.ask::<GetClientHistory>(CY, pairs(&asked)));
    let kinds: Vec<_> = told.items.iter().map(|item| item.what).collect();
    assert!(kinds.contains(&HistoryKind::ConsentChanged), "{kinds:?}");
}

#[test]
fn both_of_the_two_come_in_again() {
    let desk = Desk::open();
    let store = &desk.classes.office.studio.store;
    let before = newest(store).unwrap();
    assert!(join(&desk, CY).is_ok());
    let both = [EVE, FLO].map(|who| format!("person:{}", id::<Person>(who)));
    assert_eq!(news(store, before).unwrap().close, both.into());
}

/// Whoever is at the form of a card would lose it. The question to Stripe is over in minutes.
#[test]
fn a_card_that_is_being_saved_is_waited_for() {
    let desk = Desk::open();
    let studio = &desk.classes.office.studio;
    studio.script(
        "INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
           run_after, give_up_at, created_at)
         SELECT 'eff_1', 'ReadCards', '{}', 'background', 'cards:1', 'safe',
           'cards:' || merchant_id || ':per_00000000060000000000000000', 'waiting', 0, 0, 0
         FROM merchants LIMIT 1",
    );
    assert_eq!(compared(&desk).obstacles, [Obstacle::PaymentUnderWay]);
    studio.script("UPDATE effects SET state = 'done'");
    assert_eq!(compared(&desk).obstacles, []);
}

#[test]
fn records_that_look_alike_are_listed_until_someone_says_they_are_not() {
    let desk = Desk::open();
    let office = &desk.classes.office;
    office.studio.script(ADDRESSES);
    let list = || {
        let doubles: Doubles = read(office.look::<ListDoubles>(CY));
        let pairs = doubles.items.into_iter();
        pairs
            .map(|one| (one.one.given_name, one.two.given_name, one.alike))
            .collect::<Vec<_>>()
    };
    // Two with one phone number are a family, unless the first name is the same too.
    assert_eq!(list(), []);
    office.studio.script(
        "UPDATE people SET given_name = 'eve' WHERE given_name = 'Flo';
         UPDATE people SET given_name = 'EVE', family_name = 'hill' WHERE given_name = 'Gus';",
    );
    let eve = "Eve".to_owned();
    let expected = [
        (eve.clone(), "eve".to_owned(), Alike::Address),
        (eve, "EVE".to_owned(), Alike::Name),
    ];
    assert_eq!(list(), expected);
    let apart = KeepApart {
        one_id: id(GUS),
        two_id: id(EVE),
    };
    assert!(desk.act(CY, &apart).is_ok());
    assert_eq!(list(), expected[..1]);
    office
        .studio
        .script("UPDATE people SET given_name = 'Eve', family_name = 'Hill', born_on = '1990-01-01' WHERE given_name = 'eve'");
    assert!(join(&desk, CY).is_ok());
    assert_eq!(list(), []);
}

const BLOCKED: &str = "
INSERT INTO sign_in_blocks (person_id, reason, blocked_by, blocked_at) VALUES
  ('per_00000000060000000000000000', 'Asked for it', 'per_00000000030000000000000000', 0);";

/// Bo works here, and would be kept out by it. Eve would be, and is meant to.
#[test]
fn whoever_is_kept_out_stays_out_and_takes_no_colleague_along() {
    let desk = Desk::open();
    desk.classes.office.studio.script(BLOCKED);
    let into_staff = JoinRecords {
        keep_id: id(BO),
        other_id: id(FLO),
    };
    let refused = desk.act(ANA, &into_staff);
    assert_eq!(code(refused), Some(ProblemCode::CannotJoin));
    let asked = format!(
        "keep_id={}&other_id={}",
        id::<Person>(BO),
        id::<Person>(FLO)
    );
    let office = &desk.classes.office;
    let shown: RecordsCompared = read(office.ask::<CompareRecords>(ANA, pairs(&asked)));
    assert_eq!(shown.obstacles, [Obstacle::KeptOut]);
    assert_eq!(code(join(&desk, CY)), None);
    let kept_out = "SELECT count(*) AS n FROM sign_in_blocks
        WHERE person_id = 'per_00000000050000000000000000'";
    assert_eq!(office.studio.count(kept_out), 1);
}

const CARD_OF_FLO: &str = "
INSERT INTO payment_methods (payment_method_id, person_id, merchant_id, provider_ref, kind, brand,
  last4, expires, is_default, state)
VALUES ('pmt_00000000010000000000000000', 'per_00000000060000000000000000',
  'mer_00000000010000000000000000', 'pm_1', 'card', 'visa', '4242', '2030-01', 1, 'usable');
INSERT INTO payment_customers (person_id, merchant_id, provider_customer) VALUES
  ('per_00000000060000000000000000', 'mer_00000000010000000000000000', 'cus_1');";
const CREDIT_OF_FLO: &str = "
INSERT INTO credit_moves (move_id, merchant_id, person_id, amount_cents, reason, note, at)
VALUES ('crm_00000000010000000000000000', 'mer_00000000010000000000000000',
  'per_00000000060000000000000000', 500, 'given', '', 0);";
const USABLE: &str = "SELECT count(*) AS n FROM payment_methods WHERE state = 'usable'";
const KNOWN: &str = "SELECT count(*) AS n FROM payment_customers";

/// What someone would take over by it is for a manager to look at, whichever of the two has it.
#[test]
fn the_desk_alone_joins_only_what_holds_nothing_of_worth() {
    for script in [CARD_OF_FLO, CREDIT_OF_FLO] {
        let desk = Desk::open();
        desk.classes.office.studio.script(script);
        assert!(compared(&desk).takes_manager);
        let other_way = JoinRecords {
            keep_id: id(FLO),
            other_id: id(EVE),
        };
        for refused in [join(&desk, CY), desk.act(CY, &other_way)] {
            assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
        }
        assert!(join(&desk, ANA).is_ok());
        // Nobody gave the credit, so the books have nothing about it.
        desk.classes.office.studio.is_spoiled.set(true);
    }
    let desk = Desk::open();
    assert!(!compared(&desk).takes_manager);
    desk.give_pass(EVE, 5);
    assert_eq!(code(join(&desk, CY)), Some(ProblemCode::NotAllowed));
}

#[test]
fn a_card_stays_only_where_nobody_new_gets_in() {
    let by = |keep, other, signs_in: Option<&str>| {
        let desk = Desk::open();
        let studio = &desk.classes.office.studio;
        studio.script(CARD_OF_FLO);
        if let Some(who) = signs_in {
            let key =
                format!("INSERT INTO passkeys VALUES ('key', '{who}', 'key', 0, 'Phone', 0, NULL)");
            studio.script(key.leak());
        }
        let join = JoinRecords {
            keep_id: id(keep),
            other_id: id(other),
        };
        assert!(desk.act(ANA, &join).is_ok());
        assert_eq!(studio.count(USABLE), studio.count(KNOWN));
        let removes = "SELECT count(*) AS n FROM effects WHERE kind = 'RemoveCard'";
        assert_eq!(studio.count(removes), 1 - studio.count(USABLE));
        studio.count(USABLE)
    };
    let (eve, flo) = (id::<Person>(EVE).to_string(), id::<Person>(FLO).to_string());
    assert_eq!(by(EVE, FLO, None), 0);
    assert_eq!(by(EVE, FLO, Some(&flo)), 0);
    assert_eq!(by(FLO, EVE, None), 1);
    assert_eq!(by(FLO, EVE, Some(&flo)), 1);
    assert_eq!(by(FLO, EVE, Some(&eve)), 0);
}

#[test]
fn every_address_of_both_is_told() {
    let desk = Desk::open();
    let studio = &desk.classes.office.studio;
    studio.script(ADDRESSES);
    assert!(join(&desk, CY).is_ok());
    let told = "SELECT count(*) AS n FROM effects
        WHERE kind = 'SendLastNotice' AND effect_json LIKE '%records_joined%'";
    assert_eq!(studio.count(told), 2);
}

/// The address of the one that goes opens the one that stays only once there is no card in it.
#[test]
fn an_address_that_comes_along_does_not_open_a_card() {
    let desk = Desk::open();
    let studio = &desk.classes.office.studio;
    studio.script(CARD_OF_FLO);
    studio.script(ADDRESSES);
    studio.script("UPDATE contact_points SET sign_in = 0");
    let other_way = JoinRecords {
        keep_id: id(FLO),
        other_id: id(EVE),
    };
    studio.script(
        "UPDATE contact_points SET value = 'else@example.com'
         WHERE contact_point_id = 'cnt_00000000910000000000000000'",
    );
    assert!(desk.act(ANA, &other_way).is_ok());
    let hers = record(&desk.classes.office, FLO);
    let closed: Vec<_> = hers.contacts.iter().filter(|one| one.kept_closed).collect();
    assert_eq!(closed.len(), 1);
    assert_eq!(desk.classes.office.signs_in("else@example.com"), None);
    assert_eq!(
        desk.classes.office.signs_in("flo@example.com"),
        Some(id(FLO))
    );
}

/// Whoever signs in as a parent gets to what they said for their child.
#[test]
fn a_parent_is_joined_by_a_manager() {
    let desk = Desk::open();
    let looks_after = SetGuardian {
        guardian_id: id(FLO),
        dependent_id: id(GUS),
        can_book: true,
        can_pay: false,
    };
    assert!(desk.act(CY, &looks_after).is_ok());
    assert!(compared(&desk).takes_manager);
    assert_eq!(code(join(&desk, CY)), Some(ProblemCode::NotAllowed));
    assert!(join(&desk, ANA).is_ok());
}
