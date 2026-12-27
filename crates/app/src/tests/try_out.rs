//! What makes a try-out studio one, and keeps every other from being one.

use openmind_core::site::Origin;
use openmind_ports::repos::Store;
use openmind_ports::repos::try_out::TryOutMail;

use super::office::Office;
use super::*;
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
