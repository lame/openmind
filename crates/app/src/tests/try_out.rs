//! What makes a try-out studio one, and keeps every other from being one.

use openmind_contract::instructors::SetInstructor;
use openmind_contract::schedule::{GetSchedule, Schedule};
use openmind_contract::site_facts::SiteFacts;
use openmind_contract::try_out::{FillTryOut, StudioSchedule};
use openmind_core::access::Actor;
use openmind_core::id::Studio as StudioKind;
use openmind_core::site::Origin;
use openmind_ports::repos::Store;
use openmind_ports::repos::try_out::TryOutMail;

use super::office::{ANA, BO, Office};
use super::private::Private;
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::site_facts::GetSiteFacts;
use crate::try_out::fill::{NotFilled, fill};
use crate::try_out::{CannotStart, keep_mail, let_in, mails, settle};

#[test]
fn a_studio_is_a_try_out_from_the_start_or_never() {
    let empty = Studio::empty();
    let empty = &empty.store;
    let now = Office::open().now;
    assert_eq!(settle(empty, true, now), Ok(()));
    assert_eq!(settle(empty, true, now), Ok(()));
    assert_eq!(settle(empty, false, now), Err(CannotStart::OtherKind));

    let real = Office::open();
    let real = &real.studio.store;
    assert_eq!(settle(real, false, now), Ok(()));
    assert_eq!(settle(real, true, now), Err(CannotStart::OtherKind));
    assert_eq!(settle(real, false, now), Ok(()));
}

#[test]
fn a_page_on_somebodys_computer_is_listed_when_it_first_asks() {
    let office = Office::open();
    let store = &office.studio.store;
    let pages = [
        "http://localhost:3000",
        "https://www.example.com",
        "http://localhost:3000",
        "http://127.0.0.1:8080",
    ];
    for page in pages {
        let_in(store, page, &office.studio.ids, office.now).unwrap();
    }
    let mut listed = Vec::new();
    let looked = store.look(&mut |repos| {
        listed = repos.sites().list()?;
        Ok(())
    });
    looked.unwrap();
    let origins: Vec<_> = listed.iter().flat_map(|site| &site.origins).collect();
    let origins: Vec<_> = origins.into_iter().map(Origin::as_str).collect();
    assert_eq!(origins, ["http://localhost:3000", "http://127.0.0.1:8080"]);
    assert_eq!(listed.len(), 1);
}

#[test]
fn its_mail_takes_only_addresses_that_are_nobodys() {
    let office = Office::open();
    let store = &office.studio.store;
    let mail = |to: &str, subject: &str| TryOutMail {
        to: to.to_owned(),
        subject: subject.to_owned(),
        body: "1234 5678".to_owned(),
        sent_at: office.now,
    };
    assert_eq!(keep_mail(store, mail("Ana@Example.com", "one")), Ok(true));
    assert_eq!(keep_mail(store, mail("ana@example.com", "two")), Ok(true));
    assert_eq!(keep_mail(store, mail("cy@example.com", "three")), Ok(true));
    for other in ["ana@example.org", "ana@example.com.example.org"] {
        assert_eq!(keep_mail(store, mail(other, "four")), Ok(false));
        assert_eq!(mails(store, other).unwrap().items, []);
    }
    let read = mails(store, "ANA@example.com").unwrap().items;
    let subjects: Vec<_> = read.iter().map(|mail| mail.subject.as_str()).collect();
    assert_eq!(subjects, ["two", "one"]);
}

const DAYS: &str = "from=2027-01-05&to=2027-01-08";

/// Of the studio of `Private`, whose instructor has a page.
fn told(private: &Private) -> FillTryOut {
    let office = &private.desk.classes.office;
    let asked = format!("studio_id={}&{DAYS}", id::<StudioKind>(1));
    let schedule: Schedule = read(office.ask::<GetSchedule>(ANA, pairs(&asked)));
    FillTryOut {
        facts: read(office.look::<GetSiteFacts>(ANA)),
        schedules: vec![StudioSchedule {
            studio_id: id(1),
            items: schedule.items,
        }],
    }
}

#[test]
fn it_shows_the_same_as_the_real_studio_under_the_same_ids() {
    let private = Private::open();
    let shown = SetInstructor {
        person_id: id(BO),
        published: true,
        ..SetInstructor::example()
    };
    assert!(private.desk.act(ANA, &shown).is_ok());
    let class = private.desk.class("2027-01-06", 10);
    let office = &private.desk.classes.office;
    let from = told(&private);
    assert_eq!(from.facts.private_sessions.items.len(), 1);

    let copy = Studio::empty();
    let now = office.now;
    assert_eq!(settle(&copy.store, true, now), Ok(()));
    assert_eq!(fill(&copy.store, &from, &copy.ids, now), Ok(()));

    let ask = Ask {
        now,
        ..copy.ask(&Actor::Visitor)
    };
    let facts: SiteFacts = read(answer::<GetSiteFacts>(&copy.store, &ask, NOTHING));
    let same = SiteFacts {
        company: facts.company.clone(),
        products: facts.products.clone(),
        ..from.facts
    };
    assert_eq!(facts, same);
    let asked = format!("studio_id={}&{DAYS}", id::<StudioKind>(1));
    let schedule: Schedule = read(answer::<GetSchedule>(&copy.store, &ask, pairs(&asked)));
    let classes = schedule.items.into_iter();
    let classes: Vec<_> = classes
        .map(|one| (one.session_id, one.instructor_id))
        .collect();
    assert_eq!(classes, [(class, Some(id(BO)))]);
}

#[test]
fn only_an_empty_try_out_can_be_filled() {
    let private = Private::open();
    let from = told(&private);
    let now = private.desk.classes.office.now;
    let real = Studio::empty();
    let fills = |studio: &Studio| fill(&studio.store, &from, &studio.ids, now);
    assert_eq!(fills(&real), Err(NotFilled::NotEmpty));
    let copy = Studio::empty();
    assert_eq!(settle(&copy.store, true, now), Ok(()));
    assert_eq!(fills(&copy), Ok(()));
    assert_eq!(fills(&copy), Err(NotFilled::NotEmpty));
}
