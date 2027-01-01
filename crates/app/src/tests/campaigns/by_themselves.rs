//! Emails that send themselves: each goes once to whom it is for, in their language, and to nobody
//! else.

use std::collections::BTreeMap;

use openmind_contract::auto_emails::{
    AutoEmailInfo, AutoEmailReach, AutoEmails, AutoLetter, ChangeAutoEmail, CountAutoEmail,
    TurnAutoEmail,
};
use openmind_contract::consents::{PauseWeMissYou, SetWeMissYou};
use openmind_core::access::OwnWork;
use openmind_core::auto_email::{AutoOffer, Occasion};
use openmind_core::consent::Agreed;
use openmind_ports::database::SqlValue;

use super::*;
use crate::jobs::run_at_once;
use crate::marketing::auto_emails::ListAutoEmails;
use crate::pieces::Pieces;

mod letters;

const IDA: u8 = 9;
const JON: u8 = 10;
const KAI: u8 = 11;
const LEA: u8 = 12;
const MIA: u8 = 13;
const REVIEW: &str = "https://reviews.example/harbour";

/// Five more clients. None has said anything about news.
fn studio() -> Office {
    let office = scene();
    office.studio.script(
        r#"INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         SELECT 'per_' || printf('%010x', key + 9) || '0000000000000000', value, 'Fox', 'active', 0, 0
         FROM json_each('["Ida","Jon","Kai","Lea","Mia"]');
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         SELECT 'cnt_' || substr(person_id, 5), person_id, 'email', lower(given_name) || '@example.com', 1
         FROM people WHERE family_name = 'Fox';
         INSERT INTO products VALUES ('prd_00000000010000000000000000', 'mer_00000000010000000000000000', 'pack',
           '{"en":{"name":"One class"},"es":{"name":"Una clase"}}',
           '{"type":"pack","uses":1,"valid":{"starts":"purchase","lasts":{"type":"days","count":90}}}', 'none', NULL, NULL, 1, 1, NULL);
         INSERT INTO referral_offers VALUES ('mer_00000000010000000000000000', 1, 'percent', 1000, 1000, 1);"#,
    );
    office
}

const SESSION: &str = r"INSERT INTO sessions (session_id, studio_id, service_id, starts_at, ends_at,
    local_on, local_time, capacity, state, place, version)
  SELECT printf('ses_2%05d%020d', ?1, 500 - ?2), 'stu_00000000010000000000000000',
    'svc_00000000010000000000000000', unixepoch(day || 'T13:00:00Z') * 1000,
    unixepoch(day || 'T14:00:00Z') * 1000, day, '08:00', 10, 'open', 'studio', 1
  FROM (SELECT date(?3, (0 - ?2) || ' days') AS day)";
const BOOKING: &str = r"INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode, state,
    source, created_at, version)
  SELECT printf('bkg_2%05d%020d', ?1, 500 - ?2), printf('ses_2%05d%020d', ?1, 500 - ?2),
    'per_' || printf('%010x', ?1) || '0000000000000000', 'in_person', iif(?2 < 0, 'booked', 'attended'), 'client', 0, 1
  WHERE ?3 <> ''";
const PASS: &str = r"INSERT INTO entitlements
  SELECT printf('pas_2%05d%020d', ?1, 1), 'per_' || printf('%010x', ?1) || '0000000000000000',
    'prd_00000000010000000000000000', 'mer_00000000010000000000000000', 'courtesy', NULL, 4, 0,
    date(?3, '-60 days'), date(?3, ?2 || ' days'), 'active', 0";

fn gift() -> AutoOffer {
    AutoOffer::FreeClass { product_id: id(1) }
}

impl Office {
    fn puts(&self, sql: &'static str, person: u8, days: i64) {
        let today = self.now.to_string();
        let values: [SqlValue; 3] = [
            i64::from(person).into(),
            days.into(),
            today.as_str().get(..10).unwrap().into(),
        ];
        self.studio
            .store
            .0
            .transact(|tx| tx.run(sql, &values))
            .unwrap();
    }

    /// So many days ago. Below 0 it is still to come.
    fn came(&self, person: u8, ago: &[i64]) {
        for days in ago {
            self.puts(SESSION, person, *days);
            self.puts(BOOKING, person, *days);
        }
    }

    fn holds_a_pass(&self, person: u8, ends_in: i64) {
        self.puts(PASS, person, ends_in);
    }

    fn by_themselves(&self, occasion: Occasion) -> AutoEmailInfo {
        let all: AutoEmails = read(self.look::<ListAutoEmails>(BO));
        assert!(all.can_send);
        let mut items = all.items.into_iter();
        items.find(|item| item.occasion == occasion).unwrap()
    }

    fn turns(&self, person: u8, occasion: Occasion, is_on: bool) -> Outcome {
        let turn = TurnAutoEmail {
            studio_id: id(1),
            occasion,
            is_on,
            version: self.by_themselves(occasion).version,
        };
        self.act(person, &turn)
    }

    fn changes_letter(&self, occasion: Occasion, link: Option<&str>) -> Outcome {
        let now = self.by_themselves(occasion);
        let change = ChangeAutoEmail {
            studio_id: id(1),
            occasion,
            number: now.number,
            link: link.map(Into::into),
            letters: now.letters,
            pictures: now.pictures,
            offer: now.offer,
            version: now.version,
        };
        self.act(BO, &change)
    }

    fn offers_with(&self, occasion: Occasion, offer: Option<AutoOffer>) -> Outcome {
        let now = self.by_themselves(occasion);
        let change = ChangeAutoEmail {
            studio_id: id(1),
            occasion,
            number: now.number,
            link: None,
            letters: now.letters,
            pictures: now.pictures,
            offer,
            version: now.version,
        };
        self.act(BO, &change)
    }

    fn turns_all_on(&self) {
        assert!(self.changes_letter(Occasion::Review, Some(REVIEW)).is_ok());
        assert!(self.offers_with(Occasion::FreeClass, Some(gift())).is_ok());
        for occasion in Occasion::ALL {
            assert!(self.turns(ANA, occasion, true).is_ok(), "{occasion:?}");
        }
    }

    /// Looks who is due, as every morning. Each email that is turned on is a step of its own.
    fn looks(&self) {
        let left = "SELECT count(*) AS n FROM jobs
                    WHERE job = 'write_to_clients' AND cursor_json <> ''";
        for _ in Occasion::ALL {
            self.studio
                .script("UPDATE jobs SET next_at = 0 WHERE job = 'write_to_clients'");
            self.run_jobs();
            if self.studio.count(left) == 0 {
                return;
            }
        }
        panic!("there are more steps than emails");
    }

    fn writes_what_is_due(&self, mail: &Mailbox) {
        self.looks();
        self.post_in(0, mail);
    }

    fn a_day_later(&mut self) {
        let day = SignedDuration::from_hours(24);
        self.now = self.now.checked_add(day).unwrap();
    }

    fn waiting(&self) -> i64 {
        self.studio
            .count("SELECT count(*) AS n FROM auto_email_people WHERE state = 'queued'")
    }

    fn would_reach(&self, occasion: Occasion) -> (u32, u32) {
        let name = serde_json::to_string(&occasion).unwrap();
        let studio: Id<openmind_core::id::Studio> = id(1);
        let input = format!("studio_id={studio}&occasion={}", name.trim_matches('"'));
        let sent = Sent {
            input: Input::Pairs(&input),
            idempotency_key: None,
        };
        let reach: AutoEmailReach = read(self.ask::<CountAutoEmail>(BO, sent));
        (reach.people, reach.emails)
    }
}

/// To whom, and what stands above it.
fn arrived(mail: &Mailbox) -> Vec<(String, String)> {
    let sent = mail.marketing.borrow();
    let to = |message: &MarketingMessage| {
        let (name, _) = message.to.as_str().split_once('@').unwrap();
        (name.to_owned(), message.subject.clone())
    };
    sent.iter().map(to).collect()
}

fn pairs(all: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = all
        .iter()
        .map(|(to, subject)| ((*to).to_owned(), (*subject).to_owned()));
    owned.collect()
}

/// One look at so few people that it stops after each of them.
fn takes_a_step(office: &Office) {
    office
        .studio
        .script("UPDATE jobs SET next_at = 0 WHERE job = 'write_to_clients'");
    let actor = Actor::Job(OwnWork::TimedJobs);
    let pieces = Pieces::of(8);
    let ask = Ask {
        now: office.now,
        pieces: Some(&pieces),
        ..office.studio.ask(&actor)
    };
    run_at_once(&office.studio.store, &ask).unwrap();
}

#[test]
fn what_stops_after_each_client_goes_on_there_and_begins_anew_the_next_day() {
    let mut office = studio();
    office.all_agree();
    for client in [JON, KAI, LEA, MIA] {
        office.came(client, &[1]);
    }
    office.turns_all_on();
    let mut waiting = Vec::new();
    for _ in 0..40 {
        takes_a_step(&office);
        waiting.push(office.waiting());
    }
    waiting.dedup();
    assert!(waiting.len() > 2, "one after the other: {waiting:?}");
    let in_steps = office.waiting();
    office.looks();
    assert_eq!(office.waiting(), in_steps, "nobody was left out");

    // The day before stopped behind Jon. Ida comes before him, and is due the next day.
    takes_a_step(&office);
    office.a_day_later();
    office.came(IDA, &[1]);
    for _ in 0..40 {
        takes_a_step(&office);
    }
    assert!(office.waiting() > in_steps);
}

#[test]
fn each_goes_once_to_whom_it_is_for_and_to_nobody_else() {
    let mut office = studio();
    office.all_agree();
    office.agrees(JON, false);
    office.agrees(MIA, true);
    office.came(IDA, &[1]);
    // Jon said no, Gus will come again and Kai was never asked about news.
    office.came(JON, &[1]);
    office.came(GUS, &[25, -30]);
    office.came(KAI, &[50, 22]);
    office.holds_a_pass(HAL, 7);
    office.holds_a_pass(LEA, 20);
    office.holds_a_pass(JON, 20);
    office.came(MIA, &[40, 35, 30, 25, 20, 15, 10, 1]);
    office.turns_all_on();
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    let mut first = arrived(&mail);
    first.sort();
    let at_once = pairs(&[
        ("eve", "We would love to see you again"),
        ("hal", "Tu pase termina el martes 12 de enero"),
        ("ida", "Thank you for coming, Ida"),
        ("lea", "Your pass is good until Monday, January 25"),
        ("mia", "How do you like it here?"),
    ]);
    assert_eq!(first, at_once);
    for _ in 0..14 {
        office.writes_what_is_due(&mail);
        office.a_day_later();
    }
    let later = arrived(&mail).split_off(5);
    let wanted = pairs(&[
        ("mia", "Bring a friend"),
        ("lea", "Your pass ends on Monday, January 25"),
    ]);
    assert_eq!(later, wanted);
    assert!(mail.sent.borrow().is_empty());
    assert_eq!(office.by_themselves(Occasion::PassEndsLast).sent, 2);
}

#[test]
fn it_says_what_is_left_why_it_came_and_how_to_stop_it() {
    let office = studio();
    office.agrees(EVE, true);
    office.holds_a_pass(HAL, 7);
    office.turns_all_on();
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    let sent = mail.marketing.borrow();
    let to = |name: &str| {
        let mut sent = sent.iter();
        let found = sent.find(|one| one.to.as_str().starts_with(name));
        found.unwrap()
    };
    let (eve, hal) = (to("eve"), to("hal"));
    let stop = token(hal);
    let page = letters::page_of(&mail, "hal");
    let wanted = format!(
        "In English: https://studio.example/hello/{page}\n\nHola, Hal:\n\nUn recordatorio corto: en tu pase todavía tienes 4 visitas, y su último día es el martes 12 de enero.\n\nSi no puedes venir antes, habla con nosotros.\n\nReservar una clase: https://studio.example/\n\n--\nX\n1 Pier Road\nNewport RI 02840\nUS\n\nRecibes este correo porque eres cliente de Harbour Yoga.\nDejar de recibir estos correos, y también novedades y ofertas: https://studio.example/stop/{stop}\n"
    );
    assert_eq!(hal.text, wanted);
    let stop = token(eve);
    let end = format!(
        "You get this email because you agreed to news and offers from Harbour Yoga.\nNo more emails like this one: https://studio.example/pause/{stop}\nStop these emails: https://studio.example/stop/{stop}\n"
    );
    assert!(eve.text.ends_with(&end), "{}", eve.text);
}

#[test]
fn nothing_goes_out_at_night_nor_once_it_is_not_true_any_more() {
    let mut office = studio();
    office.agrees(EVE, true);
    office.came(IDA, &[1]);
    office.turns_all_on();
    // It is 23:00 at the studio.
    office.now += SignedDuration::from_hours(14);
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    assert_eq!(office.waiting(), 2);
    assert_eq!(arrived(&mail).len(), 0);
    office.came(EVE, &[-3]);
    office.post_in(9 * 60 + 59, &mail);
    assert_eq!(arrived(&mail).len(), 0);
    office.post_in(10 * 60, &mail);
    assert_eq!(reached(&mail), ["ida@example.com"]);
    // It was never meant, so it can still go out one day.
    let had = "SELECT count(*) AS n FROM auto_email_people WHERE occasion = 'stayed_away'";
    assert_eq!(office.studio.count(had), 0);
}

#[test]
fn what_was_turned_off_or_changed_does_not_go_out() {
    let office = studio();
    office.came(IDA, &[1]);
    office.turns_all_on();
    office.looks();
    assert_eq!(office.waiting(), 1);
    assert!(office.changes_letter(Occasion::FirstVisit, None).is_ok());
    assert!(!office.by_themselves(Occasion::FirstVisit).is_on);
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    assert_eq!(arrived(&mail).len(), 0);
    assert!(office.turns(ANA, Occasion::FirstVisit, true).is_ok());
    office.writes_what_is_due(&mail);
    assert_eq!(arrived(&mail).len(), 1);
}

#[test]
fn an_email_that_did_not_get_through_is_tried_again() {
    let office = studio();
    office.came(IDA, &[1]);
    office.turns_all_on();
    let mail = Mailbox::default();
    let down = Written::Not(fault(FaultKind::Down));
    mail.outcomes.borrow_mut().push_back(down);
    office.writes_what_is_due(&mail);
    assert_eq!(arrived(&mail).len(), 0);
    office.writes_what_is_due(&mail);
    office.post_in(30, &mail);
    office.post_in(60, &mail);
    assert_eq!(arrived(&mail).len(), 1);
}

#[test]
fn a_service_that_would_send_it_twice_gets_it_once() {
    for outcome in [
        Written::Maybe(fault(FaultKind::Down)),
        Written::Not(fault(FaultKind::Down)),
    ] {
        let office = studio();
        office.came(IDA, &[1]);
        office.turns_all_on();
        let mail = Mailbox::default();
        mail.forgets.set(true);
        mail.outcomes.borrow_mut().push_back(outcome);
        office.writes_what_is_due(&mail);
        for later in [5, 30, 60] {
            office.post_in(later, &mail);
        }
        office.writes_what_is_due(&mail);
        assert_eq!(arrived(&mail).len(), 1);
    }
}

/// Each of them is work of its own. While the service is down, not all may be lost.
#[test]
fn a_service_that_is_down_costs_one_of_them_each_time_and_waits_longer_and_longer() {
    let office = studio();
    for person in [IDA, JON, KAI, LEA] {
        office.came(person, &[1]);
    }
    office.turns_all_on();
    let mail = Mailbox::default();
    mail.forgets.set(true);
    let lost = || Written::Maybe(fault(FaultKind::Down));
    mail.outcomes.borrow_mut().extend([lost(), lost()]);
    office.writes_what_is_due(&mail);
    for (minutes, handed_over) in [(5, 1), (6, 2), (16, 2), (17, 4)] {
        office.post_in(minutes, &mail);
        assert_eq!(arrived(&mail).len(), handed_over, "{minutes}");
    }
    let sent = "SELECT count(*) AS n FROM auto_email_people WHERE state = 'sent'";
    assert_eq!(office.studio.count(sent), 2);
}

#[test]
fn three_refused_in_a_row_hold_up_the_others_that_send_themselves() {
    let office = studio();
    for person in [IDA, JON, KAI, LEA] {
        office.came(person, &[1]);
    }
    office.turns_all_on();
    let mail = Mailbox::default();
    let refused = || Written::Not(fault(FaultKind::Refused));
    mail.outcomes
        .borrow_mut()
        .extend([refused(), refused(), refused()]);
    office.writes_what_is_due(&mail);
    office.post_in(5, &mail);
    assert_eq!(arrived(&mail).len(), 0);
    office.post_in(6, &mail);
    assert_eq!(arrived(&mail).len(), 1);
}

/// The evening class of yesterday is over, and nobody was checked in yet.
#[test]
fn nobody_is_thanked_for_a_visit_until_it_is_sure_that_they_came() {
    let mut office = studio();
    office.came(IDA, &[1]);
    office.came(LEA, &[1]);
    office.studio.script(
        "UPDATE sessions SET ends_at = ends_at + 36000000 WHERE local_on = '2027-01-04';
         UPDATE bookings SET state = 'booked' WHERE created_at = 0 AND session_id LIKE 'ses_2%';",
    );
    office.turns_all_on();
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    assert_eq!(arrived(&mail).len(), 0);
    office.studio.script(
        "UPDATE bookings SET state = 'attended' WHERE person_id = 'per_000000000c0000000000000000'",
    );
    office.a_day_later();
    office.writes_what_is_due(&mail);
    assert_eq!(reached(&mail), ["lea@example.com"]);
}

#[test]
fn a_no_counts_for_everyone_who_shares_the_address_and_did_not_say_yes() {
    let office = studio();
    office.agrees(JON, false);
    office.studio.script(
        "UPDATE contact_points SET value = 'jon@example.com'
         WHERE value IN ('kai@example.com', 'lea@example.com')",
    );
    office.agrees(LEA, true);
    office.came(KAI, &[1]);
    office.came(LEA, &[1]);
    office.turns_all_on();
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    let to = "SELECT count(*) AS n FROM auto_email_people
       WHERE person_id = 'per_000000000c0000000000000000' AND state = 'sent'";
    assert_eq!(arrived(&mail).len(), 1);
    assert_eq!(office.studio.count(to), 1);
}

#[test]
fn what_was_held_up_until_night_waits_for_the_morning() {
    let mut office = studio();
    office.came(IDA, &[1]);
    office.came(LEA, &[1]);
    office.turns_all_on();
    office.looks();
    let mail = Mailbox::default();
    let down = Written::Not(fault(FaultKind::Down));
    mail.outcomes.borrow_mut().push_back(down);
    // At 18:59 one can't get through, and the other has not had its turn at 19:01.
    office.post_in(9 * 60 + 59, &mail);
    assert_eq!(arrived(&mail).len(), 0);
    office.post_in(10 * 60 + 1, &mail);
    office.post_in(23 * 60, &mail);
    assert_eq!(arrived(&mail).len(), 0);
    office.a_day_later();
    office.writes_what_is_due(&mail);
    office.post_in(1, &mail);
    let mut to = reached(&mail);
    to.sort();
    assert_eq!(to, ["ida@example.com", "lea@example.com"]);
}

#[test]
fn a_studio_that_closed_writes_to_nobody() {
    let office = studio();
    office.came(IDA, &[1]);
    office.turns_all_on();
    office.looks();
    office.studio.script(
        "UPDATE studios SET state = 'closed' WHERE studio_id = 'stu_00000000010000000000000000'",
    );
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    office.writes_what_is_due(&mail);
    assert_eq!(arrived(&mail).len(), 0);
    let again = office.turns(ANA, Occasion::FirstVisit, true);
    assert_eq!(code(again), ProblemCode::WrongMoment);
}

#[test]
fn whoever_came_before_the_move_is_not_thanked_for_a_first_visit() {
    let office = studio();
    office.came(IDA, &[1]);
    office.studio.script(
        "INSERT INTO imports (import_id, merchant_id, studio_id, source, future_uses, state, round, started_by, started_at)
         VALUES ('imp_00000000010000000000000000', 'mer_00000000010000000000000000', 'stu_00000000010000000000000000',
           'csv', 'not_yet', 'moved', 1, 'per_00000000010000000000000000', 0);
         INSERT INTO import_rows (import_id, part, outside_id, record_json, record_hash, troubles_json, verdict, sort, round, our_id)
         VALUES ('imp_00000000010000000000000000', 'people', '7', '{}', '', '[]', 'same', '', 1, 'per_00000000090000000000000000');",
    );
    office.turns_all_on();
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    assert_eq!(arrived(&mail).len(), 0);
}

#[test]
fn an_address_that_does_not_work_gets_nothing() {
    let office = studio();
    office.came(IDA, &[1]);
    office.turns_all_on();
    assert_eq!(office.would_reach(Occasion::FirstVisit), (2, 2));
    let gone = MailNews::CameBack(told_of(&office, "ida@example.com", 0));
    hears(&office, &gone);
    assert_eq!(office.would_reach(Occasion::FirstVisit), (2, 1));
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    assert_eq!(arrived(&mail).len(), 0);
}

#[test]
fn one_tap_ends_only_the_emails_that_ask_someone_back() {
    let office = studio();
    office.agrees(EVE, true);
    office.turns_all_on();
    let mail = Mailbox::default();
    office.looks();
    let away = SetWeMissYou { is_wanted: false };
    assert!(office.act(EVE, &away).is_ok());
    office.post_in(0, &mail);
    assert_eq!(arrived(&mail).len(), 0);
    let again = SetWeMissYou { is_wanted: true };
    assert!(office.act(EVE, &again).is_ok());
    office.writes_what_is_due(&mail);
    let link = PauseWeMissYou {
        token: token(&mail.marketing.borrow()[0]),
    };
    let sent = Sent {
        input: Input::Json(&serde_json::to_string(&link).unwrap()),
        idempotency_key: Some("tapped-in-the-email"),
    };
    let ask = office.studio.ask(&Actor::Visitor);
    assert!(execute::<PauseWeMissYou>(&office.studio.store, &ask, sent).is_ok());
    let eve = office.consents(EVE);
    assert_eq!(eve.no_we_miss_you, Some(true));
    assert_eq!(eve.marketing_email, ConsentState::Granted);
}

#[test]
fn what_happened_before_the_studio_moved_here_is_no_reason_to_write() {
    let office = studio();
    office.all_agree();
    office.came(IDA, &[1]);
    office.turns_all_on();
    office
        .studio
        .script("UPDATE merchants SET live_from_at = unixepoch('2027-01-05T06:00:00Z') * 1000");
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    assert_eq!(arrived(&mail).len(), 0);
}

/// The classes run on Openmind, and who comes to a workshop is still written down elsewhere.
#[test]
fn nobody_is_written_to_while_the_old_system_still_keeps_a_part() {
    let office = studio();
    office.all_agree();
    office.came(IDA, &[1]);
    office.turns_all_on();
    let line = "INSERT INTO merchant_lines (merchant_id, line, live_from_at)
         VALUES ('mer_00000000010000000000000000', 'workshops', NULL)";
    office.studio.script(line);
    let mail = Mailbox::default();
    office.writes_what_is_due(&mail);
    assert_eq!(arrived(&mail).len(), 0);
    let turned = office.turns(ANA, Occasion::StayedAway, true);
    assert_eq!(code(turned), ProblemCode::NotLive);
    // What happened before the last part moved here is no reason either.
    office.studio.script(
        "UPDATE merchant_lines SET live_from_at = unixepoch('2027-01-05T06:00:00Z') * 1000",
    );
    office.writes_what_is_due(&mail);
    assert_eq!(arrived(&mail).len(), 0);
    office.studio.script("DELETE FROM merchant_lines");
    office.writes_what_is_due(&mail);
    assert_ne!(arrived(&mail).len(), 0);
}

#[test]
fn a_tap_in_an_old_email_counts_for_the_record_that_it_went_into() {
    let office = studio();
    office.studio.script(
        "UPDATE people SET state = 'merged', merged_into = 'per_000000000a0000000000000000'
         WHERE given_name = 'Ida'",
    );
    let ask = office.studio.ask(&Actor::Visitor);
    let reader = Agreed::unless_refused(id(IDA), None).unwrap();
    let link = PauseWeMissYou {
        token: reader.stop_token(&ask.secrets.root),
    };
    let sent = Sent {
        input: Input::Json(&serde_json::to_string(&link).unwrap()),
        idempotency_key: Some("tapped-in-an-old-email"),
    };
    assert!(execute::<PauseWeMissYou>(&office.studio.store, &ask, sent).is_ok());
    assert_eq!(office.consents(JON).no_we_miss_you, Some(true));
}

#[test]
fn only_who_approves_turns_one_on_and_only_when_it_can_go_out() {
    let office = studio();
    let first = Occasion::FirstVisit;
    assert_eq!(code(office.turns(BO, first, true)), ProblemCode::NotAllowed);
    assert_eq!(
        code(office.turns(CY, first, false)),
        ProblemCode::NotAllowed
    );
    let review = office.turns(ANA, Occasion::Review, true);
    assert_eq!(wrong_fields(review), ["link"]);
    let free = office.turns(ANA, Occasion::FreeClass, true);
    assert_eq!(wrong_fields(free), ["offer"]);
    office.studio.script("DELETE FROM referral_offers");
    let friend = office.turns(ANA, Occasion::BringFriend, true);
    assert_eq!(wrong_fields(friend), ["occasion"]);
    office.studio.script("DELETE FROM locations");
    let nowhere = office.turns(ANA, first, true);
    assert_eq!(code(nowhere), ProblemCode::NoPostalAddress);
    office
        .studio
        .script("UPDATE merchants SET state = 'setup', live_from_at = NULL");
    assert!(office.turns(ANA, first, true).is_err());
    assert!(!office.by_themselves(first).is_on);
}

#[test]
fn an_email_promises_only_what_is_known() {
    let office = studio();
    let letter = AutoLetter {
        subject: "Until {last_day}".into(),
        text: "Hi {name}".into(),
        button: "Book".into(),
        answers: Vec::new(),
    };
    let change = |occasion, number| ChangeAutoEmail {
        studio_id: id(1),
        occasion,
        number,
        link: None,
        letters: BTreeMap::from([("en".to_owned(), letter.clone())]),
        pictures: Vec::new(),
        offer: None,
        version: 0,
    };
    let first = office.act(BO, &change(Occasion::FirstVisit, 90));
    assert_eq!(wrong_fields(first), ["number", "letters.subject"]);
    let pass = office.act(BO, &change(Occasion::PassEndsSoon, 90));
    assert!(pass.is_ok());
    let old = office.act(BO, &change(Occasion::PassEndsSoon, 80));
    assert_eq!(code(old), ProblemCode::ChangedMeanwhile);
}

fn wrong_fields(outcome: Outcome) -> Vec<String> {
    wrong(outcome).into_iter().map(|(field, _)| field).collect()
}
