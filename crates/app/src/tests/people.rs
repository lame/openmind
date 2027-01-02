//! Looking people up and keeping what is known about them.

use openmind_contract::people::{
    AddContact, ArchivePerson, ChangePerson, ContactAdded, ContactAddress, CreatePerson, GetPerson,
    Glance, LetClientIn, ListPeople, MakeMainContact, People, PersonCreated, PersonDetails,
    PersonRecord, RemoveContact, RemoveGuardian, RestorePerson, SetGuardian,
};
use openmind_contract::tags::{ArchiveTag, CreateTag, TagCreated, TagPerson, Tags, UntagPerson};
use openmind_contract::team::{TakeRole, Team};
use openmind_core::access::Role;
use openmind_core::contact::Email;
use openmind_core::id::{ContactPoint, Person};
use openmind_core::pass::PassState;
use openmind_ports::repos::Store;

use super::booking::{Desk, EVE, FLO, GUS};
use super::office::{ANA, BO, CY, Office, wrong};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::team::ListTeam;

fn called(given: &str, family: &str) -> CreatePerson {
    CreatePerson {
        details: PersonDetails {
            given_name: given.into(),
            family_name: family.into(),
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
            address: ContactAddress::Email {
                email: email.into(),
            },
        };
        self.act(by, &add)
    }

    pub fn signs_in(&self, email: &str) -> Option<Id<Person>> {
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
        email: Some("Jose@Example.com".into()),
        phone: Some("+1 305 555 0123".into()),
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
    person.details.born_on = Some("2027-01-06".into());
    person.details.language = Some("Spanish".into());
    person.email = Some("bea".into());
    person.phone = Some("5550123".into());
    let refused = wrong(office.act(BO, &person)).into_iter();
    let fields: Vec<_> = refused.map(|(field, _)| field).collect();
    let expected = ["details.given_name", "details.language", "email", "phone"];
    assert_eq!(fields, expected);
    // Nobody is born tomorrow. That is asked once each field has its form.
    let mut person = called("Bea", "Chen");
    person.details.born_on = Some("2027-01-06".into());
    let refused = wrong(office.act(BO, &person));
    assert_eq!(
        refused,
        [("details.born_on".to_owned(), FieldCode::WrongForm)]
    );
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

/// An imported client with a card, who never signed in.
fn with_card(office: &Office) -> Id<Person> {
    let person = office.joins(&CreatePerson {
        email: Some("dee@example.com".into()),
        ..called("Dee", "Moss")
    });
    let customer = format!(
        "INSERT INTO payment_customers (person_id, merchant_id, provider_customer) VALUES ('{person}', 'mer_00000000010000000000000000', 'cus_1');"
    );
    office.studio.script(customer.leak());
    person
}

#[test]
fn an_address_from_staff_does_not_open_an_account_with_a_card() {
    let office = Office::desk();
    let dee = with_card(&office);
    assert!(office.reach(BO, &dee, "new@example.com").is_ok());
    // The provider was not even asked yet which cards there are.
    assert_eq!(office.signs_in("new@example.com"), None);
    assert_eq!(office.signs_in("dee@example.com"), Some(dee.clone()));
    let record = office.record(&dee);
    let closed: Vec<_> = record.contacts.iter().map(|one| one.kept_closed).collect();
    assert_eq!(closed, [false, true]);

    // Not even once the address that was there before is gone.
    let old = &record.contacts[0].contact_point_id;
    assert!(office.act(BO, &without(&dee, old)).is_ok());
    assert_eq!(office.signs_in("new@example.com"), None);
}

#[test]
fn an_address_opens_once_the_provider_says_that_there_is_no_card() {
    let office = Office::desk();
    let dee = with_card(&office);
    assert!(office.reach(BO, &dee, "new@example.com").is_ok());
    let read = "UPDATE payment_customers SET read_at = 1";
    office.studio.script(read);
    assert_eq!(office.signs_in("new@example.com"), Some(dee));
}

fn without(person: &Id<Person>, contact: &Id<ContactPoint>) -> RemoveContact {
    RemoveContact {
        person_id: person.clone(),
        contact_point_id: contact.clone(),
    }
}

/// Someone with a card, whose old address signs them in, and a new one from the desk.
fn moved_house(office: &Office) -> (Id<Person>, RemoveContact, LetClientIn) {
    let dee = with_card(office);
    let proves = "UPDATE contact_points SET sign_in = 1 WHERE value = 'dee@example.com'";
    office.studio.script(proves);
    assert!(office.reach(BO, &dee, "new@example.com").is_ok());
    let mut ids = office.record(&dee).contacts.into_iter();
    let mut next = || ids.next().unwrap().contact_point_id;
    let remove = without(&dee, &next());
    let let_in = LetClientIn {
        person_id: dee.clone(),
        contact_point_id: next(),
    };
    (dee, remove, let_in)
}

#[test]
fn only_a_manager_changes_what_opens_an_account() {
    let office = Office::desk();
    let (_, remove, let_in) = moved_house(&office);
    assert_eq!(code(office.act(BO, &remove)), Some(ProblemCode::NotAllowed));
    assert_eq!(code(office.act(BO, &let_in)), Some(ProblemCode::NotAllowed));
    // Whoever still gets in with the old one proves the new one themselves.
    assert_eq!(
        code(office.act(ANA, &let_in)),
        Some(ProblemCode::WrongMoment)
    );
}

#[test]
fn a_manager_lets_someone_in_with_a_new_address() {
    let office = Office::desk();
    let (dee, remove, let_in) = moved_house(&office);
    assert!(office.act(ANA, &remove).is_ok());
    assert_eq!(office.signs_in("new@example.com"), None);
    assert!(office.act(ANA, &let_in).is_ok());
    assert_eq!(office.signs_in("new@example.com"), Some(dee.clone()));
    assert!(!office.record(&dee).contacts[0].kept_closed);
    let customers = "SELECT count(*) AS n FROM payment_customers";
    assert_eq!(office.studio.count(customers), 0);
    assert_eq!(told(&office, "let_in"), 1);
}

#[test]
fn a_guardian_hears_that_they_look_after_someone_no_more() {
    let office = Office::desk();
    let child = office.joins(&called("Kit", "Fox"));
    assert!(office.act(BO, &looks_after(CY, &child)).is_ok());
    let remove = RemoveGuardian {
        guardian_id: id(CY),
        dependent_id: child,
    };
    assert!(office.act(BO, &remove).is_ok());
    assert_eq!(told(&office, "looks_after_no_more"), 1);
}

#[test]
fn a_new_address_opens_an_account_without_a_card() {
    let office = Office::desk();
    let kit = office.joins(&called("Kit", "Fox"));
    assert!(office.reach(BO, &kit, "kit@example.com").is_ok());
    assert_eq!(office.signs_in("kit@example.com"), Some(kit));
}

/// How many letters say this.
fn told(office: &Office, notice: &str) -> i64 {
    let count = format!(
        "SELECT count(*) AS n FROM effects WHERE kind IN ('SendNotice', 'SendLastNotice')
           AND effect_json LIKE '%\"{notice}\"%'"
    );
    office.studio.count(count.leak())
}

fn looks_after(guardian: u8, dependent: &Id<Person>) -> SetGuardian {
    SetGuardian {
        guardian_id: id(guardian),
        dependent_id: dependent.clone(),
        can_book: true,
        can_pay: true,
    }
}

#[test]
fn nobody_at_the_desk_names_themselves_a_guardian() {
    let office = Office::desk();
    let child = office.joins(&called("Kit", "Fox"));
    let refused = office.act(BO, &looks_after(BO, &child));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert_eq!(told(&office, "guardian_set"), 0);
    // An owner may, and could give themselves any right anyway.
    assert!(office.act(ANA, &looks_after(ANA, &child)).is_ok());
}

#[test]
fn everyone_in_a_family_hears_of_a_new_guardian() {
    let office = Office::desk();
    let child = office.joins(&CreatePerson {
        email: Some("kit@example.com".into()),
        ..called("Kit", "Fox")
    });
    assert!(office.act(BO, &looks_after(CY, &child)).is_ok());
    let count =
        || ["guardian_set", "guardian_added", "looks_after"].map(|notice| told(&office, notice));
    assert_eq!(count(), [1, 0, 1]);
    assert!(office.act(ANA, &looks_after(ANA, &child)).is_ok());
    assert_eq!(count(), [2, 1, 2]);
}

#[test]
fn what_someone_was_let_do_as_staff_ends_with_their_last_role() {
    let office = Office::desk();
    let before = office.joins(&called("Kit", "Fox"));
    let since = office.joins(&called("Lou", "Fox"));
    assert!(office.act(BO, &looks_after(CY, &before)).is_ok());
    for studio in [None, Some(1)] {
        assert!(office.give(ANA, CY, Role::Instructor, studio).is_ok());
    }
    // A later change of what they may do does not make it a matter of their role.
    assert!(office.act(BO, &looks_after(CY, &before)).is_ok());
    assert!(office.act(BO, &looks_after(CY, &since)).is_ok());
    let team: Team = read(office.look::<ListTeam>(ANA));
    let cy = team.items.iter().find(|one| one.person_id == id(CY));
    let guarded = || {
        let dependents = office.record(&id(CY)).dependents.into_iter();
        dependents.map(|one| one.given_name).collect::<Vec<_>>()
    };
    let mut left = [vec!["Kit", "Lou"], vec!["Kit"]].into_iter();
    for role in &cy.unwrap().roles {
        let role_grant_id = role.role_grant_id.clone();
        assert!(office.act(ANA, &TakeRole { role_grant_id }).is_ok());
        assert_eq!(guarded(), left.next().unwrap());
    }
    assert_eq!(told(&office, "looks_after_no_more"), 1);
}

#[test]
fn whoever_works_here_can_be_left_out_of_the_list() {
    let office = Office::desk();
    office.joins(&called("Bea", "Adams"));
    assert_eq!(office.found(""), ["Bea", "Ana", "Bo", "Cy"]);
    assert_eq!(office.found("staff=without"), ["Bea", "Cy"]);
    assert_eq!(office.found("staff=only"), ["Ana", "Bo"]);
    let first = office.people("staff=only&limit=1").next.unwrap();
    assert_eq!(office.found(&format!("staff=only&after={first}")), ["Bo"]);
    let found = office.people("at_a_glance=true&search=bea").items.remove(0);
    assert_eq!(found.glance, Some(Glance::default()));
    let first = office.people("staff=without&limit=1");
    let next = first.next.unwrap();
    let then = format!("staff=without&limit=1&after={next}");
    assert_eq!(office.found(&then), ["Cy"]);
}

/// The visits left on each pass of someone in this list, and the day they last came.
fn glance(desk: &Desk, person: u8, asked: &str) -> (Vec<Option<u32>>, Option<String>) {
    let people: People = read(desk.classes.office.ask::<ListPeople>(ANA, pairs(asked)));
    let mut lines = people.items.into_iter();
    let line = lines.find(|one| one.person_id == id(person)).unwrap();
    let glance = line.glance.unwrap();
    let left = glance.passes.into_iter().map(|pass| pass.left).collect();
    (left, glance.last_visit.map(|day| day.to_string()))
}

#[test]
fn a_line_says_at_a_glance_what_they_come_with_and_when_they_last_came() {
    let mut desk = Desk::open();
    desk.give_pass(EVE, 1);
    desk.give_pass(FLO, 10);
    let [first, second] = ["2027-01-05", "2027-01-06"].map(|day| desk.class(day, 5));
    for (person, class) in [(EVE, &first), (FLO, &first), (FLO, &second)] {
        assert!(desk.book(person, class).is_ok());
    }
    let glance = |desk: &Desk, person| glance(desk, person, "at_a_glance=true");
    assert_eq!(glance(&desk, FLO), (vec![Some(8)], None), "not yet");
    desk.at("2027-01-06T12:00:00Z");
    let on_tuesday = Some("2027-01-05".to_owned());
    assert_eq!(glance(&desk, FLO), (vec![Some(8)], on_tuesday.clone()));
    assert_eq!(glance(&desk, EVE), (vec![], on_tuesday), "it is used up");
    assert_eq!(glance(&desk, GUS), (vec![], None));
    desk.at("2027-02-01T12:00:00Z");
    assert_eq!(glance(&desk, FLO).0, [], "it is over");

    let plain: People = read(desk.classes.office.ask::<ListPeople>(ANA, pairs("")));
    assert!(plain.items.iter().all(|line| line.glance.is_none()));
}

#[test]
fn only_a_visit_that_took_place_is_the_last_one() {
    let mut desk = Desk::open();
    desk.give_pass(FLO, 10);
    let days = ["2027-01-05", "2027-01-06", "2027-01-07", "2027-01-08"];
    for class in days.map(|day| desk.class(day, 5)) {
        assert!(desk.book(FLO, &class).is_ok());
    }
    desk.at("2027-01-20T12:00:00Z");
    let last = |desk: &Desk, person| glance(desk, person, "at_a_glance=true").1;
    assert_eq!(last(&desk, FLO).as_deref(), Some("2027-01-08"));
    let studio = &desk.classes.office.studio;
    studio.script(
        "UPDATE bookings SET state = 'no_show' WHERE session_id IN
           (SELECT session_id FROM sessions WHERE local_on = '2027-01-08');
         UPDATE bookings SET state = 'late_cancelled' WHERE session_id IN
           (SELECT session_id FROM sessions WHERE local_on = '2027-01-07');
         UPDATE sessions SET state = 'cancelled' WHERE local_on = '2027-01-06';",
    );
    assert_eq!(last(&desk, FLO).as_deref(), Some("2027-01-05"));
    studio.script(
        "INSERT INTO imports (import_id, merchant_id, studio_id, source, future_uses, state, round,
           started_by, started_at) VALUES ('imp_00000000010000000000000000',
           'mer_00000000010000000000000000', 'stu_00000000010000000000000000', 'csv',
           'already_taken', 'applied', 1, 'per_00000000010000000000000000', 0);
         INSERT INTO past_visits (import_id, outside_id, person_id, service_name, on_day, outcome)
         SELECT 'imp_00000000010000000000000000', who || on_day, who, 'Flow', on_day, outcome FROM (
           SELECT 'per_00000000060000000000000000' AS who, '2026-12-01' AS on_day,
             'attended' AS outcome
           UNION ALL SELECT 'per_00000000070000000000000000', '2026-12-02', 'unknown'
           UNION ALL SELECT 'per_00000000070000000000000000', '2026-12-03', 'no_show'
           UNION ALL SELECT 'per_00000000070000000000000000', '2026-12-04', 'cancelled'
           UNION ALL SELECT 'per_00000000070000000000000000', '2031-01-01', 'unknown');",
    );
    assert_eq!(last(&desk, FLO).as_deref(), Some("2027-01-05"), "the later");
    assert_eq!(last(&desk, GUS).as_deref(), Some("2026-12-02"));
}

#[test]
fn a_pass_that_is_still_to_begin_is_not_one_to_come_with_today() {
    let desk = Desk::open();
    desk.give_pass(FLO, 10);
    let list = "at_a_glance=true";
    assert_eq!(glance(&desk, FLO, list).0, [Some(10)]);
    let studio = &desk.classes.office.studio;
    studio.script("UPDATE entitlements SET starts_on = '2027-01-20';");
    assert_eq!(glance(&desk, FLO, list).0, []);
}

#[test]
fn a_pass_on_hold_is_told_after_those_to_come_with_today() {
    let desk = Desk::open();
    desk.give_pass(EVE, 3);
    desk.give_pass(FLO, 10);
    let studio = &desk.classes.office.studio;
    studio.script("UPDATE entitlements SET state = 'paused' WHERE uses_granted = 3;");
    let states = || -> Vec<PassState> {
        let people: People = read(
            desk.classes
                .office
                .ask::<ListPeople>(ANA, pairs("at_a_glance=true")),
        );
        let mut lines = people.items.into_iter();
        let line = lines.find(|one| one.person_id == id(EVE)).unwrap();
        let passes = line.glance.unwrap().passes;
        passes.into_iter().map(|pass| pass.state).collect()
    };
    assert_eq!(states(), [PassState::Paused]);
    studio.script(
        "UPDATE entitlements SET person_id =
           (SELECT person_id FROM entitlements WHERE state = 'paused');",
    );
    assert_eq!(states(), [PassState::Active, PassState::Paused]);
}
