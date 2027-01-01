//! The studio's own websites.

use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_contract::services::CreateService;
use openmind_contract::sign_in::Token;
use openmind_contract::sites::{
    BuildState, ChangeSite, CreateSite, CreateSiteKey, EndSiteKey, RemoveSite, SetSiteBuild,
    SiteAllows, SiteCreated, SiteInfo, SiteKeyMade, Sites,
};
use openmind_core::id::Site;
use openmind_core::secret::Secret;
use openmind_ports::service::FaultKind;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

use super::cards::{no_apps, no_cards};
use super::office::{ANA, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::action::CalledFrom;
use crate::effects::{Outside, run_apps};
use crate::sites::{ListSites, serves};

/// The border of docs/design/19-site-interface.md, "What a site may call". Whoever moves it changes
/// the file, and so the change is seen.
#[test]
fn a_website_may_call_what_stands_in_the_list_and_nothing_else() {
    let mut found = String::new();
    for action in actions::all() {
        if action.facts.from == CalledFrom::StudioSites {
            found = format!("{found}{}\n", action.facts.path);
        }
    }
    let known = include_str!("on_a_site.txt");
    assert!(found == known, "on_a_site.txt should be:\n{found}");
}

fn site(origins: &[&str]) -> CreateSite {
    CreateSite {
        origins: origins.iter().map(|&origin| origin.into()).collect(),
        ..CreateSite::example()
    }
}

fn listed(office: &Office, person: u8) -> Vec<SiteInfo> {
    read::<Sites>(office.look::<ListSites>(person)).items
}

fn add(office: &Office, create: &CreateSite) -> Id<Site> {
    read::<SiteCreated>(office.act(ANA, create)).site_id
}

fn as_it_is(info: &SiteInfo) -> ChangeSite {
    let origins = info.origins.iter().map(|one| one.origin.clone().into());
    ChangeSite {
        site_id: info.site_id.clone(),
        name: info.name.clone().into(),
        origins: origins.collect(),
        returns: info.returns.iter().cloned().map(Into::into).collect(),
        allows: info.allows,
        version: info.version,
    }
}

#[test]
fn a_website_is_kept_with_its_addresses_as_a_browser_says_them() {
    let office = Office::open();
    // The instance of these tests is at https://studio.example.
    add(
        &office,
        &site(&[
            "https://WWW.studio.example/",
            "https://www.studio.example",
            "https://shop.example.org",
        ]),
    );
    let [one] = &listed(&office, ANA)[..] else {
        panic!("one website");
    };
    let origins = one.origins.iter();
    let origins: Vec<_> = origins
        .map(|one| (one.origin.as_str(), one.keeps_sign_in))
        .collect();
    assert_eq!(
        origins,
        [
            ("https://www.studio.example", true),
            ("https://shop.example.org", false),
        ]
    );
    assert_eq!(one.returns, ["https://www.example.com/thank-you"]);
}

#[test]
fn an_address_that_could_be_anyones_or_is_taken_is_refused() {
    let office = Office::open();
    let first = add(&office, &site(&["https://www.example.com"]));
    let refused = |create: &CreateSite| wrong(office.act(ANA, create));
    let field = |name: &str, code| vec![(name.to_owned(), code)];
    for (origin, code) in [
        ("https://www.example.com", FieldCode::Taken),
        ("https://filesusr.com", FieldCode::SharedAddress),
        ("https://studio.example", FieldCode::WrongForm),
        ("http://localhost:4321", FieldCode::WrongForm),
        ("null", FieldCode::WrongForm),
    ] {
        assert_eq!(
            refused(&site(&[origin])),
            field("origins", code),
            "{origin}"
        );
    }
    let many: Vec<_> = (0..11).map(|n| format!("https://a{n}.example")).collect();
    let many: Vec<_> = many.iter().map(String::as_str).collect();
    assert_eq!(refused(&site(&many)), field("origins", FieldCode::TooLong));
    for address in ["javascript:alert(1)", "https://www.example.com/#/back"] {
        let odd = CreateSite {
            returns: vec![address.to_owned().into()],
            ..site(&[])
        };
        assert_eq!(refused(&odd), field("returns", FieldCode::WrongForm));
    }
    let unknown_buyers = CreateSite {
        allows: SiteAllows {
            sign_in: false,
            payment: true,
        },
        ..site(&[])
    };
    assert_eq!(
        refused(&unknown_buyers),
        field("allows.payment", FieldCode::WrongForm)
    );
    // Free again once the first is gone.
    assert!(office.act(ANA, &RemoveSite { site_id: first }).is_ok());
    add(&office, &site(&["https://www.example.com"]));
}

#[test]
fn a_change_needs_the_version_and_keeps_its_own_addresses() {
    let office = Office::open();
    add(&office, &site(&["https://www.example.com"]));
    let was = as_it_is(&listed(&office, ANA)[0]);
    let renamed = ChangeSite {
        name: "The old one".into(),
        ..was.clone()
    };
    assert!(office.act(ANA, &renamed).is_ok());
    assert_eq!(
        code(office.act(ANA, &was)),
        Some(ProblemCode::ChangedMeanwhile)
    );
    let now = listed(&office, ANA).remove(0);
    assert_eq!((now.name.as_str(), now.version), ("The old one", 2));
    let gone = RemoveSite {
        site_id: now.site_id.clone(),
    };
    assert!(office.act(ANA, &gone).is_ok());
    assert_eq!(listed(&office, ANA), []);
    for outcome in [office.act(ANA, &gone), office.act(ANA, &as_it_is(&now))] {
        assert_eq!(code(outcome), Some(ProblemCode::NotFound));
    }
}

#[test]
fn a_website_of_one_studio_names_a_studio_that_is_there() {
    let office = Office::open();
    let of = |studio| CreateSite {
        studio_id: Some(id(studio)),
        ..site(&[])
    };
    assert!(office.act(ANA, &of(1)).is_ok());
    assert_eq!(listed(&office, ANA)[0].studio_id, Some(id(1)));
    assert_eq!(code(office.act(ANA, &of(99))), Some(ProblemCode::NotFound));
}

fn makes_a_key(office: &Office, site: &Id<Site>) -> Outcome {
    let make = CreateSiteKey {
        site_id: site.clone(),
        ..CreateSiteKey::example()
    };
    office.act(ANA, &make)
}

fn is_server(office: &Office, key: &str, origin: Option<&str>, days: i64) -> bool {
    let studio = &office.studio;
    let days = SignedDuration::from_hours(days.saturating_mul(24));
    let now = openmind_core::sign_in::after(office.now, days);
    serves(&studio.store, (key, origin), &studio.secrets.root, now).unwrap()
}

#[test]
fn the_key_of_a_server_counts_for_its_own_website_until_it_ends() {
    let office = Office::open();
    let ours = Some("https://www.example.com");
    let website = add(&office, &site(&["https://www.example.com"]));
    add(&office, &site(&["https://other.example.com"]));
    let made: SiteKeyMade = read(makes_a_key(&office, &website));
    let key = made.key.0.reveal();
    let other = Some("https://other.example.com");
    for (key, origin, days, counts) in [
        (key, ours, 0, true),
        (key, ours, 364, true),
        (key, ours, 365, false),
        // Not for another website, nor without saying for which address.
        (key, other, 0, false),
        (key, None, 0, false),
        ("osk.made-up", ours, 0, false),
    ] {
        let is_ours = is_server(&office, key, origin, days);
        assert_eq!(is_ours, counts, "{origin:?} {days}");
    }

    let shown = listed(&office, ANA).remove(0).keys;
    assert_eq!(shown[0].site_key_id, made.site_key_id);
    assert!(!shown[0].ends_soon);
    let end = EndSiteKey {
        site_key_id: made.site_key_id.clone(),
    };
    assert!(office.act(ANA, &end).is_ok());
    assert!(!is_server(&office, key, ours, 0));
    assert_eq!(listed(&office, ANA)[0].keys, []);
}

#[test]
fn a_website_has_five_keys_at_most_and_none_once_it_is_removed() {
    let office = Office::open();
    let ours = Some("https://www.example.com");
    let website = add(&office, &site(&["https://www.example.com"]));
    let made: SiteKeyMade = read(makes_a_key(&office, &website));
    for _ in 1..5 {
        assert!(makes_a_key(&office, &website).is_ok());
    }
    let sixth = makes_a_key(&office, &website);
    assert_eq!(code(sixth), Some(ProblemCode::WrongMoment));
    let gone = RemoveSite { site_id: website };
    assert!(office.act(ANA, &gone).is_ok());
    assert!(!is_server(&office, made.key.0.reveal(), ours, 0));
}

const HOOK: &str = "https://api.example.com/deploy-hooks/a1b2c3";

/// What is due then, inside and outside.
fn works_at(office: &mut Office, now: &str, websites: &SomeWebsites) {
    office.now = now.parse().unwrap();
    office.run_jobs();
    let outside = Outside {
        store: &office.studio.store,
        clock: &SetClock::at(office.now),
        pause: &SetClock::at(office.now),
        secrets: &office.studio.secrets,
        ids: &office.studio.ids,
        messages: &Mailbox::default(),
        files: &MemoryFiles::default(),
        accounts: &no_cards(),
        apps: &no_apps(),
        texting: &Phones::default(),
        videos: &VideoShelf::default(),
        rooms: &LiveHouse::default(),
        entropy: &CountedBytes::default(),
        websites,
        old_sides: &openmind_ports::moving::NoOldInstances,
        copy: None,
    };
    run_apps(outside).now_or_never().unwrap().unwrap();
}

fn sets_build(office: &Office, site_id: &Id<Site>, address: Option<&str>) -> Outcome {
    let address = address.map(|address| Token(Secret::new(address.to_owned())));
    let site_id = site_id.clone();
    office.act(ANA, &SetSiteBuild { site_id, address })
}

/// A studio whose website is built ahead.
struct Built {
    office: Office,
    site: Id<Site>,
    websites: SomeWebsites,
}

impl Built {
    fn new() -> Self {
        let office = Office::open();
        let site = add(&office, &site(&["https://www.example.com"]));
        assert!(sets_build(&office, &site, Some(HOOK)).is_ok());
        Self {
            office,
            site,
            websites: SomeWebsites::default(),
        }
    }

    /// How often its build was started by then, and how the last time went.
    fn by(&mut self, now: &str) -> (usize, Option<BuildState>) {
        works_at(&mut self.office, now, &self.websites);
        (self.websites.built.borrow().len(), self.state())
    }

    fn state(&self) -> Option<BuildState> {
        let build = listed(&self.office, ANA).remove(0).build;
        build.map(|build| build.state)
    }
}

const STARTED: Option<BuildState> = Some(BuildState::Started);

#[test]
fn the_build_of_a_website_starts_when_its_pages_would_change() {
    let mut built = Built::new();
    assert_eq!(built.state(), Some(BuildState::Waiting));
    assert_eq!(built.by("2027-01-05T14:00:10Z"), (1, STARTED));
    assert_eq!(*built.websites.built.borrow(), [HOOK]);
    assert_eq!(built.by("2027-01-05T14:20:00Z"), (1, STARTED));
    let service = CreateService::example();
    assert!(built.office.act(ANA, &service).is_ok());
    assert_eq!(built.by("2027-01-05T14:40:00Z"), (2, STARTED));
    // The days that it shows move on.
    assert_eq!(built.by("2027-01-06T14:00:00Z"), (3, STARTED));
}

#[test]
fn an_address_that_another_root_key_sealed_is_not_tried_for_ever() {
    let mut built = Built::new();
    let spoil = "UPDATE site_rebuilds SET hook_sealed = 'x'";
    built.office.studio.script(spoil);
    let failed = Some(BuildState::Failed);
    assert_eq!(built.by("2027-01-05T14:00:10Z"), (0, failed));
}

#[test]
fn a_build_that_failed_is_seen_and_one_that_was_ended_starts_no_more() {
    let mut built = Built::new();
    built.websites.faults.borrow_mut().push(FaultKind::NotFound);
    let failed = Some(BuildState::Failed);
    assert_eq!(built.by("2027-01-05T14:00:10Z"), (1, failed));
    assert!(sets_build(&built.office, &built.site, Some(HOOK)).is_ok());
    assert_eq!(built.by("2027-01-05T14:01:00Z"), (2, STARTED));
    assert!(sets_build(&built.office, &built.site, None).is_ok());
    assert_eq!(built.by("2027-01-07T14:00:00Z"), (2, None));

    let odd = sets_build(&built.office, &built.site, Some("https://10.0.0.1/hook"));
    assert_eq!(wrong(odd)[0].0, "address");
}
