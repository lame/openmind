//! Who is in the list of a studio at Mailchimp, and who left it.

use openmind_contract::consents::SetPersonConsents;
use openmind_contract::erasing::ErasePerson;
use openmind_contract::linked::ConnectWithKey;
use openmind_core::consent::{ConsentState, Evidence};
use openmind_core::id::Person;
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_core::variable::Values;

use super::super::office::wrong;
use super::*;

const EVE: u8 = 41;
const FLO: u8 = 42;

fn with_eve() -> Rig {
    let rig = Rig::open();
    rig.comes(EVE, "eve@example.com");
    rig.says(EVE, true);
    rig.connects(MAILCHIMP);
    rig.works();
    assert_eq!(rig.mailchimp.on(MINE), ["eve@example.com"]);
    rig
}

impl Rig {
    fn answer(&self, person: u8) -> Option<(ConsentState, Evidence)> {
        let mut found = None;
        let store = &self.classes.office.studio.store;
        let look = store.look(&mut |repos| {
            found = repos.consents().marketing_email(&id::<Person>(person))?;
            Ok(())
        });
        look.unwrap();
        found.map(|consent| (consent.state, consent.evidence))
    }

    fn pastes(&self, key: &str) -> Outcome {
        self.act(&ConnectWithKey {
            app: MAILCHIMP,
            key: Token(Secret::new(key.to_owned())),
        })
    }

    fn an_hour_later(&self) {
        self.clock.pass(SignedDuration::from_hours(1));
        self.works();
    }
}

#[test]
fn only_who_said_yes_goes_there() {
    let rig = with_eve();
    rig.comes(FLO, "flo@example.com");
    rig.comes(43, "gus@example.com");
    rig.says(43, false);
    rig.works_later();
    assert_eq!(rig.mailchimp.list(MINE).len(), 1);
    let eve = rig.mailchimp.list(MINE).remove(0);
    assert_eq!(eve.name, ("Eve".to_owned(), "Ash".to_owned()));
    assert_eq!(eve.language, "en");
}

#[test]
fn who_says_no_here_leaves_the_list() {
    let rig = with_eve();
    rig.says(EVE, false);
    rig.works_later();
    assert_eq!(rig.mailchimp.list(MINE)[0].status, "unsubscribed");
    // Whom we took out may come back by us.
    rig.says(EVE, true);
    rig.works_later();
    assert_eq!(rig.mailchimp.on(MINE), ["eve@example.com"]);
}

#[test]
fn who_leaves_there_has_left_here_too() {
    let rig = with_eve();
    // Two people read the same mailbox.
    rig.comes(FLO, "eve@example.com");
    rig.says(FLO, true);
    rig.clock.pass(SignedDuration::from_mins(30));
    rig.mailchimp.leaves(MINE, "eve@example.com");
    rig.an_hour_later();
    let no = Some((ConsentState::Refused, Evidence::UnsubscribeLink));
    assert_eq!((rig.answer(EVE), rig.answer(FLO)), (no, no));
    assert_eq!(rig.how(MAILCHIMP), (LinkState::Working, None));
}

/// Mailchimp lets nobody else undo what a person did there. So it stays a no there, and the page
/// says that something was not taken.
#[test]
fn a_yes_after_leaving_there_is_kept_here() {
    let rig = with_eve();
    rig.clock.pass(SignedDuration::from_mins(30));
    rig.mailchimp.leaves(MINE, "eve@example.com");
    rig.an_hour_later();
    rig.says(EVE, true);
    for _ in 0..3 {
        rig.an_hour_later();
        let yes = Some((ConsentState::Granted, Evidence::Settings));
        assert_eq!(rig.answer(EVE), yes);
        assert_eq!(rig.mailchimp.on(MINE).len(), 0);
        let refused = (LinkState::Working, Some(LinkTrouble::Refused));
        assert_eq!(rig.how(MAILCHIMP), refused);
    }
}

#[test]
fn a_no_there_comes_before_anything_is_sent() {
    let rig = with_eve();
    rig.clock.pass(SignedDuration::from_mins(10));
    rig.mailchimp.leaves(MINE, "eve@example.com");
    // Long before the next look at the list. Something else has to go there first.
    rig.comes(FLO, "flo@example.com");
    rig.says(FLO, true);
    rig.works_later();
    assert_eq!(rig.answer(EVE).unwrap().0, ConsentState::Refused);
    assert_eq!(rig.mailchimp.on(MINE), ["flo@example.com"]);
}

#[test]
fn a_no_here_counts_for_who_was_on_the_list_before() {
    let rig = Rig::open();
    for (person, address) in [(EVE, "eve@example.com"), (FLO, "flo@example.com")] {
        rig.mailchimp.joins(MINE, address);
        rig.comes(person, address);
    }
    rig.mailchimp.joins(MINE, "stranger@example.com");
    rig.clock.pass(SignedDuration::from_hours(1));
    rig.says(EVE, false);
    rig.connects(MAILCHIMP);
    rig.works();
    let on = ["flo@example.com", "stranger@example.com"];
    assert_eq!(rig.mailchimp.on(MINE), on);
    // A yes that is only there stays there, and a stranger is not written down here.
    assert_eq!(rig.answer(FLO), None);
    let known = "SELECT count(*) AS n FROM audience_links WHERE address <> 'eve@example.com'";
    assert_eq!(rig.classes.office.studio.count(known), 0);
}

#[test]
fn who_joined_again_there_after_a_no_here_stays_on_the_list() {
    let rig = Rig::open();
    rig.comes(EVE, "eve@example.com");
    rig.says(EVE, false);
    rig.clock.pass(SignedDuration::from_hours(1));
    rig.mailchimp.joins(MINE, "eve@example.com");
    rig.connects(MAILCHIMP);
    rig.works();
    assert_eq!(rig.mailchimp.on(MINE), ["eve@example.com"]);
    assert_eq!(rig.answer(EVE).unwrap().0, ConsentState::Refused);
}

#[test]
fn an_address_that_changed_goes_and_the_new_one_comes() {
    let rig = with_eve();
    let studio = &rig.classes.office.studio;
    studio.script(
        "UPDATE contact_points SET value = 'new@example.com' WHERE value = 'eve@example.com'",
    );
    rig.works_later();
    assert_eq!(rig.mailchimp.on(MINE), ["new@example.com"]);
    let old = rig.mailchimp.list(MINE).remove(0);
    assert_eq!(
        (old.address.as_str(), old.status.as_str()),
        ("eve@example.com", "archived")
    );
    let kept = "SELECT count(*) AS n FROM audience_links WHERE address = 'eve@example.com'";
    assert_eq!(studio.count(kept), 0);
}

#[test]
fn only_a_live_company_sends_anyone() {
    let rig = Rig::open();
    let studio = &rig.classes.office.studio;
    studio.script("UPDATE merchants SET state = 'setup', live_from_at = NULL");
    rig.comes(EVE, "eve@example.com");
    rig.says(EVE, true);
    rig.connects(MAILCHIMP);
    rig.works();
    assert_eq!(rig.how(MAILCHIMP), (LinkState::Working, None));
    assert_eq!(rig.mailchimp.list(MINE).len(), 0);
    studio.script("UPDATE merchants SET state = 'live', live_from_at = 1");
    rig.works_later();
    assert_eq!(rig.mailchimp.on(MINE), ["eve@example.com"]);
    // During a pause nobody is taken out.
    studio.script("UPDATE merchants SET state = 'paused'");
    let asked = rig.mailchimp.asked();
    rig.an_hour_later();
    assert_eq!(rig.mailchimp.asked(), asked);
}

#[test]
fn an_address_that_is_refused_holds_up_none() {
    let rig = with_eve();
    rig.comes(FLO, "a@refused.example");
    rig.says(FLO, true);
    rig.comes(43, "gus@example.com");
    rig.says(43, true);
    rig.works_later();
    assert_eq!(
        rig.mailchimp.on(MINE),
        ["eve@example.com", "gus@example.com"]
    );
    let refused = (LinkState::Working, Some(LinkTrouble::Refused));
    assert_eq!(rig.how(MAILCHIMP), refused);
}

#[test]
fn many_people_go_there_a_few_at_a_time() {
    let rig = Rig::open();
    for person in 40..=110 {
        rig.comes(person, &format!("client{person}@example.com"));
        rig.says(person, true);
    }
    rig.connects(MAILCHIMP);
    rig.works();
    assert_eq!(rig.mailchimp.on(MINE).len(), 71);
}

/// More than fit in one answer of Mailchimp.
#[test]
fn a_long_list_is_read_to_its_end() {
    let rig = with_eve();
    rig.clock.pass(SignedDuration::from_mins(30));
    for number in 0..600 {
        let address = format!("a{number:03}@example.com");
        rig.mailchimp.joins(MINE, &address);
        rig.mailchimp.leaves(MINE, &address);
    }
    rig.mailchimp.leaves(MINE, "eve@example.com");
    rig.an_hour_later();
    assert_eq!(rig.answer(EVE).unwrap().0, ConsentState::Refused);
}

impl Rig {
    fn half_an_hour(&self) {
        self.clock.pass(SignedDuration::from_mins(30));
    }

    fn state_of(&self, state: ConsentState, person: u8) -> bool {
        self.answer(person).is_some_and(|(is, _)| is == state)
    }

    fn writes(&self, sql: &'static str, values: [&str; 2]) {
        let done: Result<_, DbFault> = self.classes.office.studio.store.0.transact(|tx| {
            tx.run(sql, &values.map(Into::into))?;
            Ok(())
        });
        done.unwrap();
    }

    fn moves(&self, from: &str, to: &str) {
        let sql = "UPDATE contact_points SET value = ?2 WHERE value = ?1";
        self.writes(sql, [from, to]);
    }

    fn goes(&self, person: u8) {
        let sql = "UPDATE people SET state = ?2 WHERE person_id = ?1";
        self.writes(sql, [id::<Person>(person).as_str(), "archived"]);
    }

    fn staff_notes(&self, person: u8, yes: bool) -> Outcome {
        self.act(&SetPersonConsents {
            person_id: id(person),
            marketing_email: yes,
        })
    }
}

/// They came to the list by themselves and never said anything here. Their first word here is no.
#[test]
fn a_first_no_here_reaches_who_was_never_sent_there() {
    let rig = Rig::open();
    rig.mailchimp.joins(MINE, "flo@example.com");
    rig.comes(FLO, "flo@example.com");
    rig.connects(MAILCHIMP);
    rig.works();
    rig.an_hour_later();
    assert_eq!(rig.mailchimp.on(MINE), ["flo@example.com"]);
    rig.says(FLO, false);
    rig.works_later();
    assert_eq!(rig.mailchimp.on(MINE).len(), 0);
}

#[test]
fn a_no_here_counts_again_after_they_joined_there_once_more() {
    let rig = with_eve();
    rig.half_an_hour();
    rig.mailchimp.leaves(MINE, "eve@example.com");
    rig.an_hour_later();
    rig.half_an_hour();
    rig.mailchimp.joins(MINE, "eve@example.com");
    rig.an_hour_later();
    assert_eq!(rig.mailchimp.on(MINE), ["eve@example.com"]);
    rig.says(EVE, false);
    rig.works_later();
    assert_eq!(rig.mailchimp.on(MINE).len(), 0);
}

#[test]
fn a_no_there_goes_with_the_person_to_their_new_address() {
    let rig = with_eve();
    rig.half_an_hour();
    rig.mailchimp.leaves(MINE, "eve@example.com");
    rig.moves("eve@example.com", "new@example.com");
    rig.works_later();
    assert!(rig.state_of(ConsentState::Refused, EVE));
    assert_eq!(rig.mailchimp.on(MINE).len(), 0);
}

#[test]
fn a_no_there_counts_for_who_never_answered_here() {
    let rig = Rig::open();
    rig.comes(EVE, "eve@example.com");
    rig.mailchimp.joins(MINE, "eve@example.com");
    rig.mailchimp.leaves(MINE, "eve@example.com");
    rig.half_an_hour();
    rig.connects(MAILCHIMP);
    rig.works();
    assert!(rig.state_of(ConsentState::Refused, EVE));
    // It is their own no, so nobody else may turn it round.
    assert!(rig.staff_notes(EVE, true).is_err());
}

/// They left long before anyone here knew them, so no round tells of it. The answer to the first
/// write does.
#[test]
fn who_left_before_they_were_known_here_does_not_come_back_by_staff() {
    let rig = with_eve();
    for address in ["flo@example.com", "gus@example.com"] {
        rig.mailchimp.joins(MINE, address);
        rig.mailchimp.leaves(MINE, address);
    }
    rig.an_hour_later();
    rig.an_hour_later();
    rig.comes(FLO, "flo@example.com");
    rig.staff_notes(FLO, true).unwrap();
    rig.comes(43, "gus@example.com");
    rig.says(43, true);
    rig.works_later();
    assert!(rig.state_of(ConsentState::Refused, FLO));
    // A later yes of their own counts, but Mailchimp takes it only by its own form.
    assert!(rig.state_of(ConsentState::Granted, 43));
    assert_eq!(rig.mailchimp.on(MINE), ["eve@example.com"]);
    rig.works_later();
    let refused = (LinkState::Working, Some(LinkTrouble::Refused));
    assert_eq!(rig.how(MAILCHIMP), refused);
    assert_eq!(rig.mailchimp.on(MINE), ["eve@example.com"]);
}

#[test]
fn a_no_there_is_heard_before_another_account_is_connected() {
    let rig = with_eve();
    rig.half_an_hour();
    rig.mailchimp.leaves(MINE, "eve@example.com");
    let connection_id = rig.state(MAILCHIMP).unwrap().connection_id;
    rig.mailchimp.is_down(true);
    rig.act(&DisconnectApp { connection_id }).unwrap();
    rig.works();
    rig.mailchimp.is_down(false);
    rig.connects_as(MAILCHIMP, OTHER, None).unwrap();
    for _ in 0..4 {
        rig.works_later();
    }
    assert!(rig.state_of(ConsentState::Refused, EVE));
    assert_eq!(rig.mailchimp.on(OTHER).len(), 0);
    assert_eq!(rig.how(MAILCHIMP), (LinkState::Working, None));
    // The other account gets who comes from now on.
    rig.comes(FLO, "flo@example.com");
    rig.says(FLO, true);
    rig.works_later();
    assert_eq!(rig.mailchimp.on(OTHER), ["flo@example.com"]);
}

#[test]
fn one_who_cannot_be_taken_out_holds_up_no_other_no() {
    let rig = with_eve();
    rig.comes(FLO, "flo@example.com");
    rig.says(FLO, true);
    rig.comes(43, "gus@example.com");
    rig.says(43, true);
    rig.works_later();
    rig.mailchimp.keeps("eve@example.com");
    rig.mailchimp.keeps("flo@example.com");
    rig.says(EVE, false);
    rig.goes(FLO);
    rig.says(43, false);
    rig.works_later();
    let on = ["eve@example.com", "flo@example.com"];
    assert_eq!(rig.mailchimp.on(MINE), on);
    let refused = (LinkState::Working, Some(LinkTrouble::Refused));
    assert_eq!(rig.how(MAILCHIMP), refused);
}

/// Flo said no after Eve said yes, and they read the same mailbox.
#[test]
fn an_older_yes_does_not_undo_a_no_when_that_person_goes() {
    let rig = with_eve();
    rig.half_an_hour();
    rig.comes(FLO, "eve@example.com");
    rig.says(FLO, false);
    rig.works_later();
    assert_eq!(rig.mailchimp.on(MINE).len(), 0);
    rig.goes(FLO);
    for _ in 0..3 {
        rig.works_later();
    }
    assert_eq!(rig.mailchimp.on(MINE).len(), 0);
    // It was we who took the address out, so it is no word of Eve's.
    rig.an_hour_later();
    assert!(rig.state_of(ConsentState::Granted, EVE));
    assert_eq!(rig.how(MAILCHIMP), (LinkState::Working, None));
}

#[test]
fn a_lost_answer_does_not_make_a_no_look_old() {
    let rig = with_eve();
    rig.comes(FLO, "flo@example.com");
    rig.says(FLO, true);
    rig.clock.pass(SignedDuration::from_mins(5));
    // The two reads arrive, and the look whether Flo is there. What puts Flo there arrives twice, and its answer never.
    let lost = [
        Mishap::None,
        Mishap::None,
        Mishap::None,
        Mishap::LoseAnswer,
        Mishap::LoseAnswer,
    ];
    rig.mailchimp.meets(&lost);
    rig.works();
    assert_eq!(rig.mailchimp.on(MINE).len(), 2);
    rig.says(FLO, false);
    rig.an_hour_later();
    assert_eq!(rig.mailchimp.on(MINE), ["eve@example.com"]);
}

/// To put someone away is no word of theirs.
#[test]
fn who_was_put_away_there_comes_back_when_they_are_new_here() {
    let rig = with_eve();
    rig.mailchimp.joins(MINE, "flo@example.com");
    rig.mailchimp.puts_away(MINE, "flo@example.com");
    rig.mailchimp.puts_away(MINE, "eve@example.com");
    rig.comes(FLO, "flo@example.com");
    rig.says(FLO, true);
    rig.works_later();
    rig.works_later();
    // Eve was there already, so the studio had its reasons.
    assert_eq!(rig.mailchimp.on(MINE), ["flo@example.com"]);
    assert!(rig.state_of(ConsentState::Granted, EVE));
}

#[test]
fn a_word_of_a_newer_program_on_whose_app_it_is_stays() {
    let rig = with_eve();
    let studio = &rig.classes.office.studio;
    studio.script("UPDATE connections SET via = 'broker'");
    rig.an_hour_later();
    let kept = "SELECT count(*) AS n FROM connections WHERE via = 'broker'";
    assert_eq!(studio.count(kept), 1);
}

#[test]
fn a_list_that_is_gone_stops_the_connection() {
    let rig = with_eve();
    rig.mailchimp.deletes_list(MINE);
    rig.an_hour_later();
    let paused = (LinkState::Paused, Some(LinkTrouble::PlaceGone));
    assert_eq!(rig.how(MAILCHIMP), paused);
}

#[test]
fn a_pasted_key_is_enough() {
    let mut rig = Rig::open();
    rig.classes.office.studio.secrets.variables = Values::default();
    rig.comes(EVE, "eve@example.com");
    rig.says(EVE, true);
    let key = rig.mailchimp.makes_key(MINE);
    let answer = body(rig.pastes(&format!(" {key}\n"))).unwrap();
    assert!(!answer.contains(&key));
    rig.works();
    assert_eq!(rig.mailchimp.on(MINE), ["eve@example.com"]);
    let by_key = "SELECT count(*) AS n FROM connections WHERE via = 'key'
      AND credentials_sealed NOT LIKE '%us19%'";
    assert_eq!(rig.classes.office.studio.count(by_key), 1);
}

#[test]
fn a_key_that_opens_nothing_connects_nothing() {
    let rig = Rig::open();
    let asked = rig.mailchimp.asked();
    // Only a real data center is asked, whatever a key says.
    for key in ["", "nothing", "0123-us19.example.com/", "0123-evil"] {
        let fields = wrong(rig.pastes(key));
        assert_eq!(fields[0].0, "key", "{key}");
    }
    assert_eq!(rig.mailchimp.asked(), asked);
    assert_eq!(wrong(rig.pastes("0123-us19"))[0].0, "key");
    assert_eq!(rig.state(MAILCHIMP), None);
    let google = ConnectWithKey {
        app: CALENDAR,
        key: Token(Secret::new("0123-us19".to_owned())),
    };
    assert_eq!(wrong(rig.act(&google))[0].0, "app");
}

/// Both ways lead to the same account, so nothing is sent twice.
#[test]
fn a_key_renews_what_a_visit_connected() {
    let rig = with_eve();
    let before = rig.state(MAILCHIMP).unwrap().connection_id;
    rig.mailchimp.takes_back();
    rig.an_hour_later();
    let out = (LinkState::NeedsSignIn, Some(LinkTrouble::SignedOut));
    assert_eq!(rig.how(MAILCHIMP), out);
    let key = rig.mailchimp.makes_key(MINE);
    rig.pastes(&key).unwrap();
    rig.works();
    assert_eq!(rig.how(MAILCHIMP), (LinkState::Working, None));
    assert_eq!(rig.state(MAILCHIMP).unwrap().connection_id, before);
}

#[test]
fn both_apps_work_beside_each_other() {
    let rig = with_eve();
    rig.connects(CALENDAR);
    rig.mailchimp.is_down(true);
    rig.classes.planned("2027-01-06", "18:00");
    rig.says(EVE, false);
    rig.works_later();
    assert_eq!(rig.titles().len(), 1);
    assert_eq!(rig.how(CALENDAR), (LinkState::Working, None));
    let down = (LinkState::Working, Some(LinkTrouble::NotReached));
    assert_eq!(rig.how(MAILCHIMP), down);
}

#[test]
fn a_member_put_there_while_erased_leaves_an_errand_and_no_link() {
    erased_while_mailchimp_works(false);
}

#[test]
fn a_member_who_is_erased_while_the_answer_is_lost_becomes_an_errand() {
    erased_while_mailchimp_works(true);
}

fn erased_while_mailchimp_works(is_lost: bool) {
    let rig = Rig::open();
    rig.comes(EVE, "eve@example.com");
    rig.says(EVE, true);
    rig.connects(MAILCHIMP);
    rig.works();
    rig.comes(FLO, "flo@example.com");
    rig.says(FLO, true);
    let connection_id = rig.state(MAILCHIMP).unwrap().connection_id;
    let mut link = None;
    rig.classes
        .office
        .studio
        .store
        .look(&mut |repos| {
            link = repos.linked().link(&connection_id)?;
            Ok(())
        })
        .unwrap();
    let link = link.unwrap();
    let access = Secret::new("token".to_owned());
    let until = after(rig.clock.now(), SignedDuration::from_secs(15));
    let turn = crate::linked::Turn {
        link: &link,
        access: &access,
        root: &rig.classes.office.studio.secrets.root,
        store: &rig.classes.office.studio.store,
        clock: &*rig.clock,
        apps: &rig.apps,
        until,
    };
    let erase = ErasePerson {
        person_id: id::<Person>(FLO),
        typed_name: "Eve Ash".to_owned(),
    };
    let between = || {
        assert!(rig.act(&erase).is_ok());
        rig.classes
            .office
            .studio
            .script("DELETE FROM erasure_errands;");
    };
    let done =
        crate::linked::mailchimp_seat_after_begin(&turn, "flo@example.com", (between, is_lost));
    assert!(done.is_ok());
    let studio = &rig.classes.office.studio;
    let links = "SELECT count(*) AS n FROM audience_links WHERE address = 'flo@example.com'";
    assert_eq!(studio.count(links), 0);
    let errand = format!(
        "SELECT count(*) AS n FROM erasure_errands WHERE service = 'mailchimp'
           AND place = '{}' AND reference = 'flo@example.com' AND person_id = '{}'",
        connection_id.as_str(),
        id::<Person>(FLO).as_str()
    );
    let errand: &'static str = Box::leak(errand.into_boxed_str());
    assert_eq!(studio.count(errand), 1);
}
