//! Emails to groups of clients: who agreed, who gets one, and how they stop.

use futures_util::FutureExt as _;
use jiff::SignedDuration;
use openmind_contract::campaigns::{
    Audience, AudienceCounts, AudienceOf, CampaignCreated, CampaignInfo, CampaignLetter, Campaigns,
    CancelCampaign, ChangeCampaign, CountAudience, CreateCampaign, ScheduleCampaign,
};
use openmind_contract::consents::{
    Consents, GetPersonConsents, SetMyConsents, SetPersonConsents, StopMarketing,
};
use openmind_contract::people::ArchivePerson;
use openmind_core::campaign::CampaignState;
use openmind_core::consent::{ConsentState, Evidence};
use openmind_core::id::Campaign;
use openmind_ports::messages::{MailNews, MarketingMessage, Reached};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

use super::cards::{no_apps, no_cards};
use super::marketing::hub;
use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::consents::{GetMyConsents, stop_at_once};
use crate::effects::{Outside, run_due};
use crate::marketing::campaigns::ListCampaigns;
use crate::marketing::returned;
use crate::sign_in::Caller;

mod by_themselves;
mod groups;
mod pictures;
mod tests_to_self;

const EVE: u8 = 5;
const FLO: u8 = 6;
const GUS: u8 = 7;
const HAL: u8 = 8;

/// The hub on 5 January 2027, for a studio that is live and has an address. Eve came in December,
/// Flo last June, Gus will come next week and Hal never booked. Hal reads Spanish.
fn scene() -> Office {
    let office = hub();
    office.studio.script(
        r#"UPDATE merchants SET state = 'live', live_from_at = 0;
         INSERT INTO locations VALUES ('loc_00000000010000000000000000', 'stu_00000000010000000000000000',
           'Harbour', '{"lines":["1 Pier Road"],"city":"Newport","region":"RI","postal_code":"02840","country":"US"}', NULL, 1);
         INSERT INTO people (person_id, given_name, family_name, locale, state, created_at, updated_at)
         VALUES ('per_00000000050000000000000000', 'Eve', 'Ash', NULL, 'active', 0, 0),
           ('per_00000000060000000000000000', 'Flo', 'Bay', NULL, 'active', 0, 0),
           ('per_00000000070000000000000000', 'Gus', 'Cole', NULL, 'active', 0, 0),
           ('per_00000000080000000000000000', 'Hal', 'Dunn', 'es', 'active', 0, 0);
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         VALUES ('cnt_00000000050000000000000000', 'per_00000000050000000000000000', 'email', 'eve@example.com', 1),
           ('cnt_00000000060000000000000000', 'per_00000000060000000000000000', 'email', 'flo@example.com', 1),
           ('cnt_00000000070000000000000000', 'per_00000000070000000000000000', 'email', 'gus@example.com', 1),
           ('cnt_00000000080000000000000000', 'per_00000000080000000000000000', 'email', 'hal@example.com', 1);
         INSERT INTO tags VALUES ('tag_00000000010000000000000000', 'Regulars', '#336699', 'person', NULL, NULL);
         INSERT INTO person_tags VALUES
           ('per_00000000050000000000000000', 'tag_00000000010000000000000000', 'staff', NULL, 0);
         INSERT INTO services VALUES ('svc_00000000010000000000000000', 'class', 'flow', '{}', 60, 10, 'in_person', NULL, NULL, 1);
         INSERT INTO sessions (session_id, studio_id, service_id, starts_at, ends_at, local_on, local_time,
           capacity, state, place, version)
         SELECT 'ses_0000000001000000000000000' || n, 'stu_00000000010000000000000000',
           'svc_00000000010000000000000000', unixepoch(day) * 1000, unixepoch(day) * 1000 + 3600000,
           day, '00:00', 10, 'open', 'studio', 1
         FROM (SELECT 0 AS n, '2026-06-10' AS day UNION SELECT 1, '2026-12-10' UNION SELECT 2, '2027-01-12');
         INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode, state, source, created_at, version)
         VALUES ('bkg_00000000010000000000000000', 'ses_00000000010000000000000001', 'per_00000000050000000000000000', 'in_person', 'attended', 'client', 0, 1),
           ('bkg_00000000020000000000000000', 'ses_00000000010000000000000000', 'per_00000000060000000000000000', 'in_person', 'attended', 'client', 0, 1),
           ('bkg_00000000030000000000000000', 'ses_00000000010000000000000000', 'per_00000000070000000000000000', 'in_person', 'attended', 'client', 0, 1),
           ('bkg_00000000040000000000000000', 'ses_00000000010000000000000002', 'per_00000000070000000000000000', 'in_person', 'booked', 'client', 0, 1);"#,
    );
    office
}

fn letter(subject: &str, text: &str) -> CampaignLetter {
    CampaignLetter {
        subject: subject.to_owned().into(),
        text: text.to_owned().into(),
    }
}

fn everyone() -> Audience {
    Audience {
        of: AudienceOf::Company,
        ..Audience::default()
    }
}

impl Office {
    fn agrees(&self, person: u8, marketing_email: bool) {
        assert!(self.act(person, &SetMyConsents { marketing_email }).is_ok());
    }

    fn all_agree(&self) {
        for person in [EVE, FLO, GUS, HAL] {
            self.agrees(person, true);
        }
    }

    fn writes_to(&self, audience: Audience) -> Id<Campaign> {
        let create = CreateCampaign {
            audience,
            ..CreateCampaign::example()
        };
        read::<CampaignCreated>(self.act(BO, &create)).campaign_id
    }

    fn campaigns(&self) -> Campaigns {
        read(self.look::<ListCampaigns>(ANA))
    }

    fn campaign(&self) -> CampaignInfo {
        self.campaigns().items.remove(0)
    }

    fn sends(&self, by: u8, send_at: Option<Timestamp>) -> Outcome {
        let now = self.campaign();
        let schedule = ScheduleCampaign {
            campaign_id: now.campaign_id,
            send_at,
            version: now.version,
        };
        self.act(by, &schedule)
    }

    fn consents(&self, person: u8) -> Consents {
        read(self.look::<GetMyConsents>(person))
    }

    fn would_send(&self, audience: Audience) -> u32 {
        self.group_counts(&self.writes_to(audience)).emails
    }

    fn group_counts(&self, campaign: &Id<Campaign>) -> AudienceCounts {
        let input = format!("campaign_id={campaign}");
        let sent = Sent {
            input: Input::Pairs(&input),
            idempotency_key: None,
        };
        read(self.ask::<CountAudience>(BO, sent))
    }

    fn cancels(&self) -> Outcome {
        let now = self.campaign();
        let cancel = CancelCampaign {
            campaign_id: now.campaign_id,
            version: now.version,
        };
        self.act(BO, &cancel)
    }

    /// Runs what is due so many minutes from now.
    fn post_in(&self, minutes: i64, mail: &Mailbox) {
        assert!(self.runs_in(minutes, mail).is_ok());
    }

    fn runs_in(&self, minutes: i64, mail: &Mailbox) -> Result<Timestamp, DbFault> {
        let now = self
            .now
            .checked_add(SignedDuration::from_mins(minutes))
            .unwrap();
        let outside = Outside {
            store: &self.studio.store,
            clock: &SetClock::at(now),
            pause: &SetClock::at(now),
            secrets: &self.studio.secrets,
            ids: &self.studio.ids,
            messages: mail,
            files: &MemoryFiles::default(),
            accounts: &no_cards(),
            apps: &no_apps(),
            texting: &Phones::default(),
            videos: &VideoShelf::default(),
            rooms: &LiveHouse::default(),
            entropy: &CountedBytes::default(),
            websites: &SomeWebsites::default(),
            old_sides: &openmind_ports::moving::NoOldInstances,
            copy: None,
        };
        run_due(outside).now_or_never().unwrap()
    }
}

fn hears(office: &Office, news: &MailNews) {
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(&Caller::MAIL.actor)
    };
    returned::hear(&office.studio.store, &ask, news).unwrap();
}

/// It happened so many minutes before now.
fn told_of(office: &Office, email: &str, minutes_ago: i64) -> Reached {
    let ago = SignedDuration::from_mins(minutes_ago);
    Reached {
        to: vec![email.parse().unwrap()],
        at: office.now.checked_sub(ago).unwrap(),
    }
}

/// News may come late, and come again after an answer that got lost.
#[test]
fn old_news_does_not_undo_what_someone_did_since() {
    let mut office = scene();
    office.agrees(EVE, true);
    hears(
        &office,
        &MailNews::CalledSpam(told_of(&office, "eve@example.com", 20)),
    );
    assert_eq!(office.consents(EVE).marketing_email, ConsentState::Granted);
    hears(
        &office,
        &MailNews::CameBack(told_of(&office, "eve@example.com", 0)),
    );
    let first = office.consents(EVE).comes_back_since;
    assert_eq!(first, Some(office.now));
    office.now += SignedDuration::from_mins(5);
    hears(
        &office,
        &MailNews::CameBack(told_of(&office, "eve@example.com", 0)),
    );
    assert_eq!(office.consents(EVE).comes_back_since, first);
}

#[test]
fn a_complaint_counts_for_those_whose_emails_go_to_that_address() {
    let office = scene();
    office.all_agree();
    // Flo has it too, and gets the emails at another one.
    office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value)
         VALUES ('cnt_00000000090000000000000000', 'per_00000000060000000000000000', 'email', 'eve@example.com')",
    );
    hears(
        &office,
        &MailNews::CalledSpam(told_of(&office, "eve@example.com", 0)),
    );
    assert_eq!(office.consents(EVE).marketing_email, ConsentState::Refused);
    assert_eq!(office.consents(FLO).marketing_email, ConsentState::Granted);
}

#[test]
fn nobody_writes_to_an_address_that_does_not_exist_until_a_code_arrived_there() {
    let office = scene();
    office.all_agree();
    let mut gone = told_of(&office, "eve@example.com", 0);
    gone.to.push("who@example.com".parse().unwrap());
    let gone = MailNews::CameBack(gone);
    let id = office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    assert_eq!(office.group_counts(&id).emails, 4);
    hears(&office, &gone);
    let first = office.consents(EVE);
    assert_eq!(first.comes_back_since, Some(office.now));
    // Their yes stays, and only the address is in the way.
    assert_eq!(first.marketing_email, ConsentState::Granted);
    assert_eq!(office.group_counts(&id).emails, 3);
    let of_nobody = "SELECT count(*) AS n FROM returned_mail WHERE address LIKE 'who%'";
    assert_eq!(office.studio.count(of_nobody), 0);
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    assert_eq!(reached(&mail).len(), 3);
    office.studio.script(
        "DELETE FROM contact_points WHERE value = 'eve@example.com';
         INSERT OR REPLACE INTO jobs (job, next_at) VALUES ('forget_arrivals', 0);",
    );
    office.run_jobs();
    assert_eq!(
        office
            .studio
            .count("SELECT count(*) AS n FROM returned_mail"),
        0
    );
}

#[test]
fn whoever_comes_back_while_the_email_goes_out_is_left_out() {
    let office = scene();
    office.agrees(EVE, true);
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    let mail = Mailbox::default();
    // They are in line already when the news comes.
    let down = Written::Not(fault(FaultKind::Down));
    mail.outcomes.borrow_mut().push_back(down);
    office.post_in(0, &mail);
    hears(
        &office,
        &MailNews::CameBack(told_of(&office, "eve@example.com", 0)),
    );
    office.post_in(30, &mail);
    assert_eq!(office.campaign().people.skipped, 1);
}

#[test]
fn whoever_calls_an_email_spam_gets_no_more_and_only_they_can_say_yes_again() {
    let office = scene();
    office.all_agree();
    office.agrees(FLO, false);
    office.studio.script(
        "UPDATE contact_points SET value = 'eve@example.com' WHERE value = 'flo@example.com'",
    );
    let spam = MailNews::CalledSpam(told_of(&office, "eve@example.com", 0));
    hears(&office, &spam);
    hears(&office, &spam);
    let eve = office.consents(EVE);
    assert_eq!(eve.marketing_email, ConsentState::Refused);
    assert_eq!(eve.evidence, Some(Evidence::ProviderComplaint));
    assert_eq!(eve.comes_back_since, None);
    // What was said before stays on record.
    assert_eq!(office.consents(FLO).evidence, Some(Evidence::Settings));
    let yes = SetPersonConsents {
        person_id: id(EVE),
        marketing_email: true,
    };
    assert_eq!(code(office.act(ANA, &yes)), ProblemCode::TheirOwnNo);
    office.agrees(EVE, true);
    assert_eq!(office.consents(EVE).marketing_email, ConsentState::Granted);
}

fn code(outcome: Outcome) -> ProblemCode {
    outcome.unwrap_err().problem.code
}

fn reached(mail: &Mailbox) -> Vec<String> {
    let sent = mail.marketing.borrow();
    let to = sent.iter().map(|message| message.to.as_str().to_owned());
    to.collect()
}

fn fault(kind: FaultKind) -> ServiceFault {
    ServiceFault {
        service: Service::Resend,
        step: Step("resend.send"),
        kind,
        status: None,
        code: None,
        retry_after: None,
    }
}

fn token(message: &MarketingMessage) -> String {
    let (_, token) = message.stop_at.rsplit_once('/').unwrap();
    token.to_owned()
}

#[test]
fn only_people_who_agreed_get_it_in_their_language_with_a_way_out() {
    let (office, mail) = sent_in_two_languages();
    let sent = mail.marketing.borrow();
    let subjects: Vec<_> = sent.iter().map(|one| one.subject.as_str()).collect();
    assert_eq!(subjects, ["For Eve", "Para Hal"]);
    let stop = token(&sent[0]);
    let wanted = format!(
        "Hi Eve!\n\n--\nX\n1 Pier Road\nNewport RI 02840\nUS\n\nYou get this email because you agreed to news and offers from Harbour Yoga.\nStop these emails: https://studio.example/stop/{stop}\n"
    );
    assert_eq!(sent[0].text, wanted);
    assert!(sent[1].text.contains("Dejar de recibir"));
    assert_eq!(sent[0].stop_at, format!("https://studio.example/u/{stop}"));
    assert!(mail.sent.borrow().is_empty());
    office.post_in(60, &mail);
    assert_eq!(sent.len(), 2);
}

#[test]
fn it_is_over_when_everyone_was_dealt_with() {
    let (office, _) = sent_in_two_languages();
    let done = office.campaign();
    assert_eq!(done.state, CampaignState::Sent);
    assert_eq!((done.people.sent, done.people.waiting), (2, 0));
}

fn sent_in_two_languages() -> (Office, Mailbox) {
    let office = scene();
    office.agrees(EVE, true);
    office.agrees(HAL, true);
    office.agrees(FLO, false);
    let create = CreateCampaign {
        audience: everyone(),
        letters: [
            ("en".to_owned(), letter("For {name}", "Hi {name}!")),
            ("es".to_owned(), letter("Para {name}", "¡Hola {name}!")),
        ]
        .into(),
        ..CreateCampaign::example()
    };
    assert!(office.act(BO, &create).is_ok());
    assert!(office.sends(ANA, None).is_ok());
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    (office, mail)
}

#[test]
fn the_group_is_who_fits_when_its_time_comes() {
    let office = scene();
    office.all_agree();
    let count = |audience| office.would_send(audience);
    let came = |visited_within_days| Audience {
        visited_within_days,
        ..everyone()
    };
    let away = |away_for_days| Audience {
        away_for_days,
        ..everyone()
    };
    assert_eq!(count(everyone()), 4);
    // Hal has not booked at any of several studios.
    assert_eq!(count(Audience::default()), 3);
    assert_eq!(count(came(Some(30.into()))), 1);
    assert_eq!(count(came(Some(300.into()))), 3);
    // Gus was away as long as Flo, but comes next week.
    assert_eq!(count(away(Some(90.into()))), 1);
    assert_eq!(count(away(Some(300.into()))), 0);
    let tagged = Audience {
        tag_ids: vec![id(1)],
        ..everyone()
    };
    assert_eq!(count(tagged), 1);

    let gone = ArchivePerson { person_id: id(EVE) };
    assert!(office.act(ANA, &gone).is_ok());
    assert_eq!(count(everyone()), 3);
}

#[test]
fn who_waited_for_a_place_that_never_came_was_away() {
    let office = scene();
    office.all_agree();
    office.studio.script(
        "INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode, state, waitlist_order, source, created_at, version)
         VALUES ('bkg_00000000050000000000000000', 'ses_00000000010000000000000001', 'per_00000000060000000000000000', 'in_person', 'waitlisted', 1, 'client', 0, 1)",
    );
    let away = || Audience {
        away_for_days: Some(90.into()),
        ..everyone()
    };
    assert_eq!(office.would_send(away()), 1);
    // Now it is a session next week, which may still have a place.
    office.studio.script(
        "UPDATE bookings SET session_id = 'ses_00000000010000000000000002' WHERE state = 'waitlisted'",
    );
    assert_eq!(office.would_send(away()), 0);
}

#[test]
fn a_marketer_writes_and_only_a_manager_sends() {
    let office = scene();
    office.agrees(EVE, true);
    office.writes_to(everyone());
    assert_eq!(code(office.sends(BO, None)), ProblemCode::NotAllowed);
    assert_eq!(
        code(office.look::<ListCampaigns>(CY)),
        ProblemCode::NotAllowed
    );
    let tomorrow = office.now.checked_add(SignedDuration::from_hours(24));
    assert!(office.sends(ANA, tomorrow.ok()).is_ok());
    let mail = Mailbox::default();
    office.post_in(60, &mail);
    assert_eq!(reached(&mail).len(), 0);

    // New words were not approved by anyone.
    let now = office.campaign();
    assert_eq!(now.state, CampaignState::Scheduled);
    let change = ChangeCampaign {
        campaign_id: now.campaign_id.clone(),
        version: now.version,
        ..ChangeCampaign::example()
    };
    assert!(office.act(BO, &change).is_ok());
    let stale = office.act(BO, &change);
    assert_eq!(code(stale), ProblemCode::ChangedMeanwhile);
    assert_eq!(office.campaign().state, CampaignState::Draft);
    office.post_in(24 * 60, &mail);
    assert_eq!(reached(&mail).len(), 0);
}

#[test]
fn someone_who_works_for_one_studio_cannot_write_to_all() {
    let office = scene();
    assert!(office.give(ANA, CY, Role::Marketer, Some(1)).is_ok());
    let write = |audience| {
        let create = CreateCampaign {
            audience,
            ..CreateCampaign::example()
        };
        office.act(CY, &create)
    };
    assert!(write(Audience::default()).is_ok());
    assert_eq!(code(write(everyone())), ProblemCode::NotAllowed);
    let now = office.campaign();
    let widen = ChangeCampaign {
        campaign_id: now.campaign_id,
        audience: everyone(),
        version: now.version,
        ..ChangeCampaign::example()
    };
    assert_eq!(code(office.act(CY, &widen)), ProblemCode::NotAllowed);
}

#[test]
fn it_says_what_is_missing_before_it_can_go_out() {
    let office = scene();
    office.writes_to(everyone());
    let past = office.now.checked_sub(SignedDuration::from_hours(1));
    let wanted = [("send_at".to_owned(), FieldCode::WrongForm)];
    assert_eq!(wrong(office.sends(ANA, past.ok())), wanted);
    let no_place = "UPDATE locations SET archived_at = 1";
    office.studio.script(no_place);
    assert_eq!(code(office.sends(ANA, None)), ProblemCode::NoPostalAddress);
    office
        .studio
        .script("UPDATE merchants SET state = 'paused'");
    assert_eq!(code(office.sends(ANA, None)), ProblemCode::NotLive);

    // Without a subject, and without the first language of the company.
    for (subject, field) in [("", "letters.subject"), ("x", "letters")] {
        let odd = CreateCampaign {
            letters: [("es".to_owned(), letter(subject, "x"))].into(),
            ..CreateCampaign::example()
        };
        assert_eq!(wrong(office.act(BO, &odd))[0].0, field);
    }
}

#[test]
fn whoever_changes_their_mind_in_time_does_not_get_it() {
    let office = scene();
    office.all_agree();
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    let mail = Mailbox::default();
    // The service is down after the first.
    let down = || Written::Not(fault(FaultKind::Down));
    let first = [Written::Done(()), down()];
    mail.outcomes.borrow_mut().extend(first);
    office.post_in(0, &mail);
    assert_eq!(reached(&mail), ["eve@example.com"]);
    let now = office.campaign();
    assert_eq!((now.people.sent, now.people.waiting), (1, 3));

    office.agrees(GUS, false);
    office.post_in(5, &mail);
    let wanted = ["eve@example.com", "flo@example.com", "hal@example.com"];
    assert_eq!(reached(&mail), wanted);
    let now = office.campaign();
    assert_eq!((now.people.sent, now.people.skipped), (3, 1));
    assert_eq!(now.state, CampaignState::Sent);
}

#[test]
fn a_lost_answer_is_asked_for_with_the_same_key_and_one_bad_address_stops_nobody() {
    let office = scene();
    office.all_agree();
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    let mail = Mailbox::default();
    mail.outcomes.borrow_mut().extend([
        Written::Not(fault(FaultKind::Refused)),
        Written::Maybe(fault(FaultKind::Down)),
    ]);
    office.post_in(0, &mail);
    office.post_in(5, &mail);
    let sent = mail.marketing.borrow();
    assert_eq!(sent[0], sent[1]);
    assert_eq!(sent[0].to.as_str(), "flo@example.com");
    assert_eq!(sent.len(), 4);
    let people = office.campaign().people;
    assert_eq!((people.sent, people.failed), (3, 1));
}

#[test]
fn a_service_that_would_send_it_twice_is_not_asked_again_after_a_lost_answer() {
    let office = scene();
    office.all_agree();
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    let mail = Mailbox::default();
    mail.forgets.set(true);
    mail.outcomes.borrow_mut().extend([
        Written::Maybe(fault(FaultKind::Down)),
        Written::Not(fault(FaultKind::Down)),
        Written::Not(fault(FaultKind::RateLimited)),
    ]);
    // Each fault holds up the rest, but only a lost answer costs someone their email.
    office.post_in(0, &mail);
    assert_eq!(office.campaign().people.waiting, 3);
    // The first wait is of five minutes and more.
    office.post_in(5, &mail);
    assert_eq!(mail.outcomes.borrow().len(), 2);
    office.post_in(6, &mail);
    office.post_in(30, &mail);
    assert_eq!(mail.outcomes.borrow().len(), 0);
    assert_eq!(office.campaign().people.waiting, 3);
    // Here the program itself was stopped before it heard an answer.
    office.studio.script(
        "UPDATE campaign_people SET state = 'sending', first_sent_at = 0
         WHERE person_id = (SELECT max(person_id) FROM campaign_people WHERE state = 'queued')",
    );
    office.post_in(300, &mail);
    let wanted = ["eve@example.com", "flo@example.com", "gus@example.com"];
    assert_eq!(reached(&mail), wanted);
    let people = office.campaign().people;
    assert_eq!((people.sent, people.failed), (2, 2));
}

/// Such as when the service takes nothing from the address of the studio.
#[test]
fn three_refused_in_a_row_hold_up_the_rest() {
    let office = scene();
    office.all_agree();
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    let mail = Mailbox::default();
    let refused = || Written::Not(fault(FaultKind::Refused));
    mail.outcomes
        .borrow_mut()
        .extend([refused(), refused(), refused()]);
    office.post_in(0, &mail);
    office.post_in(5, &mail);
    let people = office.campaign().people;
    assert_eq!((people.sent, people.failed, people.waiting), (0, 3, 1));
    office.post_in(6, &mail);
    let people = office.campaign().people;
    assert_eq!((people.sent, people.failed, people.waiting), (1, 3, 0));
}

#[test]
fn it_is_given_up_after_a_day() {
    let office = scene();
    office.all_agree();
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    let mail = Mailbox::default();
    let refused = || Written::Not(fault(FaultKind::SignIn));
    mail.outcomes
        .borrow_mut()
        .extend([(); 9].map(|()| refused()));
    office.post_in(0, &mail);
    assert_eq!(office.campaign().state, CampaignState::Sending);
    office.post_in(24 * 60 - 1, &mail);
    office.post_in(24 * 60, &mail);
    let now = office.campaign();
    assert_eq!((now.state, now.people.failed), (CampaignState::Sent, 4));
    assert_eq!(reached(&mail).len(), 0);
}

#[test]
fn cancelling_stops_the_rest() {
    let office = scene();
    office.all_agree();
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    let mail = Mailbox::default();
    let first = [Written::Done(()), Written::Maybe(fault(FaultKind::Down))];
    mail.outcomes.borrow_mut().extend(first);
    office.post_in(0, &mail);
    assert!(office.cancels().is_ok());
    office.post_in(60, &mail);
    assert_eq!(reached(&mail).len(), 2);
    assert_eq!(code(office.cancels()), ProblemCode::WrongMoment);
    // Nobody waits for it any more. Of one of them we never heard.
    let people = office.campaign().people;
    assert_eq!((people.sent, people.failed, people.waiting), (1, 1, 0));
}

#[test]
fn it_goes_out_although_the_company_speaks_another_language_by_now() {
    let office = scene();
    office.agrees(EVE, true);
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    office
        .studio
        .script("UPDATE company SET default_locale = 'es'");
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    assert_eq!(reached(&mail), ["eve@example.com"]);
}

#[test]
fn one_that_cannot_be_read_holds_up_nothing_else() {
    let office = scene();
    office.agrees(EVE, true);
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    office
        .studio
        .script("UPDATE campaigns SET letters_json = '{}' WHERE rowid = 1");
    let mail = Mailbox::default();
    assert!(office.runs_in(0, &mail).is_err());
    assert_eq!(reached(&mail), ["eve@example.com"]);
}

#[test]
fn a_long_list_goes_out_in_batches_and_one_address_gets_it_once() {
    let office = scene();
    office.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         WITH RECURSIVE n(value) AS (SELECT 1 UNION ALL SELECT value + 1 FROM n WHERE value < 25)
         SELECT printf('per_1%025d', value), 'P', 'Q', 'active', 0, 0 FROM n;
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         WITH RECURSIVE n(value) AS (SELECT 1 UNION ALL SELECT value + 1 FROM n WHERE value < 25)
         SELECT printf('cnt_1%025d', value), printf('per_1%025d', value), 'email',
           'p' || (value / 2) || '@example.com', 1 FROM n;
         INSERT INTO consents
         SELECT person_id, 'email', 'marketing', 'granted', 'import', 0 FROM people WHERE given_name = 'P';",
    );
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    let mut to = reached(&mail);
    assert_eq!(to.len(), 13);
    to.sort();
    to.dedup();
    assert_eq!(to.len(), 13);
    assert_eq!(office.campaign().state, CampaignState::Sent);
}

/// More than are looked at in one go. Each address belongs to two, far from one another.
fn with_a_crowd() -> Office {
    let office = scene();
    office.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         WITH RECURSIVE n(value) AS (SELECT 1 UNION ALL SELECT value + 1 FROM n WHERE value < 200)
         SELECT printf('per_1%025d', value), 'P', 'Q', 'active', 0, 0 FROM n;
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         SELECT 'cnt_' || substr(person_id, 5), person_id, 'email',
           'p' || (CAST(substr(person_id, 6) AS INTEGER) % 100) || '@example.com', 1
         FROM people WHERE given_name = 'P';
         INSERT INTO consents
         SELECT person_id, 'email', 'marketing', 'granted', 'import', 0 FROM people WHERE given_name = 'P';",
    );
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    office
}

#[test]
fn a_crowd_is_put_in_line_some_at_a_time_and_then_each_address_gets_it_once() {
    let office = with_a_crowd();
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    assert_eq!(reached(&mail).len(), 0, "others get their turn first");
    let campaign = office.campaign();
    assert_eq!(campaign.state, CampaignState::Sending);
    assert!(campaign.people.waiting > 0);
    assert!(campaign.people.waiting < 100);
    for minutes in 1..5 {
        office.post_in(minutes, &mail);
    }
    let to = reached(&mail);
    let once: std::collections::BTreeSet<_> = to.iter().collect();
    assert_eq!((to.len(), once.len()), (100, 100));
    assert_eq!(office.campaign().state, CampaignState::Sent);
}

/// A restore holds it, and whoever lets it go gives it another day.
#[test]
fn a_crowd_gets_what_was_let_go_long_after_its_time() {
    let office = with_a_crowd();
    let mail = Mailbox::default();
    let let_go = 3 * 24 * 60;
    let until = office
        .now
        .checked_add(SignedDuration::from_mins(let_go + 24 * 60))
        .unwrap();
    let values = [until.as_millisecond().into()];
    let given = office.studio.store.0.transact(|tx| {
        tx.run(
            "UPDATE effects SET give_up_at = ? WHERE kind = 'SendCampaign'",
            &values,
        )
    });
    assert_eq!(given, Ok(1));
    for minutes in 0..5 {
        office.post_in(let_go + minutes, &mail);
    }
    assert_eq!(reached(&mail).len(), 100);
    assert_eq!(office.campaign().people.failed, 0);
}

#[test]
fn one_cancelled_while_people_are_put_in_line_reaches_nobody() {
    let office = with_a_crowd();
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    assert!(office.cancels().is_ok());
    for minutes in 1..4 {
        office.post_in(minutes, &mail);
    }
    assert_eq!(reached(&mail).len(), 0);
    let campaign = office.campaign();
    assert_eq!(campaign.state, CampaignState::Cancelled);
    assert_eq!(campaign.people.waiting, 0);
}

#[test]
fn the_link_in_an_email_stops_them_for_everyone_who_reads_there() {
    let office = scene();
    office.all_agree();
    // Flo reads Eve's emails too.
    office.studio.script(
        "UPDATE contact_points SET value = 'eve@example.com' WHERE value = 'flo@example.com'",
    );
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    let stop = token(&mail.marketing.borrow()[0]);

    let visitor = Actor::Visitor;
    let ask = office.studio.ask(&visitor);
    let store = &office.studio.store;
    assert_eq!(stop_at_once(store, &ask, &format!("{stop}x")), Ok(false));
    assert_eq!(office.consents(EVE).marketing_email, ConsentState::Granted);
    assert_eq!(stop_at_once(store, &ask, &stop), Ok(true));
    for person in [EVE, FLO] {
        let now = office.consents(person);
        assert_eq!(now.marketing_email, ConsentState::Refused);
        assert_eq!(now.evidence, Some(Evidence::UnsubscribeLink));
    }
    assert_eq!(office.consents(GUS).marketing_email, ConsentState::Granted);
}

#[test]
fn the_page_behind_the_link_works_without_signing_in() {
    let office = scene();
    office.all_agree();
    office.writes_to(everyone());
    assert!(office.sends(ANA, None).is_ok());
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    let stop = token(&mail.marketing.borrow()[0]);
    let made_up = StopMarketing::example();
    assert_eq!(code(office.act(CY, &made_up)), ProblemCode::NotFound);
    let page = StopMarketing { token: stop };
    assert!(office.act(CY, &page).is_ok());
}

#[test]
fn staff_write_down_a_yes_and_take_it_back() {
    let office = scene();
    let say = |by: u8, marketing_email| office.act(by, &eve_says(marketing_email));
    assert_eq!(office.consents(EVE).marketing_email, ConsentState::Unknown);
    assert_eq!(code(say(BO, true)), ProblemCode::NotAllowed);
    assert!(say(ANA, true).is_ok());
    assert_eq!(office.consents(EVE).evidence, Some(Evidence::Staff));
    assert!(say(ANA, false).is_ok());
    // The same answer again is no news.
    assert!(say(ANA, false).is_ok());
    let input = format!("person_id={}", id::<openmind_core::id::Person>(EVE));
    let sent = Sent {
        input: Input::Pairs(&input),
        idempotency_key: None,
    };
    let seen: Consents = read(office.ask::<GetPersonConsents>(ANA, sent));
    let own = office.consents(EVE);
    assert_eq!(own.no_we_miss_you, Some(false));
    // Staff do not read what someone wished for in an email.
    let for_staff = Consents {
        no_we_miss_you: None,
        ..own
    };
    assert_eq!(seen, for_staff);
    let kept = "SELECT count(*) AS n FROM events WHERE kind = 'ConsentChanged'";
    assert_eq!(office.studio.count(kept), 2);
}

fn eve_says(marketing_email: bool) -> SetPersonConsents {
    SetPersonConsents {
        person_id: id(EVE),
        marketing_email,
    }
}

#[test]
fn staff_never_write_over_the_persons_own_no() {
    let office = scene();
    assert!(office.act(ANA, &eve_says(true)).is_ok());
    office.agrees(EVE, false);
    let yes = office.act(ANA, &eve_says(true));
    assert_eq!(code(yes), ProblemCode::TheirOwnNo);
    // Their own no stays on record as theirs.
    assert!(office.act(ANA, &eve_says(false)).is_ok());
    assert_eq!(office.consents(EVE).evidence, Some(Evidence::Settings));
}

#[test]
fn without_a_service_that_takes_marketing_it_can_only_be_written() {
    let office = scene();
    office.writes_to(everyone());
    assert!(office.campaigns().can_send);
    let actor = office.person(ANA);
    let ask = Ask {
        now: office.now,
        sends_marketing: false,
        ..office.studio.ask(&actor)
    };
    let schedule = ScheduleCampaign {
        campaign_id: office.campaign().campaign_id,
        send_at: None,
        version: 1,
    };
    let sent = Sent {
        input: Input::Json(&serde_json::to_string(&schedule).unwrap()),
        idempotency_key: Some(KEY),
    };
    let refused = execute::<ScheduleCampaign>(&office.studio.store, &ask, sent);
    assert_eq!(code(refused), ProblemCode::NoMarketingEmail);
}
