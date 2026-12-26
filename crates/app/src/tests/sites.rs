//! The studio's own websites.

use openmind_contract::sites::{
    ChangeSite, CreateSite, RemoveSite, SiteAllows, SiteCreated, SiteInfo, Sites,
};
use openmind_core::id::Site;

use super::office::{ANA, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::action::CalledFrom;
use crate::sites::ListSites;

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
        origins: origins.iter().map(|&origin| origin.to_owned()).collect(),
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
    let origins = info.origins.iter().map(|one| one.origin.clone());
    ChangeSite {
        site_id: info.site_id.clone(),
        name: info.name.clone(),
        origins: origins.collect(),
        returns: info.returns.clone(),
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
    let odd = CreateSite {
        returns: vec!["javascript:alert(1)".to_owned()],
        ..site(&[])
    };
    assert_eq!(refused(&odd), field("returns", FieldCode::WrongForm));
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
        name: "The old one".to_owned(),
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
