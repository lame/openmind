//! Short links, from the marketer who makes one to the visitor who opens it.

use openmind_contract::links::{ChangeShortLink, CreateShortLink, ShortLinkInfo, ShortLinks};
use openmind_contract::marketing::{
    ArchiveMarketingPlan, CreateMarketingPlan, MarketingPlanCreated,
};

use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::marketing::links::{ListShortLinks, follow};

fn make(office: &Office, target: &str) -> ShortLinkInfo {
    let create = CreateShortLink {
        target: target.to_owned().into(),
        ..CreateShortLink::example()
    };
    read(office.act(ANA, &create))
}

fn leads_to(office: &Office, link: &ShortLinkInfo) -> Option<String> {
    follow(&office.studio.store, &link.code, office.now).unwrap()
}

#[test]
fn a_short_link_says_where_the_visitor_came_from() {
    let office = Office::open();
    let link = make(&office, "https://a.example");
    let tags = "utm_source=instagram&utm_medium=social";
    for (target, wanted) in [
        ("https://a.example/x", format!("https://a.example/x?{tags}")),
        (
            "https://a.example/x?day=1#top",
            format!("https://a.example/x?day=1&{tags}#top"),
        ),
        (
            "https://a.example/?utm_source=own",
            "https://a.example/?utm_source=own&utm_medium=social".to_owned(),
        ),
    ] {
        let change = ChangeShortLink {
            code: link.code.clone(),
            target: target.to_owned().into(),
        };
        assert!(office.act(ANA, &change).is_ok());
        assert_eq!(leads_to(&office, &link), Some(wanted));
    }
}

#[test]
fn it_carries_the_tag_of_its_plan_even_when_that_was_put_away() {
    let office = Office::open();
    let made = office.act(ANA, &CreateMarketingPlan::example());
    let plan_id = read::<MarketingPlanCreated>(made).plan_id;
    let create = CreateShortLink {
        plan_id: Some(plan_id.clone()),
        ..CreateShortLink::example()
    };
    let link: ShortLinkInfo = read(office.act(ANA, &create));
    let away = ArchiveMarketingPlan { plan_id };
    assert!(office.act(ANA, &away).is_ok());
    let address = leads_to(&office, &link).unwrap();
    assert!(address.ends_with("&utm_campaign=january-launch"));
}

#[test]
fn each_opening_counts_and_a_printed_link_can_lead_elsewhere() {
    let office = Office::open();
    let link = make(&office, "https://a.example/old");
    assert!(link.link.ends_with(&format!("/l/{}", link.code)));
    leads_to(&office, &link);
    let change = ChangeShortLink {
        code: link.code.clone(),
        target: "https://a.example/new".into(),
    };
    assert!(office.act(ANA, &change).is_ok());
    let address = leads_to(&office, &link).unwrap();
    assert!(address.starts_with("https://a.example/new?"));
    let links: ShortLinks = read(office.look::<ListShortLinks>(ANA));
    let clicks: Vec<_> = links.items.iter().map(|link| link.clicks).collect();
    assert_eq!(clicks, [2]);
    assert_eq!(
        follow(&office.studio.store, "nothing", office.now).unwrap(),
        None
    );
}

#[test]
fn a_link_leads_only_to_a_web_page_and_is_made_only_by_marketing() {
    let office = Office::open();
    for target in ["", "javascript:alert(1)", "http://a.example"] {
        let create = CreateShortLink {
            target: target.to_owned().into(),
            ..CreateShortLink::example()
        };
        let refused = wrong(office.act(ANA, &create));
        assert_eq!(refused.first().unwrap().0, "target", "{target}");
    }
    assert!(office.give(ANA, BO, Role::FrontDesk, None).is_ok());
    for person in [BO, CY] {
        let made = office.act(person, &CreateShortLink::example());
        assert_eq!(code(made), Some(ProblemCode::NotAllowed));
    }
    let as_a_code = CreateShortLink {
        source: "code".into(),
        medium: "code".into(),
        ..CreateShortLink::example()
    };
    assert_eq!(wrong(office.act(ANA, &as_a_code))[0].0, "source");
}
