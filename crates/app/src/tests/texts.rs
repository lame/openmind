//! Text messages beside the emails, with a made-up phone network.

use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_contract::bookings::{BookForClient, BookingMade};
use openmind_contract::outages::Stopped;
use openmind_contract::sign_in::Token;
use openmind_contract::substitutes::AskForSubstitute;
use openmind_contract::texts::{
    CheckTexts, ConnectTexts, DisconnectTexts, MyTexts, SetMyTexts, SetTextLimit, TextAccount,
    TextAccounts,
};
use openmind_core::card_account::AccountState;
use openmind_core::id::{Booking, Session};
use openmind_core::sign_in::after;
use openmind_core::texting::Registration;
use openmind_ports::effects::Lanes;
use openmind_ports::repos::{Ending, Repos, Store};
use openmind_ports::service::{FaultKind, Written};
use openmind_testkit::messages::Mailbox;
use openmind_testkit::robots::MadeUpRobots;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::{Phones, text_fault};
use openmind_testkit::videos::VideoShelf;

use super::booking::{Desk, EVE, FLO, GUS};
use super::cards::outages::stopped;
use super::cards::{Nobody, no_apps, no_cards, no_old_systems};
use super::office::{ANA, BO, wrong};
use super::schedule::{cancel, change};
use super::second_factor::read;
use super::telling::{give_addresses, post_and_text};
use super::*;
use crate::action::Said;
use crate::before::{Services, before};
use crate::texts::accounts::ListTextAccounts;
use crate::texts::mine::{GetMyTexts, hear_answer};

const EVES: &str = "+13055550105";
const FLOS: &str = "+13055550106";
const BOS: &str = "+13055550102";
/// A Friday. Its class begins at six in the evening in New York.
const DAY: &str = "2027-01-08";
const WELCOME: &str = "You get texts about your bookings and classes from now on.";
/// Ten days later.
const LATER: &str = "2027-01-18";

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// A live studio that sends texts. Eve and Flo have a pass and an email address.
struct Studio {
    desk: Desk,
    phones: Phones,
    mail: Mailbox,
}

impl Studio {
    fn without_texts() -> Self {
        let desk = Desk::open();
        give_addresses(&desk.classes.office);
        for person in [EVE, FLO, GUS] {
            desk.give_pass(person, 10);
        }
        Self {
            desk,
            phones: Phones::default(),
            mail: Mailbox::default(),
        }
    }

    fn open() -> Self {
        let studio = Self::without_texts();
        assert!(studio.connects(ANA, &keys()).is_ok());
        studio
    }

    fn now(&self) -> Timestamp {
        self.desk.classes.office.now
    }

    /// As the web does it: what Twilio must say is asked first.
    fn first<C: Command>(&self, person: u8, command: &C) -> Outcome {
        let said = self.asks_twilio(person, command)?;
        self.then(person, command, said.as_ref())
    }

    fn asks_twilio<C: Command>(&self, person: u8, command: &C) -> Result<Option<Said>, Failed> {
        let office = &self.desk.classes.office;
        let input = serde_json::to_string(command).unwrap();
        let actor = office.person(person);
        let ask = Ask {
            now: office.now,
            ..office.studio.ask(&actor)
        };
        let services = Services {
            sign_in: &Nobody,
            programs: &Nobody,
            accounts: &no_cards(),
            apps: &no_apps(),
            texting: &self.phones,
            videos: &VideoShelf::default(),
            rooms: &LiveHouse::default(),
            robots: &MadeUpRobots,
            old_systems: &no_old_systems(),
        };
        let said = before(
            services,
            &office.studio.store,
            &ask,
            (C::FACTS.path, &input),
        );
        said.now_or_never().unwrap()
    }

    fn then<C: Command>(&self, person: u8, command: &C, said: Option<&Said>) -> Outcome {
        let office = &self.desk.classes.office;
        let input = serde_json::to_string(command).unwrap();
        let actor = office.person(person);
        let ask = Ask {
            now: office.now,
            outside: said,
            ..office.studio.ask(&actor)
        };
        let key = office.studio.ids.next("press-of-a-button");
        let sent = Sent {
            input: Input::Json(&input),
            idempotency_key: Some(&key),
        };
        execute::<C>(&office.studio.store, &ask, sent)
    }

    fn connects(&self, person: u8, wanted: &ConnectTexts) -> Outcome {
        self.first(person, wanted)
    }

    fn account(&self) -> TextAccount {
        let office = &self.desk.classes.office;
        let accounts: TextAccounts = read(office.look::<ListTextAccounts>(ANA));
        accounts.items[0].account.clone().unwrap()
    }

    fn checks(&self) -> Outcome {
        let connection_id = self.account().connection_id;
        self.first(ANA, &CheckTexts { connection_id })
    }

    fn limits(&self, monthly_parts: u32) {
        let connection_id = self.account().connection_id;
        let limit = SetTextLimit {
            connection_id,
            monthly_parts: monthly_parts.into(),
        };
        assert!(self.desk.act(ANA, &limit).is_ok());
    }

    fn wants(&self, person: u8, phone: &str) -> Outcome {
        let wanted = SetMyTexts {
            wanted: true,
            phone: Some(phone.to_owned().into()),
        };
        self.desk.act(person, &wanted)
    }

    fn mine(&self, person: u8) -> MyTexts {
        read(self.desk.classes.office.look::<GetMyTexts>(person))
    }

    /// Lets time pass until then, and answers with the texts that went out meanwhile.
    fn until(&mut self, then: Timestamp) -> Vec<String> {
        let office = &mut self.desk.classes.office;
        office.now = then;
        // An email comes first, and plans its text.
        for _ in 0..2 {
            post_and_text(office, then, (&self.mail, &self.phones));
        }
        let sent = self.phones.0.sent.take().into_iter();
        sent.map(|one| format!("{} {}", one.to.as_str(), one.text))
            .collect()
    }

    fn soon(&mut self) -> Vec<String> {
        let then = after(self.now(), SignedDuration::from_mins(2));
        self.until(then)
    }

    /// Eve wants texts, and has read the first.
    fn with_eve() -> Self {
        let mut studio = Self::open();
        assert!(studio.wants(EVE, EVES).is_ok());
        assert_eq!(studio.soon().len(), 1);
        studio
    }

    fn booked(&mut self, person: u8, day: &str) -> (Id<Session>, Id<Booking>) {
        let class = self.desk.class(day, 5);
        let made: BookingMade = read(self.desk.book(person, &class));
        assert_eq!(self.soon(), [""; 0]);
        (class, made.booking_id)
    }

    fn moves_to_seven(&self, class: &Id<Session>) {
        self.moves(class, (DAY, "19:00"));
    }

    fn moves(&self, class: &Id<Session>, (day, time): (&str, &str)) {
        let mut plan = self.desk.classes.plan(time);
        plan.capacity = 5.into();
        let moved = self.desk.act(ANA, &change(class.clone(), day, plan, 1));
        assert!(moved.is_ok());
    }

    fn answers(&self, from: &str, body: &str) -> bool {
        let actor = Actor::Visitor;
        let address = self.account().answers_at;
        let name = address.rsplit('/').next().unwrap();
        let office = &self.desk.classes.office;
        let ask = Ask {
            now: office.now,
            ..office.studio.ask(&actor)
        };
        let form = format!("From={}&Body={body}", from.replace('+', "%2B"));
        hear_answer(&office.studio.store, &ask, (name, &form)).unwrap()
    }
}

fn keys() -> ConnectTexts {
    let sid = |kind: &str| format!("{kind}{}", "0a".repeat(16));
    ConnectTexts {
        merchant_id: id(1),
        account: sid("AC").into(),
        key: sid("SK").into(),
        secret: Token(Secret::new("s3cret".repeat(4))),
        service: sid("MG").into(),
    }
}

#[test]
fn the_keys_are_tried_and_never_shown() {
    let studio = Studio::open();
    let account = studio.account();
    assert_eq!(account.state, AccountState::Working);
    assert_eq!(account.registration, Registration::None);
    assert!(account.hears);
    assert_eq!(account.monthly_parts, 1_000);
    assert_eq!(
        studio.phones.0.answers.borrow().as_ref(),
        Some(&account.answers_at)
    );
    let shown = format!(
        "{:?}",
        studio.desk.classes.office.look::<ListTextAccounts>(ANA)
    );
    assert!(
        !shown.contains("s3cret") && !shown.contains("SK0a"),
        "{shown}"
    );
}

#[test]
fn a_key_that_does_not_fit_is_told_at_its_field() {
    let studio = Studio::without_texts();
    let short = ConnectTexts {
        service: "MG1".into(),
        ..keys()
    };
    assert_eq!(wrong(studio.connects(ANA, &short))[0].0, "service");
    for (kind, field) in [
        (FaultKind::SignIn, "secret"),
        (FaultKind::NotFound, "service"),
    ] {
        *studio.phones.0.closed.borrow_mut() = Some(kind);
        assert_eq!(wrong(studio.connects(ANA, &keys()))[0].0, field);
    }
    *studio.phones.0.closed.borrow_mut() = None;
    studio.phones.0.is_foreign.set(true);
    assert_eq!(wrong(studio.connects(ANA, &keys()))[0].0, "account");
    let nobody = ConnectTexts {
        merchant_id: id(9),
        ..keys()
    };
    assert_eq!(
        code(studio.connects(ANA, &nobody)),
        Some(ProblemCode::NotFound)
    );
    *studio.phones.0.closed.borrow_mut() = Some(FaultKind::Down);
    let down = code(studio.connects(ANA, &keys()));
    assert_eq!(down, Some(ProblemCode::ServiceUnavailable));
    let not_theirs = code(studio.connects(BO, &keys()));
    assert_eq!(not_theirs, Some(ProblemCode::NotAllowed));
}

#[test]
fn a_look_shows_how_it_stands_and_keys_that_were_taken_back() {
    let studio = Studio::open();
    *studio.phones.0.registration.borrow_mut() = Some(Registration::Approved);
    assert!(studio.checks().is_ok());
    assert_eq!(studio.account().registration, Registration::Approved);
    *studio.phones.0.closed.borrow_mut() = Some(FaultKind::Down);
    let down = code(studio.checks());
    assert_eq!(down, Some(ProblemCode::ServiceUnavailable));
    assert_eq!(studio.account().state, AccountState::Working);
    *studio.phones.0.closed.borrow_mut() = Some(FaultKind::SignIn);
    assert!(studio.checks().is_ok());
    assert_eq!(studio.account().state, AccountState::NeedsSignIn);
    // New keys keep the limit.
    studio.limits(50);
    *studio.phones.0.closed.borrow_mut() = None;
    assert!(studio.connects(ANA, &keys()).is_ok());
    let account = studio.account();
    assert_eq!(
        (account.state, account.monthly_parts),
        (AccountState::Working, 50)
    );
}

#[test]
fn a_late_look_says_nothing_of_newer_keys() {
    let studio = Studio::open();
    let connection_id = studio.account().connection_id;
    let look = CheckTexts { connection_id };
    *studio.phones.0.closed.borrow_mut() = Some(FaultKind::SignIn);
    let said = studio.asks_twilio(ANA, &look).unwrap();
    *studio.phones.0.closed.borrow_mut() = None;
    assert!(studio.connects(ANA, &keys()).is_ok());
    assert!(studio.then(ANA, &look, said.as_ref()).is_ok());
    assert_eq!(studio.account().state, AccountState::Working);
}

#[test]
fn a_limit_outlives_the_account_it_was_set_for() {
    let studio = Studio::open();
    studio.limits(5);
    let connection_id = studio.account().connection_id;
    let gone = DisconnectTexts { connection_id };
    assert!(studio.desk.act(ANA, &gone).is_ok());
    assert!(studio.connects(ANA, &keys()).is_ok());
    assert_eq!(studio.account().monthly_parts, 5);
}

#[test]
fn a_yes_needs_a_number() {
    let studio = Studio::open();
    let before = studio.mine(EVE);
    assert!(before.offered && !before.wanted && before.phone.is_none());
    let nowhere = SetMyTexts {
        wanted: true,
        phone: None,
    };
    assert_eq!(wrong(studio.desk.act(EVE, &nowhere))[0].0, "phone");
    assert_eq!(wrong(studio.wants(EVE, "0105"))[0].0, "phone");
    assert_eq!(wrong(studio.wants(EVE, " "))[0].0, "phone");
    // A number beside a no would be lost without a word.
    let lost = SetMyTexts {
        wanted: false,
        phone: Some(EVES.to_owned().into()),
    };
    assert_eq!(wrong(studio.desk.act(EVE, &lost))[0].0, "phone");
}

#[test]
fn the_first_text_says_how_to_end_them() {
    let mut studio = Studio::open();
    assert!(studio.wants(EVE, EVES).is_ok());
    let sent = studio.soon();
    assert_eq!(sent.len(), 1);
    assert!(
        sent[0].starts_with(EVES) && sent[0].contains(WELCOME),
        "{sent:?}"
    );
    assert!(sent[0].contains("STOP") && sent[0].contains("rates may apply"));
    let after = studio.mine(EVE);
    assert_eq!((after.wanted, after.phone.as_deref()), (true, Some(EVES)));
    // The same yes again is no news.
    assert!(studio.wants(EVE, EVES).is_ok());
    assert_eq!(studio.soon(), [""; 0]);
}

#[test]
fn nobody_can_send_first_texts_to_strangers_over_and_over() {
    let mut studio = Studio::open();
    for last in 1..=3 {
        assert!(studio.wants(EVE, &format!("+1305555012{last}")).is_ok());
        assert_eq!(studio.soon().len(), 1);
    }
    let fourth = code(studio.wants(EVE, "+13055550124"));
    assert_eq!(fourth, Some(ProblemCode::TooManyRequests));
}

#[test]
fn only_the_number_that_was_typed_last_gets_a_first_text() {
    let mut studio = Studio::open();
    // 11 PM, so they wait for the morning.
    studio.until(at("2027-01-07T04:00:00Z"));
    assert!(studio.wants(EVE, "+13055550199").is_ok());
    assert_eq!(studio.soon(), [""; 0]);
    assert!(studio.wants(EVE, EVES).is_ok());
    assert_eq!(studio.soon(), [""; 0]);
    let sent = studio.until(at("2027-01-07T13:01:00Z"));
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].starts_with(EVES) && sent[0].contains(WELCOME));
    // Whoever has the wrong number says nothing for Eve.
    assert!(studio.answers("+13055550199", "STOP"));
    assert!(studio.mine(EVE).wanted);
}

#[test]
fn whoever_missed_the_first_text_learns_how_to_end_them_from_the_next() {
    let mut studio = Studio::open();
    studio.limits(0);
    assert!(studio.wants(EVE, EVES).is_ok());
    assert_eq!(studio.soon(), [""; 0]);
    studio.limits(100);
    for (day, says_how) in [(DAY, true), ("2027-01-09", false)] {
        let (class, _) = studio.booked(EVE, day);
        assert!(studio.desk.act(ANA, &cancel(class.clone())).is_ok());
        let sent = studio.soon();
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert_eq!(sent[0].contains("STOP to end"), says_how, "{sent:?}");
    }
}

#[test]
fn a_studio_without_an_account_offers_no_texts() {
    let mut studio = Studio::without_texts();
    assert!(!studio.mine(EVE).offered);
    assert_eq!(code(studio.wants(EVE, EVES)), Some(ProblemCode::NotFound));
    let mut other = Studio::with_eve();
    let connection_id = other.account().connection_id;
    let gone = DisconnectTexts { connection_id };
    assert!(other.desk.act(ANA, &gone).is_ok());
    assert!(!other.mine(EVE).offered);
    let (class, _) = other.booked(EVE, DAY);
    assert!(other.desk.act(ANA, &cancel(class.clone())).is_ok());
    assert_eq!(other.soon(), [""; 0]);
    assert_eq!(studio.soon(), [""; 0]);
}

#[test]
fn a_reminder_comes_by_text_too_and_only_to_who_wants_it() {
    let mut studio = Studio::with_eve();
    let class = studio.desk.class(DAY, 5);
    for person in [EVE, FLO] {
        assert!(studio.desk.book(person, &class).is_ok());
    }
    assert_eq!(studio.soon(), [""; 0]);
    studio.mail.sent.take();
    let sent = studio.until(at("2027-01-07T23:00:00Z"));
    assert_eq!(studio.mail.sent.take().len(), 2);
    let [text] = &sent[..] else {
        panic!("{sent:?}");
    };
    assert!(text.starts_with(EVES), "{text}");
    assert!(text.contains(": Reminder: ") && text.contains("Friday, January 8 at 6:00 PM."));
    assert_eq!(studio.until(at("2027-01-08T12:00:00Z")), [""; 0]);
    assert_eq!(studio.account().used_parts, 3);
}

#[test]
fn what_is_cancelled_or_moved_comes_by_text_and_a_night_is_kept_quiet() {
    let mut studio = Studio::with_eve();
    let (class, _) = studio.booked(EVE, DAY);
    // 11 PM.
    studio.until(at("2027-01-07T04:00:00Z"));
    studio.moves_to_seven(&class);
    assert_eq!(studio.soon(), [""; 0]);
    let sent = studio.until(at("2027-01-07T13:00:00Z"));
    assert_eq!(sent.len(), 1);
    assert!(sent[0].contains("Your booking has changed") && sent[0].contains("7:00 PM"));
    // What is called off can't wait for the morning.
    studio.until(at("2027-01-08T04:00:00Z"));
    assert!(studio.desk.act(ANA, &cancel(class.clone())).is_ok());
    let sent = studio.soon();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].contains("Cancelled by the studio"), "{sent:?}");
}

/// Two records of one person became one in the night.
#[test]
fn a_text_that_waits_goes_to_the_record_that_stayed() {
    let mut studio = Studio::with_eve();
    let (class, _) = studio.booked(EVE, DAY);
    studio.until(at("2027-01-07T04:00:00Z"));
    studio.moves_to_seven(&class);
    assert_eq!(studio.soon(), [""; 0]);
    let (keep, other, now) = (id(GUS), id(EVE), studio.now());
    let store = &studio.desk.classes.office.studio.store;
    store
        .change(&mut |repos| {
            repos.joining().join(&keep, &other, now)?;
            Ok(Ending::Keep)
        })
        .unwrap();
    let sent = studio.until(at("2027-01-07T13:00:00Z"));
    assert_eq!(sent.len(), 1, "{sent:?}");
}

#[test]
fn an_early_class_that_is_days_away_waits_for_the_morning() {
    let mut studio = Studio::with_eve();
    let (class, _) = studio.booked(EVE, LATER);
    // 2 AM.
    studio.until(at("2027-01-08T07:00:00Z"));
    studio.moves(&class, (LATER, "09:45"));
    assert_eq!(studio.soon(), [""; 0]);
    let sent = studio.until(at("2027-01-08T13:01:00Z"));
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].contains("9:45 AM"));
}

#[test]
fn news_that_an_email_brings_on_its_second_try_comes_by_text_too() {
    let mut studio = Studio::with_eve();
    let (class, _) = studio.booked(EVE, DAY);
    studio.moves_to_seven(&class);
    studio.mail.faults.replace(vec![FaultKind::Down; 2]);
    assert_eq!(studio.soon().len(), 1);
    // The same email once more, with the same news.
    assert_eq!(studio.soon(), [""; 0]);
    assert!(studio.desk.act(ANA, &cancel(class.clone())).is_ok());
    let later = after(studio.now(), SignedDuration::from_hours(1));
    let sent = studio.until(later);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].contains("Cancelled by the studio"));
}

#[test]
fn what_is_no_longer_so_in_the_morning_is_not_said() {
    let mut studio = Studio::with_eve();
    let (class, booking) = studio.booked(EVE, DAY);
    studio.until(at("2027-01-07T04:00:00Z"));
    studio.moves_to_seven(&class);
    assert_eq!(studio.soon(), [""; 0]);
    studio.desk.cancel(EVE, &booking);
    assert_eq!(studio.until(at("2027-01-07T13:30:00Z")), [""; 0]);
}

#[test]
fn a_free_place_is_offered_by_text() {
    let mut studio = Studio::with_eve();
    let class = studio.desk.class(DAY, 1);
    let made: BookingMade = read(studio.desk.book(FLO, &class));
    studio.desk.wait(EVE, &class);
    assert_eq!(studio.soon(), [""; 0]);
    // After the last moment to cancel for free, they are asked first.
    studio.until(at("2027-01-08T14:00:00Z"));
    studio.desk.cancel(FLO, &made.booking_id);
    let sent = studio.soon();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].contains("A place is free for you") && sent[0].contains("until"));
}

#[test]
fn several_things_at_once_are_one_text() {
    let mut studio = Studio::with_eve();
    let (one, _) = studio.booked(EVE, DAY);
    let (other, _) = studio.booked(EVE, "2027-01-09");
    for class in [&one, &other] {
        assert!(studio.desk.act(ANA, &cancel(class.clone())).is_ok());
    }
    let sent = studio.soon();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].ends_with("There is more in your email."));
}

#[test]
fn stop_counts_for_everyone_with_that_phone() {
    let mut studio = Studio::with_eve();
    assert!(studio.wants(FLO, EVES).is_ok());
    assert_eq!(studio.soon().len(), 1);
    assert!(studio.answers(EVES, "Is+it+still+on%3F"));
    assert!(studio.mine(EVE).wanted);
    assert!(studio.answers(EVES, "Stop"));
    for person in [EVE, FLO] {
        let mine = studio.mine(person);
        assert_eq!((mine.wanted, mine.stopped), (false, true));
    }
}

#[test]
fn after_stop_only_the_email_comes() {
    let mut studio = Studio::with_eve();
    let (class, _) = studio.booked(EVE, DAY);
    assert!(studio.answers(EVES, "Stop"));
    studio.mail.sent.take();
    assert!(studio.desk.act(ANA, &cancel(class.clone())).is_ok());
    assert_eq!(studio.soon(), [""; 0]);
    let sent = studio.mail.sent.take();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to.as_str(), "eve@example.com");
}

#[test]
fn an_address_that_is_not_ours_hears_nothing() {
    let studio = Studio::with_eve();
    let actor = Actor::Visitor;
    let office = &studio.desk.classes.office;
    let ask = office.studio.ask(&actor);
    let name = format!("{}.x", id::<openmind_core::id::Merchant>(1));
    let form = "From=%2B13055550105&Body=STOP";
    assert!(!hear_answer(&office.studio.store, &ask, (&name, form)).unwrap());
    assert!(studio.mine(EVE).wanted);
    // Twilio asks again and again if it gets no answer, so what we cannot read is taken.
    assert!(studio.answers("a-name", "STOP") && studio.mine(EVE).wanted);
}

#[test]
fn who_stopped_at_the_phone_company_is_noted() {
    let mut studio = Studio::with_eve();
    let (class, _) = studio.booked(EVE, DAY);
    let stopped = Written::Not(text_fault(FaultKind::Refused, Some("21610")));
    studio.phones.0.outcomes.borrow_mut().push_back(stopped);
    assert!(studio.desk.act(ANA, &cancel(class.clone())).is_ok());
    assert_eq!(studio.soon(), [""; 0]);
    let mine = studio.mine(EVE);
    assert_eq!((mine.wanted, mine.stopped), (false, true));
    // Only the first text was paid for.
    assert_eq!(studio.account().used_parts, 2);
}

#[test]
fn a_text_whose_answer_was_lost_does_not_go_twice() {
    let mut studio = Studio::with_eve();
    let (class, _) = studio.booked(EVE, DAY);
    let lost = Written::Maybe(text_fault(FaultKind::Down, None));
    studio.phones.0.outcomes.borrow_mut().push_back(lost);
    assert!(studio.desk.act(ANA, &cancel(class.clone())).is_ok());
    assert_eq!(studio.soon().len(), 1);
    assert_eq!(studio.soon(), [""; 0]);
}

#[test]
fn a_text_that_never_left_is_tried_again() {
    let mut studio = Studio::with_eve();
    let (class, _) = studio.booked(EVE, DAY);
    let busy = Written::Not(text_fault(FaultKind::RateLimited, None));
    studio.phones.0.outcomes.borrow_mut().push_back(busy);
    assert!(studio.desk.act(ANA, &cancel(class.clone())).is_ok());
    assert_eq!(studio.soon(), [""; 0]);
    assert_eq!(studio.soon().len(), 1);
    assert_eq!(studio.soon(), [""; 0]);
}

#[test]
fn keys_that_are_refused_stop_the_texts_and_show_on_the_page() {
    let mut studio = Studio::with_eve();
    let (class, _) = studio.booked(EVE, DAY);
    let refused = Written::Not(text_fault(FaultKind::SignIn, None));
    studio.phones.0.outcomes.borrow_mut().push_back(refused);
    assert!(studio.desk.act(ANA, &cancel(class.clone())).is_ok());
    assert_eq!(studio.soon(), [""; 0]);
    assert_eq!(studio.account().state, AccountState::NeedsSignIn);
    assert!(!studio.mine(EVE).offered && studio.mine(EVE).wanted);
}

#[test]
fn above_the_limit_only_emails_go() {
    let mut studio = Studio::with_eve();
    let (class, _) = studio.booked(EVE, DAY);
    studio.limits(studio.account().used_parts);
    studio.mail.sent.take();
    assert!(studio.desk.act(ANA, &cancel(class.clone())).is_ok());
    assert_eq!(studio.soon(), [""; 0]);
    assert_eq!(studio.mail.sent.borrow().len(), 1);
}

#[test]
fn a_guardian_gets_the_text_about_a_child() {
    let mut studio = Studio::with_eve();
    let class = studio.desk.class(DAY, 5);
    let book = BookForClient {
        session_id: class.clone(),
        person_id: id(GUS),
        ..BookForClient::example()
    };
    assert!(studio.desk.act(ANA, &book).is_ok());
    assert_eq!(studio.soon(), [""; 0]);
    assert!(studio.desk.act(ANA, &cancel(class.clone())).is_ok());
    let sent = studio.soon();
    assert_eq!(sent.len(), 1);
    assert!(
        sent[0].starts_with(EVES) && sent[0].contains("for Gus Hill"),
        "{sent:?}"
    );
}

#[test]
fn a_question_for_a_substitute_comes_by_text() {
    let mut studio = Studio::open();
    // Cy may give classes too, and wants to know at once.
    let office = &studio.desk.classes.office;
    office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         VALUES ('cnt_00000000030000000000000000', 'per_00000000030000000000000000', 'email', 'cy@example.com', 1);",
    );
    let cy = super::office::CY;
    office.give(ANA, cy, Role::Instructor, Some(1)).unwrap();
    assert!(studio.wants(cy, BOS).is_ok());
    assert_eq!(studio.soon().len(), 1);
    let class = studio.desk.class(DAY, 5);
    let ask = AskForSubstitute {
        studio_id: id(1),
        session_id: class,
        note: "I have a cold".into(),
    };
    assert!(studio.desk.act(ANA, &ask).is_ok());
    let sent = studio.soon();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].contains("Can you give this class?") && !sent[0].contains("cold"));
}

#[test]
fn a_number_of_two_people_is_one_phone() {
    let studio = Studio::open();
    assert!(studio.wants(FLO, FLOS).is_ok());
    assert!(studio.wants(EVE, FLOS).is_ok());
    let no = SetMyTexts {
        wanted: false,
        phone: None,
    };
    assert!(studio.desk.act(FLO, &no).is_ok());
    // What Flo chooses in her own account is about Flo alone.
    assert!(!studio.mine(FLO).wanted && studio.mine(EVE).wanted);
    assert!(!studio.mine(FLO).stopped);
}

#[test]
fn texts_that_are_down_keep_no_email_back_and_go_out_later() {
    let studio = Studio::open();
    assert!(studio.wants(EVE, EVES).is_ok());
    let down = || Written::Not(text_fault(FaultKind::Down, None));
    let mut outcomes = studio.phones.0.outcomes.borrow_mut();
    outcomes.extend([down(), down(), down()]);
    drop(outcomes);
    let class = studio.desk.class(DAY, 5);
    assert!(studio.desk.book(FLO, &class).is_ok());
    let office = &studio.desk.classes.office;
    let mut told = Vec::new();
    for minutes in 1..15 {
        let now = after(office.now, SignedDuration::from_mins(minutes));
        post_and_text(office, now, (&studio.mail, &studio.phones));
        told.push(stopped(office, now));
        if minutes == 2 {
            assert_eq!(studio.mail.sent.borrow().len(), 1);
        }
    }
    assert!(told.contains(&vec![Stopped::Texts]), "{told:?}");
    assert_eq!(told.last(), Some(&vec![]));
    let sent = studio.phones.0.sent.borrow();
    assert!(sent.iter().any(|text| text.to.as_str() == EVES), "{sent:?}");
}

#[test]
fn a_text_goes_beside_everything_else_and_holds_nothing_up() {
    let studio = Studio::open();
    assert!(studio.wants(EVE, EVES).is_ok());
    let class = studio.desk.class(DAY, 5);
    assert!(studio.desk.book(FLO, &class).is_ok());
    let later = after(studio.now(), SignedDuration::from_mins(2));
    let store = &studio.desk.classes.office.studio.store;
    for (lanes, wanted) in [(Lanes::Texts, "SendText"), (Lanes::Mail, "TellOfBookings")] {
        let mut kinds = Vec::new();
        let claim = &mut |repos: &dyn Repos| {
            let due = repos.effects().claim_due(later, later, 9, lanes)?;
            kinds = due.iter().map(|one| one.effect.kind()).collect();
            Ok(Ending::Keep)
        };
        store.change(claim).unwrap();
        kinds.dedup();
        assert_eq!(kinds, [wanted]);
    }
}
