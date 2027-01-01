//! Feature flags, from the marketer who makes one to the visitors who get it.

use std::collections::BTreeMap;

use jiff::ToSpan as _;
use openmind_contract::flags::{
    ChangeFlag, CreateFlag, FlagHistory, FlagInfo, FlagReason, FlagRules, FlagSegments, FlagState,
    FlagValues, Flags, FlagsTried, GetFlagHistory, GetSegmentKeys, ListInSegment,
    RemoveFlagSegment, SaveFlagSegment, SegmentKeys, SegmentPlace, SetFlag, SetFlagState,
};
use openmind_contract::tags::{CreateTag, TagCreated, TagPerson};
use openmind_core::flag::{Environment, FlagStep};
use openmind_core::id::{ApiGrant, Person};
use serde_json::{Value, json};

use super::office::{ANA, BO, CY, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::action::Risk;
use crate::flags::ListFlags;
use crate::flags::asking::{EvaluateFlags, TryFlags};
use crate::flags::rules::GetFlagRules;
use crate::flags::segments::ListFlagSegments;

/// Bo writes and Ana approves. Cy is a visitor, because Cy holds no role.
pub struct Site(pub Office);

pub fn steps(steps: &Value) -> Vec<FlagStep> {
    serde_json::from_value(steps.clone()).unwrap()
}

pub fn sent<Q: Query>(query: &Q, look: impl FnOnce(Sent<'_>) -> Outcome) -> Outcome {
    look(Sent {
        input: Input::Json(&serde_json::to_string(query).unwrap()),
        idempotency_key: None,
    })
}

impl Site {
    pub fn new() -> Self {
        let site = Self(Office::open());
        assert!(site.0.give(ANA, BO, Role::Marketer, None).is_ok());
        assert!(site.0.act(ANA, &CreateFlag::example()).is_ok());
        site
    }

    pub fn flag(&self, key: &str) -> FlagInfo {
        let all: Flags = read(self.0.look::<ListFlags>(BO));
        all.items.into_iter().find(|flag| flag.key == key).unwrap()
    }

    pub fn setting(&self, environment: Environment, changes: &Value) -> SetFlag {
        self.setting_of("new-heading", environment, changes)
    }

    fn setting_of(&self, key: &str, environment: Environment, changes: &Value) -> SetFlag {
        let flag = self.flag(key);
        let now = match environment {
            Environment::Live => flag.live,
            Environment::Test => flag.test,
        };
        SetFlag {
            key: key.to_owned().into(),
            environment,
            steps: steps(changes),
            note: String::new().into(),
            version: now.version,
            flag_version: flag.version,
        }
    }

    /// Sets the live one, as Ana.
    pub fn set(&self, changes: &Value) {
        let done = self.0.act(ANA, &self.setting(Environment::Live, changes));
        assert!(done.is_ok(), "{changes}: {done:?}");
    }

    fn evaluate(&self, by: u8, query: &EvaluateFlags) -> Outcome {
        sent(query, |sent| self.0.ask::<EvaluateFlags>(by, sent))
    }

    /// What a page of the site gets, by flag.
    fn given(&self, by: u8, visitor: Option<&str>, who: &Value) -> BTreeMap<String, String> {
        let query = EvaluateFlags {
            visitor: visitor.map(str::to_owned),
            who: Some(who.to_string()),
            flags: None,
            environment: Environment::Live,
        };
        let values: FlagValues = read(self.evaluate(by, &query));
        let values = values.flags.into_iter();
        values.map(|(key, value)| (key, value.variation)).collect()
    }

    pub fn heading(&self, visitor: &str, who: &Value) -> Option<String> {
        self.given(CY, Some(visitor), who).remove("new-heading")
    }

    fn save_segment(&self, by: u8, version: u32) -> Outcome {
        let segment = SaveFlagSegment {
            version,
            ..SaveFlagSegment::example()
        };
        self.0.act(by, &segment)
    }
}

fn in_segment() -> Value {
    json!({ "type": "add_rule", "rule": {
        "id": "us", "serve": { "type": "one", "variation": "on" },
        "all": [{ "is": "in_segment", "values": ["from-the-us"] }],
    }})
}

pub fn everyone(variation: &str) -> Value {
    json!({ "type": "set_otherwise", "serve": { "type": "one", "variation": variation } })
}

#[test]
fn a_flag_decides_nothing_until_it_is_set() {
    let site = Site::new();
    assert_eq!(site.heading("v", &json!({})), None);
    site.set(&json!([{ "type": "turn_on" }]));
    assert_eq!(site.heading("v", &json!({})).unwrap(), "on");
    site.set(&json!([{ "type": "turn_off" }]));
    assert_eq!(site.heading("v", &json!({})).unwrap(), "off");
}

#[test]
fn only_who_approves_changes_what_visitors_see_but_anyone_who_makes_it_turns_it_off() {
    let site = Site::new();
    let turn_on = json!([{ "type": "turn_on" }]);
    let by_bo =
        |environment, changes: &Value| code(site.0.act(BO, &site.setting(environment, changes)));
    assert_eq!(by_bo(Environment::Test, &turn_on), None);
    let refused = by_bo(Environment::Live, &turn_on);
    assert_eq!(refused, Some(ProblemCode::NotAllowed));
    site.set(&turn_on);
    assert_eq!(
        by_bo(Environment::Live, &json!([{ "type": "turn_off" }])),
        None
    );
    assert_eq!(site.heading("v", &json!({})).unwrap(), "off");
}

/// It may edit the site for Ana, who owns the studio.
pub fn agent_of_ana() -> Actor {
    Actor::Agent {
        person: id(ANA),
        roles: vec![RoleAt {
            role: HeldRole::Named(Role::Owner),
            at: Scope::Company,
        }],
        held_back: Vec::new(),
        grant: id::<ApiGrant>(1),
        scopes: vec![ApiScope::EditSite],
    }
}

#[test]
fn an_agent_sets_the_test_environment_and_only_proposes_for_the_live_one() {
    let site = Site::new();
    let agent = agent_of_ana();
    let ask = Ask {
        now: site.0.now,
        ..site.0.studio.ask(&agent)
    };
    let by_agent = |environment| {
        let command = site.setting(environment, &json!([{ "type": "turn_on" }]));
        let sent = Sent {
            input: Input::Json(&serde_json::to_string(&command).unwrap()),
            idempotency_key: Some("an-agent-pressed-it"),
        };
        code(execute::<SetFlag>(&site.0.studio.store, &ask, sent))
    };
    assert_eq!(by_agent(Environment::Live), Some(ProblemCode::NeedsPerson));
    assert_eq!(by_agent(Environment::Test), None);
    assert!(site.flag("new-heading").test.setting.is_on);
}

fn from(country: &str) -> Value {
    json!({ "visitor": { "country": country } })
}

fn name(keys: &[&str], place: SegmentPlace, until: Option<Timestamp>) -> ListInSegment {
    ListInSegment {
        keys: keys.iter().map(|&key| key.to_owned()).collect(),
        place,
        until,
        ..ListInSegment::example()
    }
}

/// Only those in the segment get the new heading.
fn with_segment() -> Site {
    let site = Site::new();
    assert!(site.save_segment(BO, 0).is_ok());
    site.set(&json!([{ "type": "turn_on" }, everyone("off"), in_segment()]));
    site
}

#[test]
fn rules_and_segments_decide_who_gets_it() {
    let site = with_segment();
    assert_eq!(site.heading("v", &from("US")).unwrap(), "on");
    assert_eq!(site.heading("v", &from("CA")).unwrap(), "off");
    let all: FlagSegments = read(site.0.look::<ListFlagSegments>(BO));
    assert_eq!(all.items.first().unwrap().used_by, ["new-heading"]);
}

#[test]
fn who_is_named_in_a_segment_counts_before_its_rules() {
    let mut site = with_segment();
    let soon = site.0.now.checked_add(1.hour()).unwrap();
    let out = name(&["a", "b"], SegmentPlace::Excluded, None);
    // A live flag uses the segment by now.
    assert_eq!(code(site.0.act(BO, &out)), Some(ProblemCode::NotAllowed));
    for named in [out, name(&["c"], SegmentPlace::Included, Some(soon))] {
        assert!(site.0.act(ANA, &named).is_ok());
    }
    assert_eq!(site.heading("a", &from("US")).unwrap(), "off");
    assert_eq!(site.heading("c", &from("CA")).unwrap(), "on");
    let back = name(&["a"], SegmentPlace::ByRules, None);
    assert!(site.0.act(ANA, &back).is_ok());
    assert_eq!(site.heading("a", &from("US")).unwrap(), "on");
    site.0.now = soon;
    assert_eq!(site.heading("c", &from("CA")).unwrap(), "off");
}

#[test]
fn a_segment_tells_whom_it_names() {
    let site = with_segment();
    let named = name(&["b", "c"], SegmentPlace::Excluded, None);
    assert!(site.0.act(ANA, &named).is_ok());
    let all: FlagSegments = read(site.0.look::<ListFlagSegments>(BO));
    let segment = all.items.first().unwrap();
    assert_eq!((segment.included, segment.excluded), (0, 2));
    let named: SegmentKeys = read(sent(&GetSegmentKeys::example(), |sent| {
        site.0.ask::<GetSegmentKeys>(BO, sent)
    }));
    let keys: Vec<_> = named.items.iter().map(|one| one.key.as_str()).collect();
    assert_eq!((keys, named.next), (vec!["b", "c"], None));
}

#[test]
fn a_segment_in_use_stays_and_changes_only_with_approval() {
    let site = Site::new();
    assert!(site.save_segment(BO, 0).is_ok());
    assert!(site.save_segment(BO, 1).is_ok());
    assert_eq!(
        code(site.save_segment(BO, 1)),
        Some(ProblemCode::ChangedMeanwhile)
    );
    site.set(&json!([in_segment()]));
    assert_eq!(
        code(site.save_segment(BO, 2)),
        Some(ProblemCode::NotAllowed)
    );
    let remove = RemoveFlagSegment {
        key: "from-the-us".into(),
        version: 2,
    };
    assert_eq!(code(site.0.act(ANA, &remove)), Some(ProblemCode::InUse));
    site.set(&json!([{ "type": "remove_rule", "rule_id": "us" }]));
    assert!(site.0.act(BO, &remove).is_ok());
}

#[test]
fn what_a_page_says_about_a_person_does_not_count() {
    let site = Site::new();
    let tag: TagCreated = read(site.0.act(ANA, &CreateTag::example()));
    let tagged = TagPerson {
        person_id: id(CY),
        tag_id: tag.tag_id,
    };
    assert!(site.0.act(ANA, &tagged).is_ok());
    let name = CreateTag::example().name;
    site.set(
        &json!([{ "type": "turn_on" }, everyone("off"), { "type": "add_rule", "rule": {
            "id": "tagged", "serve": { "type": "one", "variation": "on" },
            "all": [{ "kind": "person", "attribute": "tags", "is": "one_of", "values": [name] }],
        }}]),
    );
    assert_eq!(site.given(CY, None, &json!({}))["new-heading"], "on");
    let on_site: FlagValues = read(site.0.ask_on_site::<EvaluateFlags>(CY));
    assert_eq!(on_site.flags["new-heading"].variation, "on");
    let pretends = json!({ "person": { "key": "x", "tags": [name] } });
    assert_eq!(site.given(BO, None, &pretends)["new-heading"], "off");
}

#[test]
fn a_try_tells_why_and_needs_the_right_to_see_people() {
    let site = Site::new();
    let set = site.setting(
        Environment::Test,
        &json!([{ "type": "turn_on" }, { "type": "choose", "chosen":
            { "kind": "visitor", "key": "ana", "variation": "off" } }]),
    );
    assert!(site.0.act(BO, &set).is_ok());
    let ask = |by, who: &Value| {
        let query = TryFlags {
            environment: Environment::Test,
            who: who.to_string(),
            flags: Some("new-heading".to_owned()),
        };
        sent(&query, |sent| site.0.ask::<TryFlags>(by, sent))
    };
    let why = |who: &Value| {
        let tried: FlagsTried = read(ask(BO, who));
        tried.items.first().unwrap().why.clone()
    };
    assert_eq!(
        why(&json!({ "visitor": { "key": "ana" } })),
        FlagReason::Chosen
    );
    assert_eq!(why(&json!({})), FlagReason::Otherwise);
    let cy = json!({ "person": { "key": id::<Person>(CY) } });
    assert!(ask(ANA, &cy).is_ok());
    assert_eq!(code(ask(BO, &cy)), Some(ProblemCode::NotAllowed));
    let nobody = json!({ "person": { "key": id::<Person>(9) } });
    assert_eq!(code(ask(ANA, &nobody)), Some(ProblemCode::NotFound));
}

#[test]
fn the_history_keeps_every_setting_and_leads_back() {
    let site = Site::new();
    site.set(&json!([{ "type": "turn_on" }]));
    let before = site.flag("new-heading").live.setting;
    site.set(&json!([everyone("off")]));
    let history: FlagHistory = read(sent(&GetFlagHistory::example(), |sent| {
        site.0.ask::<GetFlagHistory>(BO, sent)
    }));
    let versions: Vec<_> = history.items.iter().map(|one| one.version).collect();
    assert_eq!(versions, [3, 2, 1]);
    let old = &history.items.get(1).unwrap().setting;
    assert_eq!(*old, before);
    site.set(&json!([{ "type": "replace", "setting": old }]));
    assert_eq!(site.heading("v", &json!({})).unwrap(), "on");
}

/// Changes what the variations of the flag are, as Bo.
fn change(site: &Site, values: &Value) -> Outcome {
    let change = ChangeFlag {
        variations: serde_json::from_value(values.clone()).unwrap(),
        version: site.flag("new-heading").version,
        ..ChangeFlag::example()
    };
    site.0.act(BO, &change)
}

#[test]
fn what_visitors_see_does_not_change_under_them() {
    let site = Site::new();
    let field = |outcome| {
        let fields = wrong(outcome).into_iter().map(|(field, _)| field);
        fields.collect::<Vec<_>>()
    };
    let (on, off) = (
        json!({ "key": "on", "value": true }),
        json!({ "key": "off", "value": false }),
    );
    let (other, more) = (
        json!({ "key": "on", "value": false }),
        json!({ "key": "no", "value": false }),
    );
    assert_eq!(field(change(&site, &json!([on, more]))), ["variations"]);
    assert!(change(&site, &json!([other, off, more])).is_ok());
    assert!(change(&site, &json!([on, off, more])).is_ok());
    let test = site.setting(Environment::Test, &json!([{ "type": "turn_on" }]));
    assert!(site.0.act(BO, &test).is_ok());
    // Nothing uses the third one now, but it could be in the history.
    assert_eq!(field(change(&site, &json!([on, off]))), ["variations"]);
    let swapped = change(&site, &json!([other, off, more]));
    assert_eq!(field(swapped), ["variations.value"]);
}

#[test]
fn values_changed_after_someone_looked_are_not_set() {
    let site = Site::new();
    let seen = site.setting(Environment::Live, &json!([{ "type": "turn_on" }]));
    let swapped = json!([{ "key": "on", "value": false }, { "key": "off", "value": true }]);
    assert!(change(&site, &swapped).is_ok());
    let refused = code(site.0.act(ANA, &seen));
    assert_eq!(refused, Some(ProblemCode::ChangedMeanwhile));
}

#[test]
fn a_flag_for_sites_is_made_only_with_approval() {
    let site = Site::new();
    let flag = |for_sites| CreateFlag {
        key: "new-footer".into(),
        for_sites,
        ..CreateFlag::example()
    };
    let refused = code(site.0.act(BO, &flag(true)));
    assert_eq!(refused, Some(ProblemCode::NotAllowed));
    assert!(site.0.act(BO, &flag(false)).is_ok());
    assert_eq!(flag(true).risk(), Risk::ReachesPeople);
    assert_eq!(flag(false).risk(), Risk::Draft);
}

#[test]
fn asking_for_one_flag_reads_the_ones_it_needs() {
    let site = with_footer();
    site.set(&json!([{ "type": "turn_on" }]));
    let query = EvaluateFlags {
        flags: Some("new-footer, nothing".to_owned()),
        ..EvaluateFlags::example()
    };
    let values: FlagValues = read(site.evaluate(CY, &query));
    let given: Vec<_> = values.flags.iter().collect();
    let [(key, value)] = given.as_slice() else {
        panic!("one flag");
    };
    assert_eq!(
        (key.as_str(), value.variation.as_str()),
        ("new-footer", "on")
    );
}

/// A second flag, `new-footer`, that needs the first one.
fn with_footer() -> Site {
    let site = Site::new();
    let other = CreateFlag {
        key: "new-footer".into(),
        ..CreateFlag::example()
    };
    assert!(site.0.act(ANA, &other).is_ok());
    let command = site.setting_of("new-footer", Environment::Live, &needs("new-heading"));
    assert!(site.0.act(ANA, &command).is_ok());
    site
}

fn needs(flag: &str) -> Value {
    json!([{ "type": "turn_on" }, { "type": "set_needs", "needs":
        [{ "flag": flag, "variation": "on" }] }])
}

#[test]
fn a_flag_can_need_another_but_not_in_a_circle() {
    let site = with_footer();
    let footer = || site.given(CY, None, &json!({})).remove("new-footer");
    assert_eq!(footer().unwrap(), "off");
    let circle = site.setting(Environment::Live, &needs("new-footer"));
    let fields = wrong(site.0.act(ANA, &circle));
    assert_eq!(fields, [("needs".to_owned(), FieldCode::WrongForm)]);
    site.set(&json!([{ "type": "turn_on" }]));
    assert_eq!(footer().unwrap(), "on");
}

#[test]
fn a_flag_that_another_needs_is_not_archived() {
    let site = with_footer();
    let archive = |key: &str| {
        let command = SetFlagState {
            key: key.to_owned().into(),
            version: site.flag(key).version,
            ..SetFlagState::example()
        };
        code(site.0.act(ANA, &command))
    };
    assert_eq!(archive("new-heading"), Some(ProblemCode::InUse));
    assert_eq!(archive("new-footer"), None);
    assert_eq!(archive("new-heading"), None);
    assert!(site.given(CY, None, &json!({})).is_empty());
    let back = |key: &str| {
        let command = SetFlagState {
            key: key.to_owned().into(),
            state: FlagState::Active,
            for_sites: true,
            version: site.flag(key).version,
        };
        code(site.0.act(ANA, &command))
    };
    // It needs the other one, which has to come back first.
    assert_eq!(back("new-footer"), Some(ProblemCode::WrongMoment));
    assert_eq!(back("new-heading"), None);
    assert_eq!(back("new-footer"), None);
}

#[test]
fn a_page_sees_only_what_is_for_pages() {
    let site = Site::new();
    site.set(&json!([{ "type": "turn_on" }]));
    let hide = SetFlagState {
        state: FlagState::Active,
        for_sites: false,
        version: 1,
        ..SetFlagState::example()
    };
    assert!(site.0.act(ANA, &hide).is_ok());
    assert!(site.given(CY, None, &json!({})).is_empty());
}

#[test]
fn a_page_that_sends_nonsense_is_told_which_field() {
    let site = Site::new();
    let with = |visitor: &str, who: &str| EvaluateFlags {
        visitor: Some(visitor.to_owned()),
        who: Some(who.to_owned()),
        ..EvaluateFlags::example()
    };
    let long = format!("{{\"visitor\":{{\"a\":\"{}\"}}}}", "x".repeat(4_000));
    for (query, field) in [
        (with("", "{}"), "visitor"),
        (with(&"v".repeat(65), "{}"), "visitor"),
        (with("v", "[]"), "who"),
        (with("v", &long), "who"),
    ] {
        let fields = wrong(site.evaluate(CY, &query));
        assert_eq!(fields, [(field.to_owned(), FieldCode::WrongForm)]);
    }
}

#[test]
fn a_flag_that_did_its_work_can_go() {
    let mut site = Site::new();
    site.set(
        &json!([{ "type": "turn_on" }, { "type": "set_otherwise", "serve": {
            "type": "gradual", "from": "off", "to": "on", "starts_at": site.0.now,
            "steps": [{ "share_bps": 5_000, "minutes": 60 }],
        }}]),
    );
    let mut can_go_after = |hours: i64| {
        site.0.now = site.0.now.checked_add(hours.hours()).unwrap();
        site.flag("new-heading").can_go
    };
    assert!(!can_go_after(0));
    assert!(!can_go_after(7 * 24));
    assert!(can_go_after(1));
    let other = CreateFlag {
        key: "new-footer".into(),
        ..CreateFlag::example()
    };
    assert!(site.0.act(ANA, &other).is_ok());
    let command = site.setting_of("new-footer", Environment::Live, &needs("new-heading"));
    assert!(site.0.act(ANA, &command).is_ok());
    assert!(!site.flag("new-heading").can_go);
}

#[test]
fn a_new_flag_must_make_sense() {
    let site = Site::new();
    let again = wrong(site.0.act(ANA, &CreateFlag::example()));
    assert_eq!(again, [("key".to_owned(), FieldCode::Taken)]);
    let odd = CreateFlag {
        key: "Not A Key".into(),
        ..CreateFlag::example()
    };
    assert_eq!(wrong(site.0.act(ANA, &odd))[0].0, "key");
    let of_text = CreateFlag {
        key: "of-text".into(),
        value_kind: openmind_core::flag::ValueKind::Text,
        ..CreateFlag::example()
    };
    let fields = wrong(site.0.act(ANA, &of_text)).into_iter();
    let fields: Vec<_> = fields.map(|(field, _)| field).collect();
    assert_eq!(fields, ["variations"]);
}

#[test]
fn a_websites_server_gets_the_rules_and_nobody_else_does() {
    let site = with_footer();
    let hidden = CreateFlag {
        key: "new-prices".into(),
        for_sites: false,
        ..CreateFlag::example()
    };
    assert!(site.0.act(ANA, &hidden).is_ok());
    let on = json!([{ "type": "turn_on" }]);
    let set = site.setting_of("new-prices", Environment::Live, &on);
    assert!(site.0.act(ANA, &set).is_ok());
    // Who works there is for us to say.
    let of_staff = json!([{ "type": "turn_on" }, { "type": "add_rule", "rule": {
        "id": "staff", "name": "Staff",
        "all": [{ "kind": "person", "attribute": "is_staff", "is": "one_of", "values": [true] }],
        "serve": { "type": "one", "variation": "on" } } }]);
    site.set(&of_staff);

    let query = GetFlagRules::example();
    for person in [CY, ANA] {
        let refused = sent(&query, |sent| site.0.ask::<GetFlagRules>(person, sent));
        assert_eq!(refused.unwrap_err().problem.code, ProblemCode::NotAllowed);
    }
    let rules: FlagRules = read(sent(&query, |sent| {
        site.0.ask_as_server::<GetFlagRules>(sent)
    }));
    let keys: Vec<_> = rules.flags.keys().map(String::as_str).collect();
    assert_eq!(keys, ["new-prices"]);
    // The footer needs the heading, which asks who signed in.
    assert_eq!(rules.asks, ["new-footer", "new-heading"]);
    let prices = rules.flags.get("new-prices").unwrap();
    assert_eq!(prices.values.get("on"), Some(&json!(true)));

    let query = EvaluateFlags {
        flags: Some("new-prices".to_owned()),
        ..EvaluateFlags::example()
    };
    let page: FlagValues = read(site.evaluate(CY, &query));
    assert!(page.flags.is_empty());
    let server: FlagValues = read(sent(&query, |sent| {
        site.0.ask_as_server::<EvaluateFlags>(sent)
    }));
    assert!(server.flags.contains_key("new-prices"));
}
