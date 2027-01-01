//! Tests of emails that a member of staff sends to themselves before the real one goes out.

use std::sync::atomic::{AtomicU32, Ordering};

use openmind_contract::auto_emails::{
    AutoEmailInfo, AutoEmails, ChangeAutoEmail, LookAtLetter, TestAutoEmail,
};
use openmind_contract::campaigns::{
    Audience, CampaignCreated, CreateCampaign, TestCampaign, TestOnItsWay,
};
use openmind_contract::media::MediaInfo;
use openmind_contract::problem::{Param, ProblemCode};
use openmind_core::auto_email::Occasion;
use openmind_core::consent::Agreed;
use openmind_core::id::{Campaign, MediaItem};
use openmind_core::mail_page::picture_token;
use openmind_core::social::PeopleShown;
use openmind_testkit::files::MemoryFiles;

use super::super::media::picture;
use super::*;
use crate::marketing::auto_emails::ListAutoEmails;
use crate::marketing::email_pictures::ADDRESS;

const ORIGIN: &str = "https://studio.example";

static PRESSED: AtomicU32 = AtomicU32::new(0);

fn with_addresses(office: &Office) {
    office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         VALUES ('cnt_00000000010000000000000000', 'per_00000000010000000000000000', 'email', 'ana@example.com', 1),
                ('cnt_00000000020000000000000000', 'per_00000000020000000000000000', 'email', 'bo@example.com', 1),
                ('cnt_00000000030000000000000000', 'per_00000000030000000000000000', 'email', 'cy@example.com', 1);",
    );
}

fn campaign_in_two_languages(office: &Office) -> Id<Campaign> {
    let create = CreateCampaign {
        audience: everyone(),
        letters: [
            ("en".to_owned(), letter("For {name}", "Hi {name}!")),
            ("es".to_owned(), letter("Para {name}", "¡Hola {name}!")),
        ]
        .into(),
        ..CreateCampaign::example()
    };
    read::<CampaignCreated>(office.act(BO, &create)).campaign_id
}

fn campaign_with(office: &Office, pictures: Vec<Id<MediaItem>>) -> Id<Campaign> {
    let create = CreateCampaign {
        audience: Audience::default(),
        pictures,
        ..CreateCampaign::example()
    };
    read::<CampaignCreated>(office.act(BO, &create)).campaign_id
}

fn as_actor<C: Command>(
    office: &Office,
    actor: &Actor,
    sends_marketing: bool,
    command: &C,
) -> Outcome {
    let number = PRESSED.fetch_add(1, Ordering::Relaxed);
    let key = format!("pressed-for-a-test-{number}");
    let input = serde_json::to_string(command).unwrap();
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: Some(&key),
    };
    let ask = Ask {
        now: office.now,
        sends_marketing,
        ..office.studio.ask(actor)
    };
    execute::<C>(&office.studio.store, &ask, sent)
}

fn described(office: &Office, files: &MemoryFiles, shade: u8, alt: &str) -> MediaInfo {
    let media: MediaInfo = read(office.send(files, BO, "Shade", &picture(shade)));
    assert!(office.describe(&media, alt, PeopleShown::Nobody).is_ok());
    media
}

fn wrong_fields(outcome: Outcome) -> Vec<String> {
    let fields = wrong(outcome).into_iter();
    fields.map(|(field, _)| field).collect()
}

fn test_of(campaign: &Id<Campaign>, language: &str) -> TestCampaign {
    TestCampaign {
        campaign_id: campaign.clone(),
        language: language.to_owned().into(),
    }
}

fn test_auto(occasion: Occasion, language: &str) -> TestAutoEmail {
    TestAutoEmail {
        studio_id: id(1),
        occasion,
        language: language.to_owned().into(),
    }
}

#[test]
fn a_test_goes_only_to_who_asked_even_when_the_studio_is_not_live() {
    let office = scene();
    with_addresses(&office);
    office
        .studio
        .script("UPDATE merchants SET state = 'setup', live_from_at = NULL");
    let campaign = campaign_in_two_languages(&office);
    let before = office.campaign();
    let events = office.studio.count("SELECT count(*) AS n FROM events");
    let on_its_way: TestOnItsWay = read(office.act(BO, &test_of(&campaign, "es")));
    assert_eq!(
        (on_its_way.address.as_str(), on_its_way.comes_back),
        ("bo@example.com", false)
    );
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    let sent = mail.marketing.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        (sent[0].to.as_str(), sent[0].subject.as_str()),
        ("bo@example.com", "Prueba: Para Bo")
    );
    let stop = Agreed::for_a_test(id(BO)).stop_token(&office.studio.secrets.root);
    let note = "Esta es una prueba que pediste para ti. Nadie más la recibió. El enlace para dejar de recibir estos correos es el tuyo y funciona.";
    assert_eq!(
        sent[0].text,
        format!(
            "{note}\n\n¡Hola Bo!\n\n--\nX\n1 Pier Road\nNewport RI 02840\nUS\n\nRecibes este correo porque aceptaste recibir novedades y ofertas de Harbour Yoga.\nDejar de recibir estos correos: {ORIGIN}/stop/{stop}\n"
        )
    );
    assert_eq!(sent[0].stop_at, format!("{ORIGIN}/u/{stop}"));
    drop(sent);
    let after = office.campaign();
    assert_eq!(
        (after.state, after.version, after.letters),
        (CampaignState::Draft, before.version, before.letters)
    );
    let people = office
        .studio
        .count("SELECT count(*) AS n FROM campaign_people");
    let events_now = office.studio.count("SELECT count(*) AS n FROM events");
    assert_eq!((people, events_now), (0, events));
}

#[test]
fn the_real_email_still_goes_to_everyone_after_a_test() {
    let office = scene();
    with_addresses(&office);
    let campaign = campaign_in_two_languages(&office);
    assert!(office.act(BO, &test_of(&campaign, "es")).is_ok());
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    office.all_agree();
    assert!(office.sends(ANA, None).is_ok());
    office.post_in(0, &mail);
    let mut to = reached(&mail);
    assert_eq!(to.len(), 5);
    to.sort();
    assert_eq!(
        to,
        [
            "bo@example.com",
            "eve@example.com",
            "flo@example.com",
            "gus@example.com",
            "hal@example.com"
        ]
    );
}

#[test]
fn the_real_email_differs_from_the_test_only_in_the_mark_the_note_and_personal_things() {
    let office = scene();
    assert!(office.give(ANA, EVE, Role::Marketer, None).is_ok());
    office.agrees(EVE, true);
    let create = CreateCampaign {
        audience: everyone(),
        letters: [("en".to_owned(), letter("For {name}", "Hi {name}!"))].into(),
        ..CreateCampaign::example()
    };
    let campaign = read::<CampaignCreated>(office.act(BO, &create)).campaign_id;
    let on_its_way: TestOnItsWay = read(office.act(EVE, &test_of(&campaign, "en")));
    assert_eq!(on_its_way.address, "eve@example.com");
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    let test = mail.marketing.borrow()[0].clone();
    assert!(office.sends(ANA, None).is_ok());
    office.post_in(0, &mail);
    let real = mail.marketing.borrow()[1].clone();
    assert_eq!(real.to, test.to);
    assert_eq!(test.subject, format!("Test: {}", real.subject));
    assert_eq!(
        test.text,
        format!(
            "This is a test that you sent yourself. Nobody else got it. The link to stop these emails is your own and works.\n\n{}",
            real.text
        )
    );
    assert_eq!(test.stop_at, real.stop_at);
}

#[test]
fn only_who_may_change_the_email_may_test_it() {
    let office = scene();
    with_addresses(&office);
    let company = campaign_in_two_languages(&office);
    assert!(office.give(ANA, CY, Role::Marketer, Some(1)).is_ok());
    let refused = office.act(CY, &test_of(&company, "en"));
    assert_eq!(code(refused), ProblemCode::NotAllowed);

    let office = scene();
    with_addresses(&office);
    office.studio.script(
        "INSERT INTO studios VALUES ('stu_00000000020000000000000000', 'both',
           'mer_00000000010000000000000000', 'other', 'Other', 'America/New_York', 'en', '{}', 'open', 0, 1);",
    );
    let own_studio = campaign_with(&office, Vec::new());
    assert!(office.give(ANA, CY, Role::Marketer, Some(2)).is_ok());
    assert_eq!(
        code(office.act(CY, &test_of(&own_studio, "en"))),
        ProblemCode::NotAllowed
    );
    assert_eq!(
        code(office.act(CY, &test_auto(Occasion::FirstVisit, "en"))),
        ProblemCode::NotAllowed
    );

    let agent = Actor::Agent {
        person: id(ANA),
        roles: owns_all(),
        held_back: Vec::new(),
        grant: id(1),
        scopes: vec![ApiScope::Draft, ApiScope::SendMessages],
    };
    assert_eq!(
        code(as_actor(
            &office,
            &agent,
            true,
            &test_auto(Occasion::FirstVisit, "en")
        )),
        ProblemCode::NeedsPerson
    );
    let client = Actor::Person {
        id: id(CY),
        roles: Vec::new(),
        held_back: Vec::new(),
        strength: Strength::Strong,
    };
    assert_eq!(
        code(as_actor(
            &office,
            &client,
            true,
            &test_of(&own_studio, "en")
        )),
        ProblemCode::NotAllowed
    );
}

#[test]
fn a_test_is_refused_for_what_is_missing_in_order() {
    let office = scene();
    with_addresses(&office);
    let campaign = campaign_in_two_languages(&office);
    let actor = office.person(BO);
    office.studio.script("UPDATE locations SET archived_at = 1");
    let no_service = as_actor(&office, &actor, false, &test_of(&campaign, "fr"));
    assert_eq!(code(no_service), ProblemCode::NoMarketingEmail);
    let no_address = office.act(BO, &test_of(&campaign, "fr"));
    assert_eq!(code(no_address), ProblemCode::NoPostalAddress);
    office
        .studio
        .script("UPDATE locations SET archived_at = NULL");

    let files = MemoryFiles::default();
    let not_ready: MediaInfo = read(office.send(&files, BO, "Shade", &picture(1)));
    let with_picture = campaign_with(&office, vec![not_ready.media_id]);
    let pictures = office.act(BO, &test_of(&with_picture, "fr"));
    assert_eq!(wrong_fields(pictures), ["pictures"]);
    assert_eq!(
        wrong_fields(office.act(BO, &test_of(&campaign, "fr"))),
        ["language"]
    );
    let review = office.act(BO, &test_auto(Occasion::Review, "en"));
    assert_eq!(wrong_fields(review), ["link"]);

    let office = scene();
    let campaign = campaign_in_two_languages(&office);
    let nowhere = office.act(BO, &test_of(&campaign, "en"));
    assert_eq!(code(nowhere), ProblemCode::NotFound);
}

#[test]
fn a_second_test_waits_until_the_first_is_on_its_way() {
    let office = scene();
    with_addresses(&office);
    let campaign = campaign_in_two_languages(&office);
    let test = test_of(&campaign, "en");
    assert!(office.act(BO, &test).is_ok());
    let refused = office.act(BO, &test).unwrap_err().problem;
    assert_eq!(refused.code, ProblemCode::TooManyRequests);
    assert_eq!(refused.params.get("minutes"), Some(&Param::Number(1)));
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    assert_eq!(mail.marketing.borrow().len(), 1);
    assert!(office.act(BO, &test).is_ok());
}

fn auto_info(office: &Office, occasion: Occasion) -> AutoEmailInfo {
    let all: AutoEmails = read(office.look::<ListAutoEmails>(BO));
    let mut items = all.items.into_iter();
    items.find(|one| one.occasion == occasion).unwrap()
}

#[test]
fn a_test_of_an_email_about_a_pass_shows_three_visits_and_the_day() {
    let office = scene();
    with_addresses(&office);
    let info = auto_info(&office, Occasion::PassEndsSoon);
    assert_eq!((info.is_on, info.version), (false, 0));
    let on_its_way: TestOnItsWay = read(office.act(BO, &test_auto(Occasion::PassEndsSoon, "en")));
    assert_eq!(on_its_way.address, "bo@example.com");
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    let sent = mail.marketing.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].subject,
        "Test: Your pass is good until Tuesday, January 26"
    );
    pass_test_text(&office, &sent[0].text);
    let people = office
        .studio
        .count("SELECT count(*) AS n FROM auto_email_people");
    let settings = office.studio.count("SELECT count(*) AS n FROM auto_emails");
    assert_eq!((people, settings), (0, 0));
    let same = auto_info(&office, Occasion::PassEndsSoon);
    assert_eq!((same.is_on, same.version), (false, 0));
    let review = office.act(BO, &test_auto(Occasion::Review, "en"));
    assert_eq!(wrong_fields(review), ["link"]);
}

fn pass_test_text(office: &Office, text: &str) {
    let note = "This is a test that you sent yourself. Nobody else got it. The link to stop these emails is your own and works. The page for answers, offers and languages opens only from a real one.";
    let opening = format!("{note}\n\nEn español: {ORIGIN}/hello/");
    assert!(text.starts_with(&opening), "{text}");
    let rest = text.strip_prefix(&opening).unwrap();
    let (page, rest) = rest.split_once('\n').unwrap();
    let stop = Agreed::for_a_test(id(BO)).stop_token(&office.studio.secrets.root);
    assert_eq!(
        rest,
        format!(
            "\nHi Bo,\n\nYou have 3 visits on your pass. Its last day is Tuesday, January 26, so there is still time to use it.\n\nBook a class: {ORIGIN}/\n\n--\nX\n1 Pier Road\nNewport RI 02840\nUS\n\nYou get this email because you are a client of Harbour Yoga.\nStop these emails and all news and offers: {ORIGIN}/stop/{stop}\n"
        )
    );
    let look = LookAtLetter {
        token: page.to_owned(),
    };
    let input = serde_json::to_string(&look).unwrap();
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: None,
    };
    assert_eq!(
        code(office.ask::<LookAtLetter>(BO, sent)),
        ProblemCode::NotFound
    );
}

#[test]
fn a_test_shows_its_pictures() {
    let office = scene();
    with_addresses(&office);
    let files = MemoryFiles::default();
    let media = described(&office, &files, 1, "A room");
    let campaign = campaign_with(&office, vec![media.media_id.clone()]);
    assert!(office.act(BO, &test_of(&campaign, "en")).is_ok());
    let mail = Mailbox::default();
    office.post_in(0, &mail);

    let all: AutoEmails = read(office.look::<ListAutoEmails>(BO));
    let info = all
        .items
        .into_iter()
        .find(|one| one.occasion == Occasion::StayedAway)
        .unwrap();
    let change = ChangeAutoEmail {
        studio_id: id(1),
        occasion: Occasion::StayedAway,
        number: info.number,
        link: None,
        letters: info.letters,
        pictures: vec![media.media_id.clone()],
        offer: None,
        version: info.version,
    };
    assert!(office.act(BO, &change).is_ok());
    assert!(
        office
            .act(BO, &test_auto(Occasion::StayedAway, "en"))
            .is_ok()
    );
    office.post_in(0, &mail);
    let sent = mail.marketing.borrow();
    assert_eq!(sent.len(), 2);
    let token = picture_token(&office.studio.secrets.root, &media.media_id);
    let address = format!("{ORIGIN}{ADDRESS}{token}");
    for message in sent.iter() {
        let html = message.html.as_deref().unwrap();
        assert!(html.contains(&address), "{html}");
        assert!(html.contains("alt=\"A room\""), "{html}");
    }
}

#[test]
fn a_test_that_did_not_get_through_is_tried_again() {
    let office = scene();
    with_addresses(&office);
    let campaign = campaign_in_two_languages(&office);
    assert!(office.act(BO, &test_of(&campaign, "en")).is_ok());
    let mail = Mailbox::default();
    mail.outcomes
        .borrow_mut()
        .push_back(Written::Not(fault(FaultKind::Down)));
    office.post_in(0, &mail);
    assert!(mail.marketing.borrow().is_empty());
    office.post_in(1, &mail);
    assert_eq!(mail.marketing.borrow().len(), 1);
}

#[test]
fn a_test_that_waits_longer_than_ten_minutes_goes_out_to_nobody() {
    let office = scene();
    with_addresses(&office);
    let campaign = campaign_in_two_languages(&office);
    assert!(office.act(BO, &test_of(&campaign, "en")).is_ok());
    let mail = Mailbox::default();
    office.post_in(11, &mail);
    assert!(mail.marketing.borrow().is_empty());
    let dropped = "SELECT count(*) AS n FROM effects
                   WHERE kind = 'SendTestEmail' AND state = 'dropped'";
    assert_eq!(office.studio.count(dropped), 1);
}

#[test]
fn a_test_of_an_auto_email_that_is_tried_again_has_the_same_words() {
    let office = scene();
    with_addresses(&office);
    assert!(
        office
            .act(BO, &test_auto(Occasion::StayedAway, "en"))
            .is_ok()
    );
    let mail = Mailbox::default();
    mail.outcomes
        .borrow_mut()
        .push_back(Written::Maybe(fault(FaultKind::Down)));
    office.post_in(0, &mail);
    office.post_in(1, &mail);
    let sent = mail.marketing.borrow();
    assert_eq!(sent.len(), 2);
    assert!(sent[0].text.contains("/hello/"));
    assert_eq!(sent[0], sent[1]);
}

#[test]
fn a_test_is_given_up_after_ten_minutes() {
    let office = scene();
    with_addresses(&office);
    let campaign = campaign_in_two_languages(&office);
    assert!(office.act(BO, &test_of(&campaign, "en")).is_ok());
    let mail = Mailbox::default();
    let down = || Written::Not(fault(FaultKind::Down));
    mail.outcomes.borrow_mut().extend((0..30).map(|_| down()));
    office.post_in(0, &mail);
    assert_eq!(mail.outcomes.borrow().len(), 29);
    office.post_in(10, &mail);
    let dropped = "SELECT count(*) AS n FROM effects
                   WHERE kind = 'SendTestEmail' AND state = 'dropped'";
    assert_eq!(office.studio.count(dropped), 1);
    let left = mail.outcomes.borrow().len();
    office.post_in(11, &mail);
    assert_eq!(mail.outcomes.borrow().len(), left);
    assert!(mail.marketing.borrow().is_empty());
}

#[test]
fn whoever_is_kept_out_gets_no_test_that_still_waited() {
    let office = scene();
    with_addresses(&office);
    let campaign = campaign_in_two_languages(&office);
    assert!(office.act(BO, &test_of(&campaign, "en")).is_ok());
    office.studio.script(
        "INSERT INTO sign_in_blocks (person_id, reason, blocked_by, blocked_at)
         VALUES ('per_00000000020000000000000000', 'No longer', 'per_00000000010000000000000000', 0)",
    );
    let mail = Mailbox::default();
    office.post_in(0, &mail);
    assert!(mail.marketing.borrow().is_empty());
}
