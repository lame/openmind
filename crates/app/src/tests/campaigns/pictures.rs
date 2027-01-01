//! Pictures in emails to clients, and how they come and go.

use openmind_contract::auto_emails::{AutoEmailInfo, AutoEmails, ChangeAutoEmail, TurnAutoEmail};
use openmind_contract::campaigns::{CampaignCreated, CreateCampaign};
use openmind_contract::media::{ChangeMedia, MediaInfo, RemoveMedia};
use openmind_core::access::ApiScope;
use openmind_core::auto_email::Occasion;
use openmind_core::id::{Campaign, MediaItem};
use openmind_core::mail_page::{picture_token, read_picture_token};
use openmind_core::social::PeopleShown;
use openmind_testkit::files::{CLIP, MemoryFiles};

use super::super::media::picture;
use super::*;
use crate::marketing::auto_emails::ListAutoEmails;
use crate::marketing::email_pictures::{ADDRESS, find as find_picture};
use crate::marketing::media::find_file;

const ORIGIN: &str = "https://studio.example";

fn upload(office: &Office, files: &MemoryFiles, shade: u8) -> MediaInfo {
    read(office.send(files, BO, "Shade", &picture(shade)))
}

fn described(
    office: &Office,
    files: &MemoryFiles,
    shade: u8,
    alt: &str,
    people: PeopleShown,
) -> MediaInfo {
    let media = upload(office, files, shade);
    assert!(office.describe(&media, alt, people).is_ok());
    media
}

fn latest(office: &Office, media_id: &Id<MediaItem>) -> MediaInfo {
    let mut all = office.pictures().into_iter();
    all.find(|one| one.media_id == *media_id).unwrap()
}

fn huge_picture() -> Vec<u8> {
    let chunk = |name: &[u8], body: &[u8]| {
        let length = u32::try_from(body.len()).unwrap().to_be_bytes();
        [&length[..], name, body, &[0; 4]].concat()
    };
    [
        b"\x89PNG\r\n\x1a\n".to_vec(),
        chunk(b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 2, 8, 0, 0, 0, 0]),
        chunk(b"IDAT", &vec![7; 1_000_001]),
        chunk(b"IEND", b""),
    ]
    .concat()
}

fn writes(office: &Office, pictures: Vec<Id<MediaItem>>) -> Outcome {
    let create = CreateCampaign {
        audience: everyone(),
        pictures,
        ..CreateCampaign::example()
    };
    office.act(BO, &create)
}

fn campaign_with(office: &Office, pictures: Vec<Id<MediaItem>>) -> Id<Campaign> {
    read::<CampaignCreated>(writes(office, pictures)).campaign_id
}

fn wrong_fields(outcome: Outcome) -> Vec<String> {
    let fields = wrong(outcome).into_iter();
    fields.map(|(field, _)| field).collect()
}

fn remove(office: &Office, media_id: &Id<MediaItem>) -> Outcome {
    let media_id = media_id.clone();
    office.act(BO, &RemoveMedia { media_id })
}

fn auto_info(office: &Office, occasion: Occasion) -> AutoEmailInfo {
    let all: AutoEmails = read(office.look::<ListAutoEmails>(BO));
    let mut items = all.items.into_iter();
    items
        .find(|item| item.occasion == occasion)
        .expect("the occasion is shown")
}

fn change_auto(office: &Office, occasion: Occasion, pictures: Vec<Id<MediaItem>>) -> Outcome {
    let now = auto_info(office, occasion);
    let change = ChangeAutoEmail {
        studio_id: id(1),
        occasion,
        number: now.number,
        link: None,
        letters: now.letters,
        pictures,
        offer: None,
        version: now.version,
    };
    office.act(BO, &change)
}

fn turns_on(office: &Office, occasion: Occasion) -> Outcome {
    let now = auto_info(office, occasion);
    let turn = TurnAutoEmail {
        studio_id: id(1),
        occasion,
        is_on: true,
        version: now.version,
    };
    office.act(ANA, &turn)
}

fn writes_due(office: &Office, mail: &Mailbox) {
    office
        .studio
        .script("UPDATE jobs SET next_at = 0 WHERE job = 'write_to_clients'");
    office.run_jobs();
    office.post_in(0, mail);
}

fn address(office: &Office, media: &MediaInfo) -> String {
    let token = picture_token(&office.studio.secrets.root, &media.media_id);
    format!("{ORIGIN}{ADDRESS}{token}")
}

fn token(office: &Office, media: &MediaInfo) -> String {
    picture_token(&office.studio.secrets.root, &media.media_id)
}

fn agent_of(office: &Office, person: u8) -> Actor {
    let Actor::Person { id: who, roles, .. } = office.person(person) else {
        panic!("not a person");
    };
    Actor::Agent {
        person: who,
        roles,
        held_back: Vec::new(),
        grant: id(1),
        scopes: vec![ApiScope::Draft],
    }
}

fn change_alt(office: &Office, actor: &Actor, media: &MediaInfo, alt_text: &str) -> Outcome {
    let change = ChangeMedia {
        media_id: media.media_id.clone(),
        title: media.title.clone().into(),
        alt_text: alt_text.to_owned().into(),
        people: media.people,
        credit: media.credit.clone().into(),
        tags: media.tags.iter().cloned().map(Into::into).collect(),
        version: media.version,
    };
    let input = serde_json::to_string(&change).unwrap();
    let key = format!("change-alt-{}", office.studio.ids.next("alt"));
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: Some(&key),
    };
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(actor)
    };
    execute::<ChangeMedia>(&office.studio.store, &ask, sent)
}

#[test]
fn an_email_with_pictures_goes_out_with_its_text_and_a_page_in_order() {
    let office = scene();
    office.agrees(EVE, true);
    let (files, mail) = (MemoryFiles::default(), Mailbox::default());
    campaign_with(&office, Vec::new());
    assert!(office.sends(ANA, None).is_ok());
    office.post_in(0, &mail);
    let plain = mail.marketing.borrow()[0].clone();
    assert_eq!(plain.html, None);
    assert!(plain.text.contains("Hi Eve"));

    let first = described(&office, &files, 1, "First room", PeopleShown::Nobody);
    let second = described(&office, &files, 2, "Second room", PeopleShown::Nobody);
    campaign_with(
        &office,
        vec![first.media_id.clone(), second.media_id.clone()],
    );
    assert!(office.sends(ANA, None).is_ok());
    office.post_in(0, &mail);
    let sent = mail.marketing.borrow();
    assert_eq!(sent.len(), 2);
    let with = &sent[1];
    assert_eq!(with.text, plain.text);
    let html = with.html.as_deref().unwrap();
    let words = html.find("Hi Eve").unwrap();
    let above = html.find(&address(&office, &first)).unwrap();
    let below = html.find(&address(&office, &second)).unwrap();
    assert!(above < words && words < below, "{html}");
    assert!(html.contains("alt=\"First room\""));
    assert!(html.contains("alt=\"Second room\""));
}

#[test]
fn an_email_cannot_be_approved_until_its_pictures_are_described_and_agreed() {
    let office = scene();
    office.agrees(EVE, true);
    let files = MemoryFiles::default();
    let media = upload(&office, &files, 1);
    campaign_with(&office, vec![media.media_id.clone()]);
    assert_eq!(wrong_fields(office.sends(ANA, None)), ["pictures"]);

    let media = latest(&office, &media.media_id);
    assert!(
        office
            .describe(&media, "A room", PeopleShown::NotAskedYet)
            .is_ok()
    );
    assert_eq!(wrong_fields(office.sends(ANA, None)), ["pictures"]);

    let media = latest(&office, &media.media_id);
    assert!(office.describe(&media, "", PeopleShown::Nobody).is_ok());
    assert_eq!(wrong_fields(office.sends(ANA, None)), ["pictures"]);

    let media = latest(&office, &media.media_id);
    assert!(
        office
            .describe(&media, "A room", PeopleShown::Nobody)
            .is_ok()
    );
    assert!(office.sends(ANA, None).is_ok());
}

#[test]
fn pictures_that_do_not_fit_an_email_are_refused_when_it_is_written() {
    let office = scene();
    let files = MemoryFiles::default();
    let one = described(&office, &files, 1, "One", PeopleShown::Nobody);
    let mut six = Vec::new();
    for shade in [10, 11, 12, 13, 14, 15] {
        six.push(upload(&office, &files, shade).media_id);
    }
    let missing = Id::<MediaItem>::example(99);
    let bytes = huge_picture();
    let large = read::<MediaInfo>(office.send(&files, BO, "Large", &bytes));
    assert!(!large.fits_email);
    assert!(one.fits_email);
    let clip = read::<MediaInfo>(office.send_clip(&files, CLIP).1);
    let wrong_sets = [
        six,
        vec![one.media_id.clone(), one.media_id.clone()],
        vec![missing],
        vec![large.media_id],
        vec![clip.media_id],
    ];
    for pictures in wrong_sets {
        assert_eq!(wrong_fields(writes(&office, pictures)), ["pictures"]);
    }
}

#[test]
fn a_picture_is_left_out_when_its_people_change_their_mind() {
    let office = scene();
    office.agrees(EVE, true);
    let (files, mail) = (MemoryFiles::default(), Mailbox::default());
    let shown = described(&office, &files, 1, "Shown", PeopleShown::Agreed);
    let gone = described(&office, &files, 2, "Gone", PeopleShown::Agreed);
    campaign_with(&office, vec![shown.media_id.clone(), gone.media_id.clone()]);
    assert!(office.sends(ANA, None).is_ok());
    let gone_now = latest(&office, &gone.media_id);
    assert!(
        office
            .describe(&gone_now, "Gone", PeopleShown::NotAskedYet)
            .is_ok()
    );
    office.post_in(0, &mail);
    let sent = mail.marketing.borrow();
    let html = sent[0].html.as_deref().unwrap();
    assert!(html.contains(&address(&office, &shown)));
    assert!(!html.contains(&token(&office, &gone)));
    assert!(html.contains("alt=\"Shown\""));
    assert!(!html.contains("alt=\"Gone\""));
}

#[test]
fn the_address_of_a_picture_in_an_email_works_only_as_it_was_made() {
    let office = scene();
    office.agrees(EVE, true);
    let (files, mail) = (MemoryFiles::default(), Mailbox::default());
    let shown = described(&office, &files, 1, "Shown", PeopleShown::Agreed);
    let gone = described(&office, &files, 2, "Gone", PeopleShown::Agreed);
    campaign_with(&office, vec![shown.media_id.clone(), gone.media_id.clone()]);
    assert!(office.sends(ANA, None).is_ok());
    let gone_now = latest(&office, &gone.media_id);
    assert!(
        office
            .describe(&gone_now, "Gone", PeopleShown::NotAskedYet)
            .is_ok()
    );
    office.post_in(0, &mail);

    let visitor = office.studio.ask(&Actor::Visitor);
    let store = &office.studio.store;
    let shown_file = find_picture(store, &visitor, &token(&office, &shown)).unwrap();
    let bo = office.person(BO);
    let staff = office.studio.ask(&bo);
    let own = find_file(store, &staff, shown.media_id.as_str()).unwrap();
    assert_eq!(shown_file, own);
    let gone_token = token(&office, &gone);
    let refused = find_picture(store, &visitor, &gone_token).unwrap_err();
    assert_eq!(refused.problem.code, ProblemCode::NotFound);
    let forged = format!("{gone_token}x");
    let refused = find_picture(store, &visitor, &forged).unwrap_err();
    assert_eq!(refused.problem.code, ProblemCode::NotFound);
    let other = shown.media_id.as_str();
    let forged = token(&office, &gone).replace(gone.media_id.as_str(), other);
    assert_eq!(
        read_picture_token(&office.studio.secrets.root, &forged),
        None
    );
}

#[test]
fn a_picture_of_a_draft_or_a_cancelled_email_can_be_removed() {
    let office = scene();
    let files = MemoryFiles::default();
    let in_draft = described(&office, &files, 1, "Draft", PeopleShown::Nobody);
    campaign_with(&office, vec![in_draft.media_id.clone()]);
    assert_eq!(
        code(remove(&office, &in_draft.media_id)),
        ProblemCode::InUse
    );
    assert!(office.cancels().is_ok());
    assert!(remove(&office, &in_draft.media_id).is_ok());
}

#[test]
fn a_picture_of_an_email_that_went_out_can_be_removed() {
    let office = scene();
    office.agrees(EVE, true);
    let (files, mail) = (MemoryFiles::default(), Mailbox::default());
    let sent = described(&office, &files, 2, "Sent", PeopleShown::Nobody);
    campaign_with(&office, vec![sent.media_id.clone()]);
    assert!(office.sends(ANA, None).is_ok());
    assert_eq!(code(remove(&office, &sent.media_id)), ProblemCode::InUse);
    office.post_in(0, &mail);
    assert!(remove(&office, &sent.media_id).is_ok());
}

#[test]
fn a_picture_of_an_email_that_sends_itself_can_be_removed_only_after_a_change() {
    let office = scene();
    let files = MemoryFiles::default();
    let auto = described(&office, &files, 3, "Auto", PeopleShown::Nobody);
    assert!(change_auto(&office, Occasion::StayedAway, vec![auto.media_id.clone()]).is_ok());
    assert_eq!(code(remove(&office, &auto.media_id)), ProblemCode::InUse);
    assert!(change_auto(&office, Occasion::StayedAway, Vec::new()).is_ok());
    assert!(remove(&office, &auto.media_id).is_ok());
}

#[test]
fn an_email_that_sends_itself_carries_its_pictures_until_changed_without_them() {
    let office = scene();
    office.agrees(EVE, true);
    let (files, mail) = (MemoryFiles::default(), Mailbox::default());
    let media = described(&office, &files, 1, "A room", PeopleShown::Nobody);
    assert!(change_auto(&office, Occasion::StayedAway, vec![media.media_id.clone()]).is_ok());
    let kept = auto_info(&office, Occasion::StayedAway).pictures;
    assert_eq!(kept.first(), Some(&media.media_id));
    assert!(turns_on(&office, Occasion::StayedAway).is_ok());
    writes_due(&office, &mail);
    let sent = mail.marketing.borrow();
    assert_eq!(sent.len(), 1);
    let html = sent[0].html.as_deref().unwrap();
    assert!(html.contains(&address(&office, &media)));
    assert!(html.contains("alt=\"A room\""));

    assert!(change_auto(&office, Occasion::StayedAway, Vec::new()).is_ok());
    assert_eq!(
        auto_info(&office, Occasion::StayedAway).pictures,
        Vec::new()
    );
}

#[test]
fn a_picture_in_a_draft_campaign_may_be_described_by_an_agent_and_emptied() {
    let office = scene();
    let files = MemoryFiles::default();
    let media = described(&office, &files, 1, "A room", PeopleShown::Nobody);
    campaign_with(&office, vec![media.media_id.clone()]);
    let agent = agent_of(&office, BO);
    let now = latest(&office, &media.media_id);
    assert!(change_alt(&office, &agent, &now, "A brighter room").is_ok());
    let now = latest(&office, &media.media_id);
    assert_eq!(now.alt_text, "A brighter room");
    assert!(change_alt(&office, &office.person(BO), &now, "").is_ok());
    assert_eq!(latest(&office, &media.media_id).alt_text, "");
}

#[test]
fn a_picture_in_an_approved_campaign_can_only_be_improved_by_a_person() {
    let office = scene();
    let files = MemoryFiles::default();
    let media = described(&office, &files, 1, "A room", PeopleShown::Nobody);
    campaign_with(&office, vec![media.media_id.clone()]);
    assert!(office.sends(ANA, None).is_ok());
    let agent = agent_of(&office, BO);
    let now = latest(&office, &media.media_id);
    assert_eq!(
        code(change_alt(&office, &agent, &now, "A brighter room")),
        ProblemCode::NeedsPerson
    );
    assert_eq!(latest(&office, &media.media_id).alt_text, "A room");
    let now = latest(&office, &media.media_id);
    assert!(change_alt(&office, &office.person(BO), &now, "A brighter room").is_ok());
    let now = latest(&office, &media.media_id);
    assert_eq!(now.alt_text, "A brighter room");
    let emptied = change_alt(&office, &office.person(BO), &now, "");
    assert_eq!(wrong_fields(emptied), ["alt_text"]);
    assert_eq!(latest(&office, &media.media_id).alt_text, "A brighter room");
}

#[test]
fn a_picture_in_an_email_that_sends_itself_may_be_described_until_it_is_on() {
    let office = scene();
    let files = MemoryFiles::default();
    let media = described(&office, &files, 1, "A room", PeopleShown::Nobody);
    assert!(change_auto(&office, Occasion::StayedAway, vec![media.media_id.clone()]).is_ok());
    let agent = agent_of(&office, BO);
    let now = latest(&office, &media.media_id);
    assert!(change_alt(&office, &agent, &now, "A brighter room").is_ok());
    let now = latest(&office, &media.media_id);
    assert!(change_alt(&office, &office.person(BO), &now, "").is_ok());
    let now = latest(&office, &media.media_id);
    assert!(change_alt(&office, &office.person(BO), &now, "A room").is_ok());
    assert!(turns_on(&office, Occasion::StayedAway).is_ok());
    let now = latest(&office, &media.media_id);
    assert_eq!(
        code(change_alt(&office, &agent, &now, "A brighter room")),
        ProblemCode::NeedsPerson
    );
    let now = latest(&office, &media.media_id);
    assert_eq!(
        wrong_fields(change_alt(&office, &office.person(BO), &now, "")),
        ["alt_text"]
    );
}
