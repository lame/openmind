//! What makes a try-out studio one, and keeps every other from being one.

use jiff::SignedDuration;
use openmind_contract::card_accounts::{ConnectCardAccount, DisconnectCardAccount};
use openmind_contract::instructors::SetInstructor;
use openmind_contract::sign_in::SetUp;
use openmind_contract::site_facts::SiteFacts;
use openmind_contract::snapshot::{GetSnapshot, Snapshot};
use openmind_core::access::Actor;
use openmind_core::card_account::AccountKeys;
use openmind_core::id::{Id, Merchant, Order, Payment};
use openmind_core::money::Cents;
use openmind_core::payment::PaymentState;
use openmind_core::sign_in::after;
use openmind_core::site::Origin;
use openmind_ports::effects::{Effect, Lanes};
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::try_out::TryOutMail;
use openmind_ports::repos::{Ending, Repos, Store};

use super::office::{ANA, BO, Office};
use super::private::Private;
use super::second_factor::read;
use super::sign_in::Desk;
use super::*;
use crate::action::{Said, Stop};
use crate::try_out::fill::{NotFilled, fill};
use crate::try_out::{CannotStart, has_news, keep_mail, let_in, mails, settle};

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

/// Of the studio of `Private`, whose instructor has a page.
fn told(private: &Private) -> Snapshot {
    read(private.desk.classes.office.look::<GetSnapshot>(ANA))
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
    let ask = Ask {
        now,
        ..copy.ask(&Actor::Visitor)
    };
    assert_eq!(fill(&copy.store, &from, &ask), Ok(()));

    let shown: Snapshot = read(answer::<GetSnapshot>(&copy.store, &ask, NOTHING));
    // The real one has no account for cards. A try-out has a made-up one.
    let mut private_sessions = from.facts.private_sessions.clone();
    for option in &mut private_sessions.items {
        assert!(!option.takes_cards);
        option.takes_cards = true;
    }
    let same = SiteFacts {
        private_sessions,
        company: shown.facts.company.clone(),
        products: shown.facts.products.clone(),
        ..from.facts
    };
    assert_eq!(shown.facts, same);
    let classes = shown.schedules.iter().flat_map(|studio| &studio.sessions);
    let classes: Vec<_> = classes
        .map(|one| (&one.session_id, one.instructor_id.clone()))
        .collect();
    assert_eq!(classes, [(&class, Some(id(BO)))]);
}

#[test]
fn only_an_empty_try_out_can_be_filled() {
    let private = Private::open();
    let from = told(&private);
    let now = private.desk.classes.office.now;
    let real = Studio::empty();
    let fills = |studio: &Studio| {
        let ask = Ask {
            now,
            ..studio.ask(&Actor::Visitor)
        };
        fill(&studio.store, &from, &ask)
    };
    assert_eq!(fills(&real), Err(NotFilled::NotEmpty));
    let copy = Studio::empty();
    assert_eq!(settle(&copy.store, true, now), Ok(()));
    assert_eq!(fills(&copy), Ok(()));
    assert_eq!(fills(&copy), Err(NotFilled::NotEmpty));
}

/// The made-up provider would take a real key too, and the box would then ask for real cards.
#[test]
fn no_other_account_takes_cards_in_a_try_out() {
    let private = Private::open();
    let from = told(&private);
    let copy = Studio::empty();
    let ask = Ask {
        now: private.desk.classes.office.now,
        ..copy.ask(&Actor::Visitor)
    };
    assert_eq!(settle(&copy.store, true, ask.now), Ok(()));
    assert_eq!(fill(&copy.store, &from, &ask), Ok(()));
    let connects = ConnectCardAccount::example();
    let keys = AccountKeys::read(&connects.secret_key.0, &connects.public_key).unwrap();
    let said = Said::CardAccount(keys);
    let ask = Ask {
        outside: Some(&said),
        ..ask
    };
    let tries = |work: &dyn Fn(&dyn Repos) -> Option<Stop>| {
        let mut stopped = None;
        let looked = copy.store.look(&mut |repos| {
            stopped = work(repos);
            Ok(())
        });
        assert_eq!(looked, Ok(()));
        stopped
    };
    let no = Some(Stop::from(ProblemCode::NotInTryOut));
    assert_eq!(tries(&|repos| connects.run(repos, &ask).err()), no);
    let disconnects = DisconnectCardAccount::example();
    assert_eq!(tries(&|repos| disconnects.run(repos, &ask).err()), no);
}

#[test]
fn only_a_try_out_that_is_set_up_by_hand_begins_with_made_up_cards() {
    for (is_try_out, expected) in [(true, vec!["pk_test_try_out_studio"]), (false, vec![])] {
        let studio = Studio::empty();
        let settled = settle(&studio.store, is_try_out, Timestamp::UNIX_EPOCH);
        assert_eq!(settled, Ok(()));
        let desk = Desk::of(studio);
        assert!(desk.act(None, &SetUp::example()).is_ok());
        let again = desk.act(None, &SetUp::example());
        assert_eq!(again.unwrap_err().problem.code, ProblemCode::AlreadySetUp);
        let mut accounts = Vec::new();
        let looked = desk.studio.store.look(&mut |repos| {
            accounts = repos.connections().card_accounts()?;
            Ok(())
        });
        assert_eq!(looked, Ok(()));
        let keys: Vec<_> = accounts.iter().map(|one| one.public.as_str()).collect();
        assert_eq!(keys, expected);
    }
}

#[test]
fn what_the_made_up_cards_know_is_kept() {
    let copy = Studio::empty();
    let reads = || {
        let mut found = None;
        let looked = copy.store.look(&mut |repos| {
            found = repos.try_out().cards()?;
            Ok(())
        });
        assert_eq!(looked, Ok(()));
        found
    };
    assert_eq!(reads(), None);
    for known in ["first", "second"] {
        let kept = copy.store.change(&mut |repos| {
            repos.try_out().keep_cards(known)?;
            Ok(Ending::Keep)
        });
        assert_eq!(kept, Ok(()));
        assert_eq!(reads().as_deref(), Some(known));
    }
}

#[test]
fn news_of_a_try_out_payment_plans_one_look() {
    let studio = Studio::set_up();
    studio.script(
        "INSERT INTO orders VALUES ('ord_00000000010000000000000000', 1,
           'mer_00000000010000000000000000', 'stu_00000000110000000000000000', NULL, NULL, 'web',
           'awaiting_payment', 'USD', 100, 0, 0, 0, 100, NULL, NULL, 0, 0, 1);",
    );
    let payment: Id<Payment> = id(1);
    let row = CardPaymentRow {
        id: payment.clone(),
        order: id::<Order>(1),
        merchant: id::<Merchant>(1),
        amount: Cents::new(100).unwrap(),
        goods: Cents::new(100).unwrap(),
        state: PaymentState::NeedsClient,
        provider: None,
        attempt: 1,
        card: None,
        here: None,
        reader: None,
        failure: None,
        created_at: Timestamp::UNIX_EPOCH,
        settled_at: None,
    };
    let added = studio.store.change(&mut |repos| {
        repos.card_payments().add(&row)?;
        Ok(Ending::Keep)
    });
    assert_eq!(added, Ok(()));
    let ask = studio.ask(&Actor::Visitor);
    let at = after(ask.now, SignedDuration::from_secs(16));
    assert_eq!(has_news(&studio.store, payment.as_str(), at, &ask), Ok(()));
    let mut taken = Vec::new();
    let claimed = studio.store.change(&mut |repos| {
        taken = repos.effects().claim_due(at, at, 5, Lanes::AllOthers)?;
        Ok(Ending::Undo)
    });
    assert_eq!(claimed, Ok(()));
    let wanted = Effect::FollowPayment {
        payment,
        asked: None,
    };
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].effect, wanted);

    let empty = Studio::set_up();
    let ask = empty.ask(&Actor::Visitor);
    assert_eq!(has_news(&empty.store, "not-an-id", ask.now, &ask), Ok(()));
    let unknown = id::<Payment>(9);
    assert_eq!(
        has_news(&empty.store, unknown.as_str(), ask.now, &ask),
        Ok(())
    );
    let mut next = None;
    let looked = empty.store.look(&mut |repos| {
        next = repos.effects().next_due()?;
        Ok(())
    });
    assert_eq!((looked, next), (Ok(()), None));
}
