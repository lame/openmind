//! Looking people up and keeping what is known about them.

use openmind_contract::people::{
    AddContact, ArchivePerson, ChangePerson, ContactAdded, ContactAddress, CreatePerson, GetPerson,
    ListPeople, MakeMainContact, People, PersonCreated, PersonDetails, PersonRecord, RemoveContact,
    RemoveGuardian, RestorePerson, SetGuardian,
};
use openmind_contract::tags::{ArchiveTag, CreateTag, TagCreated, TagPerson, Tags, UntagPerson};
use openmind_core::contact::Email;
use openmind_core::id::Person;
use openmind_ports::repos::Store;

use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;

fn called(given: &str, family: &str) -> CreatePerson {
    CreatePerson {
        details: PersonDetails {
            given_name: given.to_owned(),
            family_name: family.to_owned(),
            ..CreatePerson::example().details
        },
        email: None,
        phone: None,
    }
}

impl Office {
    /// With Bo at the front desk.
    fn desk() -> Self {
        let office = Self::open();
        assert!(office.give(ANA, BO, Role::FrontDesk, None).is_ok());
        office
    }

    fn joins(&self, person: &CreatePerson) -> Id<Person> {
        let made: PersonCreated = read(self.act(BO, person));
        made.person_id
    }

    fn people(&self, asked: &str) -> People {
        let sent = Sent {
            input: Input::Pairs(asked),
            idempotency_key: None,
        };
        read(self.ask::<ListPeople>(BO, sent))
    }

    fn found(&self, asked: &str) -> Vec<String> {
        let people = self.people(asked).items.into_iter();
        people.map(|one| one.given_name).collect()
    }

    fn record(&self, person: &Id<Person>) -> PersonRecord {
        let asked = format!("person_id={person}");
        let sent = Sent {
            input: Input::Pairs(&asked),
            idempotency_key: None,
        };
        read(self.ask::<GetPerson>(BO, sent))
    }

    fn reach(&self, by: u8, person: &Id<Person>, email: &str) -> Outcome {
        let email = email.to_owned();
        let add = AddContact {
            person_id: person.clone(),
            address: ContactAddress::Email { email },
        };
        self.act(by, &add)
    }

    fn signs_in(&self, email: &str) -> Option<Id<Person>> {
        let email: Email = email.parse().unwrap();
        let mut found = None;
        let looked = self.studio.store.look(&mut |repos| {
            found = repos.people().who_signs_in(&email)?;
            Ok(())
        });
        looked.unwrap();
        found
    }
}

#[test]
fn a_person_is_found_by_name_email_or_the_end_of_the_number() {
    let office = Office::desk();
    let jose = CreatePerson {
        email: Some("Jose@Example.com".to_owned()),
        phone: Some("+1 305 555 0123".to_owned()),
        ..called("José", "García Pérez")
    };
    let jose = office.joins(&jose);
    office.joins(&called("Joan", "Garner"));
    for (typed, names) in [
        ("jose", &["José"][..]),
        ("gar", &["José", "Joan"]),
        ("PER+jos", &["José"]),
        ("gar+jo", &["José", "Joan"]),
        ("jose%40ex", &["José"]),
        ("0123", &["José"]),
        ("555-0123", &["José"]),
        ("j", &[]),
        ("garcia+joan", &[]),
        ("%25", &[]),
    ] {
        assert_eq!(office.found(&format!("search={typed}")), names, "{typed}");
    }
    let change = ChangePerson {
        person_id: jose.clone(),
        details: called("Pepe", "García").details,
        version: 1,
    };
    assert!(office.act(BO, &change).is_ok());
    assert_eq!(office.found("search=jose"), ["Pepe"], "by the email");
    assert_eq!(office.found("search=perez"), Vec::<String>::new());
    let late = office.act(BO, &change);
    assert_eq!(code(late), Some(ProblemCode::ChangedMeanwhile));
    let line = &office.people("search=pepe").items[0];
    assert_eq!(line.email.as_deref(), Some("jose@example.com"));
    assert_eq!(line.phone.as_deref(), Some("+13055550123"));
}

#[test]
fn a_list_goes_on_where_the_page_before_ended() {
    let office = Office::desk();
    // Two of one name still have an order.
    for given in ["Gus", "Gus", "Hal"] {
        office.joins(&called(given, "adams"));
    }
    let mut names = Vec::new();
    let mut asked = "limit=2".to_owned();
    for _ in 0..3 {
        let page = office.people(&asked);
        names.extend(page.items.into_iter().map(|one| one.given_name));
        let Some(next) = page.next else { break };
        asked = format!("limit=2&after={next}");
    }
    assert_eq!(names, ["Gus", "Gus", "Hal", "Ana", "Bo", "Cy"]);
    let sent = Sent {
        input: Input::Pairs("limit=201"),
        idempotency_key: None,
    };
    let long = office.ask::<ListPeople>(BO, sent);
    assert_eq!(wrong(long), [("limit".to_owned(), FieldCode::WrongForm)]);
}

#[test]
fn a_form_about_a_person_tells_all_that_is_wrong() {
    let office = Office::desk();
    let mut person = called("", "Chen");
    person.details.born_on = Some("2027-01-06".to_owned());
    person.details.language = Some("Spanish".to_owned());
    person.email = Some("bea".to_owned());
    person.phone = Some("5550123".to_owned());
    let refused = wrong(office.act(BO, &person)).into_iter();
    let fields: Vec<_> = refused.map(|(field, _)| field).collect();
    let expected = [
        "details.given_name",
        "details.born_on",
        "details.language",
        "email",
        "phone",
    ];
    assert_eq!(fields, expected);
}

#[test]
fn an_archived_person_is_only_found_by_a_search_and_can_come_back() {
    let office = Office::desk();
    let person_id = office.joins(&called("Bea", "Chen"));
    let archive = ArchivePerson {
        person_id: person_id.clone(),
    };
    assert!(office.act(BO, &archive).is_ok());
    assert!(!office.found("").contains(&"Bea".to_owned()));
    assert!(office.people("search=bea").items[0].archived);
    assert!(office.act(BO, &RestorePerson { person_id }).is_ok());
    assert!(office.found("").contains(&"Bea".to_owned()));
    let ana = ArchivePerson { person_id: id(ANA) };
    assert_eq!(code(office.act(BO, &ana)), Some(ProblemCode::InUse));
}

#[test]
fn one_way_to_reach_someone_is_the_main_one() {
    let office = Office::desk();
    let bea = office.joins(&CreatePerson::example());
    let second: ContactAdded = read(office.reach(BO, &bea, "bea@work.example.com"));
    let again = office.reach(BO, &bea, "BEA@work.example.com");
    assert_eq!(code(again), Some(ProblemCode::AlreadyThere));
    let main = |office: &Office| office.people("search=bea").items[0].email.clone();
    assert_eq!(main(&office).as_deref(), Some("bea@example.com"));
    let make_main = MakeMainContact {
        person_id: bea.clone(),
        contact_point_id: second.contact_point_id.clone(),
    };
    assert!(office.act(BO, &make_main).is_ok());
    assert_eq!(main(&office).as_deref(), Some("bea@work.example.com"));
    let remove = RemoveContact {
        person_id: bea,
        contact_point_id: second.contact_point_id,
    };
    assert!(office.act(BO, &remove).is_ok());
    assert_eq!(main(&office).as_deref(), Some("bea@example.com"));
    assert_eq!(code(office.act(BO, &remove)), Some(ProblemCode::NotFound));
}

#[test]
fn the_desk_cannot_make_a_way_in_to_someone_elses_account() {
    let office = Office::desk();
    let of_ana = office.reach(BO, &id(ANA), "bo@example.com");
    assert_eq!(code(of_ana), Some(ProblemCode::NotAllowed));
    assert!(office.reach(ANA, &id(ANA), "ana@example.com").is_ok());

    // Of a client, an address that staff wrote down counts until there is one that is proven.
    let bea = office.joins(&CreatePerson::example());
    assert_eq!(office.signs_in("bea@example.com"), Some(bea.clone()));
    office.studio.script(
        "UPDATE contact_points SET sign_in = 1, verified_at = 0 WHERE value = 'bea@example.com'",
    );
    assert!(office.reach(BO, &bea, "bo@example.com").is_ok());
    assert_eq!(office.signs_in("bo@example.com"), None);
    assert_eq!(office.signs_in("bea@example.com"), Some(bea));
}

#[test]
fn a_guardian_looks_after_another_and_never_after_themselves() {
    let office = Office::desk();
    let child = office.joins(&called("Kit", "Fox"));
    let set = |guardian: &Id<Person>, dependent: &Id<Person>, can_pay| SetGuardian {
        guardian_id: guardian.clone(),
        dependent_id: dependent.clone(),
        can_book: true,
        can_pay,
    };
    let cy: Id<Person> = id(CY);
    assert!(office.act(BO, &set(&cy, &child, true)).is_ok());
    assert!(office.act(BO, &set(&cy, &child, false)).is_ok());
    let record = office.record(&child);
    let guardian = &record.guardians[0];
    assert_eq!(
        (guardian.given_name.as_str(), guardian.can_pay),
        ("Cy", false)
    );
    assert_eq!(office.record(&cy).dependents[0].person_id, child);
    for (guardian, dependent) in [(&child, &cy), (&cy, &cy)] {
        let refused = office.act(BO, &set(guardian, dependent, true));
        assert_eq!(wrong(refused).len(), 1);
    }
    let remove = RemoveGuardian {
        guardian_id: cy,
        dependent_id: child,
    };
    assert!(office.act(BO, &remove).is_ok());
    assert_eq!(code(office.act(BO, &remove)), Some(ProblemCode::NotFound));
}

/// Bea has a tag.
fn tagged(office: &Office) -> TagPerson {
    let tag: TagCreated = read(office.act(BO, &CreateTag::example()));
    let put = TagPerson {
        person_id: office.joins(&CreatePerson::example()),
        tag_id: tag.tag_id,
    };
    assert!(office.act(BO, &put).is_ok());
    put
}

#[test]
fn a_tag_is_kept_without_the_spaces_around_it() {
    let office = Office::desk();
    let typed = CreateTag {
        name: " Mornings ".into(),
        color: " #336699 ".into(),
    };
    assert!(office.act(BO, &typed).is_ok());
    let tags: Tags = read(office.look::<crate::tags::ListTags>(BO));
    let kept: Vec<_> = tags
        .items
        .iter()
        .map(|tag| (&*tag.name, &*tag.color))
        .collect();
    assert_eq!(kept, [("Mornings", "#336699")]);
}

#[test]
fn a_tag_gathers_people_until_it_is_taken_off() {
    let office = Office::desk();
    let put = tagged(&office);
    let again = office.act(BO, &put);
    assert!(again.is_ok(), "someone who has it keeps it");
    let asked = format!("tag_id={}", put.tag_id);
    assert_eq!(office.found(&asked), ["Bea"]);
    let tags = office.record(&put.person_id).tag_ids;
    assert_eq!(tags, std::slice::from_ref(&put.tag_id));
    let take = UntagPerson {
        person_id: put.person_id,
        tag_id: put.tag_id,
    };
    assert!(office.act(BO, &take).is_ok());
    assert_eq!(office.found(&asked), Vec::<String>::new());
}

#[test]
fn a_tag_leaves_everyone_when_it_goes_and_its_name_is_free_again() {
    let office = Office::desk();
    let put = tagged(&office);
    let tag_id = put.tag_id;
    assert!(office.act(BO, &ArchiveTag { tag_id }).is_ok());
    assert_eq!(office.record(&put.person_id).tag_ids, []);
    assert!(office.act(BO, &CreateTag::example()).is_ok());
}
