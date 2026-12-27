use std::collections::{BTreeMap, BTreeSet};

use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};

use super::*;
use crate::experiment::Draw;
use crate::keys::{Purpose as KeyPurpose, RootKey};

const NOW: &str = "2027-01-05T14:00:00Z";

struct Studio {
    flags: BTreeMap<String, Setting>,
    segments: BTreeMap<String, Segment>,
    listed: BTreeMap<(String, String), bool>,
    now: Timestamp,
    root: RootKey,
}

impl Studio {
    fn new(flags: &Value) -> Self {
        Self {
            flags: serde_json::from_value(flags.clone()).unwrap(),
            segments: BTreeMap::new(),
            listed: BTreeMap::new(),
            now: NOW.parse().unwrap(),
            root: RootKey::read(&"A".repeat(43)).unwrap(),
        }
    }

    fn gives(&self, who: &Value) -> String {
        self.says(who).0
    }

    fn says(&self, who: &Value) -> (String, String) {
        let who = serde_json::from_value(who.clone()).unwrap();
        let decision = Deciding::new(&who, self).decide("heading").unwrap();
        (decision.variation.to_owned(), format!("{:?}", decision.why))
    }

    /// How many of 10,000 visitors get this variation.
    fn count(&self, variation: &str) -> usize {
        let all = (0..10_000).map(|number| self.gives(&visitor(&format!("v-{number}"))));
        all.filter(|given| given == variation).count()
    }
}

impl Known for Studio {
    fn setting(&self, flag: &str) -> Option<&Setting> {
        self.flags.get(flag)
    }

    fn segment(&self, segment: &str) -> Option<&Segment> {
        self.segments.get(segment)
    }

    fn listed(&self, segment: &str, who: &Who) -> Option<bool> {
        let key = who.key(VISITOR)?;
        let place = (segment.to_owned(), key.to_owned());
        self.listed.get(&place).copied()
    }

    fn draw(&self, text: &str) -> Draw {
        Draw::of(self.root.mark(KeyPurpose::FlagDraw, text))
    }

    fn now(&self) -> Timestamp {
        self.now
    }
}

fn visitor(key: &str) -> Value {
    json!({ "visitor": { "key": key } })
}

fn one(variation: &str) -> Value {
    json!({ "type": "one", "variation": variation })
}

/// A flag that gives `new` to whoever comes from Miami, and `old` to the others.
fn heading() -> Value {
    json!({ "is_on": true, "off": "old", "otherwise": one("old"), "rules": [{
        "id": "miami", "serve": one("new"),
        "all": [{ "attribute": "city", "is": "one_of", "values": ["Miami"] }],
    }] })
}

/// Eighteen layers of ten, each of which needs all of the next layer.
#[test]
fn what_many_need_is_decided_once() {
    let mut flags = serde_json::Map::new();
    for layer in 0..18 {
        let next =
            (0..10).map(|n| json!({ "flag": format!("f{}-{n}", layer + 1), "variation": "old" }));
        let next = if layer == 17 {
            json!([])
        } else {
            next.collect()
        };
        for number in 0..10 {
            flags.insert(format!("f{layer}-{number}"), with("needs", next.clone()));
        }
    }
    let studio = Studio::new(&flags.into());
    let who = Who::default();
    let decision = Deciding::new(&who, &studio).decide("f0-0").unwrap();
    assert_eq!(decision.why, Why::Otherwise);
}

#[test]
fn chains_that_are_too_long_are_not_kept() {
    let chain = |length: usize| {
        let mut others = others();
        for number in 1..length {
            let next = format!("c{}", number + 1);
            others
                .flags
                .insert(format!("c{number}"), (has(), vec![next]));
        }
        let first = json!([{ "flag": "c1", "variation": "new" }]);
        let setting = serde_json::from_value(with("needs", first)).unwrap();
        // `other` needs this one, which makes it one more.
        check_setting("heading", &has(), &setting, &others)
    };
    assert_eq!(chain(19), [""; 0]);
    assert_eq!(chain(20), ["needs"]);
}

fn has() -> BTreeSet<String> {
    ["old", "new"].map(str::to_owned).into()
}

fn others() -> Others {
    let flags = [("other", vec!["heading"]), ("alone", vec![])];
    let flags = flags.map(|(flag, needs)| {
        let needs = needs.into_iter().map(str::to_owned).collect();
        (flag.to_owned(), (has(), needs))
    });
    Others {
        flags: flags.into(),
        segments: BTreeMap::from([
            ("members".to_owned(), vec![]),
            ("vip".to_owned(), vec!["members".to_owned()]),
        ]),
    }
}

fn check(setting: &Value) -> Vec<&'static str> {
    let setting = serde_json::from_value(setting.clone()).unwrap();
    check_setting("heading", &has(), &setting, &others())
}

/// The setting with one part of it replaced.
fn with(field: &str, value: Value) -> Value {
    let mut setting = heading();
    setting[field] = value;
    setting
}

#[test]
fn the_first_thing_that_fits_decides() {
    let mut setting = heading();
    setting["chosen"] = json!([
        { "kind": "visitor", "key": "ana", "variation": "new" },
        { "kind": "visitor", "key": "bo", "variation": "new", "until": NOW },
    ]);
    let studio = Studio::new(&json!({ "heading": setting }));
    let in_miami = json!({ "visitor": { "key": "cy", "city": "Miami" } });
    for (who, given, why) in [
        (visitor("ana"), "new", "Chosen"),
        (visitor("bo"), "old", "Otherwise"),
        (in_miami, "new", "Rule { id: \"miami\" }"),
        (json!({}), "old", "Otherwise"),
    ] {
        assert_eq!(studio.says(&who), (given.to_owned(), why.to_owned()));
    }
    let off = Studio::new(&json!({ "heading": with("is_on", json!(false)) }));
    assert_eq!(
        off.says(&visitor("ana")),
        ("old".to_owned(), "Off".to_owned())
    );
    let who = Who::default();
    assert_eq!(Deciding::new(&who, &off).decide("nothing"), None);
}

#[test]
fn a_flag_waits_for_the_flags_it_needs() {
    let mut needing = with("needs", json!([{ "flag": "shop", "variation": "new" }]));
    needing["otherwise"] = one("new");
    let given = |shop: Value| {
        let flags = json!({ "heading": needing.clone(), "shop": shop });
        Studio::new(&flags).says(&visitor("ana"))
    };
    let unmet = ("old".to_owned(), "Needs { flag: \"shop\" }".to_owned());
    assert_eq!(given(heading()), unmet);
    assert_eq!(given(with("otherwise", one("new"))).0, "new");
    // Off is off, even where it gives the variation that is asked for.
    let mut off = with("is_on", json!(false));
    off["off"] = json!("new");
    assert_eq!(given(off), unmet);
    // A loop ends, whatever it says.
    let around = with("needs", json!([{ "flag": "heading", "variation": "new" }]));
    assert_eq!(given(around), unmet);
}

#[test]
fn a_split_is_even_and_stays_until_it_is_drawn_again() {
    let shares = json!([
        { "variation": "old", "share_bps": 7000 }, { "variation": "new", "share_bps": 3000 },
    ]);
    let split = with("otherwise", json!({ "type": "split", "shares": shares }));
    let studio = Studio::new(&json!({ "heading": split }));
    assert!((2_800..=3_200).contains(&studio.count("new")));
    assert_eq!(studio.count("new"), studio.count("new"));
    assert_eq!(studio.gives(&json!({})), "old", "nobody to draw");

    let setting = &studio.flags["heading"];
    let again = apply(setting, &[FlagStep::DrawAgain], studio.now).unwrap();
    let mut anew = Studio::new(&json!({}));
    anew.flags.insert("heading".to_owned(), again);
    let moved = (0..1_000).filter(|number| {
        let who = visitor(&format!("v-{number}"));
        anew.gives(&who) != studio.gives(&who)
    });
    assert!(moved.count() > 300);
}

#[test]
fn a_household_can_be_drawn_together() {
    let by = json!({ "kind": "visitor", "attribute": "household" });
    let shares = json!([
        { "variation": "old", "share_bps": 5000 }, { "variation": "new", "share_bps": 5000 },
    ]);
    let split = with(
        "otherwise",
        json!({ "type": "split", "by": by, "shares": shares }),
    );
    let studio = Studio::new(&json!({ "heading": split }));
    for household in 0..50 {
        let of =
            |key: &str| studio.gives(&json!({ "visitor": { "key": key, "household": household } }));
        assert_eq!(of("ana"), of("bo"));
    }
}

fn gradual() -> Value {
    with(
        "otherwise",
        json!({ "type": "gradual", "from": "old", "to": "new", "starts_at": NOW, "steps": [
            { "share_bps": 1000, "minutes": 60 }, { "share_bps": 5000, "minutes": 60 },
        ] }),
    )
}

#[test]
fn a_gradual_change_grows_and_nobody_goes_back() {
    let mut studio = Studio::new(&json!({ "heading": gradual() }));
    let start = studio.now;
    let mut before = BTreeSet::new();
    for (minutes, share) in [(-1, 0), (0, 1_000), (59, 1_000), (60, 5_000), (120, 10_000)] {
        studio.now = start + SignedDuration::from_mins(minutes);
        let have_it =
            (0..10_000).filter(|number| studio.gives(&visitor(&format!("v-{number}"))) == "new");
        let have_it: BTreeSet<_> = have_it.collect();
        assert!(
            have_it.len().abs_diff(share) <= 200,
            "{minutes}: {}",
            have_it.len()
        );
        assert!(before.is_subset(&have_it));
        before = have_it;
    }
}

#[test]
fn holding_a_change_moves_nobody_and_going_back_moves_all() {
    let studio = Studio::new(&json!({ "heading": gradual() }));
    let after = |step: FlagStep| {
        let setting = apply(&studio.flags["heading"], &[step], studio.now).unwrap();
        let mut after = Studio::new(&json!({}));
        after.flags.insert("heading".to_owned(), setting);
        after
    };
    let held = after(FlagStep::Hold { rule_id: None });
    for number in 0..500 {
        let who = visitor(&format!("v-{number}"));
        assert_eq!(held.gives(&who), studio.gives(&who));
    }
    assert_eq!(held.gives(&json!({})), "old", "nobody to draw");
    let later = Studio {
        now: held.now + SignedDuration::from_hours(9),
        ..after(FlagStep::Hold { rule_id: None })
    };
    assert_eq!(later.count("new"), studio.count("new"));
    let share = |studio: &Studio, hours: i64| {
        let Serve::Gradual(gradual) = &studio.flags["heading"].otherwise else {
            panic!("no longer gradual");
        };
        gradual.share_at(studio.now + SignedDuration::from_hours(hours))
    };
    let go_on = [FlagStep::GoOn { rule_id: None }];
    let goes_on = apply(&later.flags["heading"], &go_on, later.now).unwrap();
    let mut on = Studio::new(&json!({}));
    on.flags.insert("heading".to_owned(), goes_on);
    on.now = later.now;
    for hours in 0..60 {
        assert_eq!(share(&on, hours), share(&studio, hours), "{hours}");
    }
    let back = after(FlagStep::GoBack { rule_id: None });
    assert_eq!(back.count("new"), 0);
    let not_gradual = &back.flags["heading"];
    let again = apply(not_gradual, &[FlagStep::Hold { rule_id: None }], back.now);
    assert_eq!(again, Err(NoSuchRule));
}

#[test]
fn a_change_that_waited_starts_when_it_is_made() {
    let studio = Studio::new(&json!({ "heading": with("rules", json!([])) }));
    let now = studio.now + SignedDuration::from_hours(9);
    let setting = |value: &Value| serde_json::from_value::<Setting>(value.clone()).unwrap();
    let serve = setting(&gradual()).otherwise;
    let start = |serve: &Serve| match serve {
        Serve::Gradual(gradual) => gradual.starts_at,
        Serve::One { .. } | Serve::Split { .. } => panic!("not gradual"),
    };
    let rule: Rule =
        serde_json::from_value(json!({ "id": "all", "all": [], "serve": serve })).unwrap();
    let steps = [
        FlagStep::SetOtherwise {
            serve: serve.clone(),
        },
        FlagStep::AddRule {
            rule: rule.clone(),
            place: None,
        },
    ];
    let made = apply(&studio.flags["heading"], &steps, now).unwrap();
    assert_eq!(start(&made.otherwise), now);
    assert_eq!(start(&made.rules[0].serve), now);

    // Whoever edits a change that runs already keeps its start, and a later start stays later.
    let running = apply(&studio.flags["heading"], &steps, studio.now).unwrap();
    let edits = [steps[0].clone(), FlagStep::ChangeRule { rule }];
    assert_eq!(apply(&running, &edits, now).unwrap(), running);
    let early = studio.now - SignedDuration::from_hours(1);
    let waits = apply(&studio.flags["heading"], &steps, early).unwrap();
    assert_eq!(start(&waits.otherwise), studio.now);
}

#[test]
fn a_change_that_is_held_stays_held_when_it_is_edited() {
    let studio = Studio::new(&json!({ "heading": gradual() }));
    let before = &studio.flags["heading"];
    let at = |hours| studio.now + SignedDuration::from_hours(hours);
    let stop = FlagStep::Hold { rule_id: None };
    let held = apply(before, &[stop], at(1)).unwrap();
    let edit = FlagStep::SetOtherwise {
        serve: before.otherwise.clone(),
    };
    assert_eq!(apply(&held, &[edit], at(900)).unwrap(), held);
}

#[test]
fn a_change_that_is_brought_back_begins_anew() {
    let studio = Studio::new(&json!({ "heading": gradual() }));
    let before = &studio.flags["heading"];
    let at = |hours| studio.now + SignedDuration::from_hours(hours);
    let replace = |setting: &Setting| FlagStep::Replace {
        setting: Box::new(setting.clone()),
    };
    let share = |setting: &Setting, now| match &setting.otherwise {
        Serve::Gradual(gradual) => gradual.share_at(now),
        Serve::One { .. } | Serve::Split { .. } => panic!("not gradual"),
    };
    let first = share(before, studio.now);
    let back = FlagStep::GoBack { rule_id: None };
    let ended = apply(before, &[back], at(1)).unwrap();

    let again = apply(&ended, &[replace(before)], at(900)).unwrap();
    assert_eq!(share(&again, at(900)), first);
    // It stands still where it begins, if it stood still.
    let stop = FlagStep::Hold { rule_id: None };
    let held = apply(before, &[stop], at(1)).unwrap();
    let again = apply(&ended, &[replace(&held)], at(900)).unwrap();
    assert_eq!(share(&again, at(9_000)), first);
    // One that runs here already is not touched.
    let same = apply(before, &[replace(before)], at(900)).unwrap();
    assert_eq!(&same, before);
}

#[test]
fn a_segment_is_its_lists_and_then_its_rules() {
    let clause = json!([{ "is": "in_segment", "values": ["members"] }]);
    let rule = json!([{ "id": "members", "all": clause, "serve": one("new") }]);
    let mut studio = Studio::new(&json!({ "heading": with("rules", rule) }));
    let level = json!({ "rules": [
        { "all": [{ "attribute": "level", "is": "one_of", "values": ["gold"] }] },
        { "all": [{ "attribute": "level", "is": "one_of", "values": ["silver"] }], "share_bps": 5000 },
    ] });
    let level = serde_json::from_value(level).unwrap();
    studio.segments.insert("members".to_owned(), level);
    for (name, is_in) in [("ana", true), ("bo", false)] {
        studio
            .listed
            .insert(("members".to_owned(), name.to_owned()), is_in);
    }
    let of = |key: &str, level: &str| {
        studio.gives(&json!({ "visitor": { "key": key, "level": level } }))
    };
    assert_eq!(of("ana", "none"), "new");
    assert_eq!(of("bo", "gold"), "old");
    assert_eq!(of("cy", "gold"), "new");
    assert_eq!(of("cy", "none"), "old");
    let silver = (0..1_000).filter(|number| of(&format!("v-{number}"), "silver") == "new");
    assert!((400..=600).contains(&silver.count()));
}

#[test]
fn rules_are_added_moved_changed_and_taken_away() {
    let setting: Setting = serde_json::from_value(heading()).unwrap();
    let rule = |id: &str| Rule {
        id: id.to_owned(),
        ..setting.rules[0].clone()
    };
    let steps = [
        FlagStep::AddRule {
            rule: rule("first"),
            place: Some(0),
        },
        FlagStep::AddRule {
            rule: rule("last"),
            place: None,
        },
        FlagStep::MoveRule {
            rule_id: "last".to_owned(),
            place: 1,
        },
        FlagStep::RemoveRule {
            rule_id: "miami".to_owned(),
        },
        FlagStep::ChangeRule {
            rule: Rule {
                name: "Named".to_owned(),
                ..rule("last")
            },
        },
    ];
    let now = NOW.parse().unwrap();
    let changed = apply(&setting, &steps, now).unwrap();
    let rules: Vec<_> = changed
        .rules
        .iter()
        .map(|it| (&*it.id, &*it.name))
        .collect();
    assert_eq!(rules, [("first", ""), ("last", "Named")]);
    let unknown = FlagStep::RemoveRule {
        rule_id: "nobody".to_owned(),
    };
    assert_eq!(apply(&setting, &[unknown], now), Err(NoSuchRule));
}

#[test]
fn choosing_someone_twice_keeps_the_last() {
    let setting: Setting = serde_json::from_value(heading()).unwrap();
    let choose = |variation: &str| FlagStep::Choose {
        chosen: Chosen {
            kind: "visitor".to_owned(),
            key: "ana".to_owned(),
            variation: variation.to_owned(),
            until: None,
        },
    };
    let now = NOW.parse().unwrap();
    let changed = apply(&setting, &[choose("new"), choose("old")], now).unwrap();
    assert_eq!(changed.chosen.len(), 1);
    assert_eq!(changed.chosen[0].variation, "old");
    let unchoose = FlagStep::Unchoose {
        kind: "visitor".to_owned(),
        key: "ana".to_owned(),
    };
    assert_eq!(apply(&changed, &[unchoose], now), Ok(setting));
}

#[test]
fn a_setting_is_checked_before_it_is_kept() {
    assert_eq!(check(&heading()), [""; 0]);
    assert_eq!(check(&gradual()), [""; 0]);
    let share = |variation: &str, share: u16| json!({ "variation": variation, "share_bps": share });
    let split = |shares: Value| json!({ "type": "split", "shares": shares });
    let steps = |steps: Value| json!({ "type": "gradual", "from": "old", "to": "new", "starts_at": NOW, "steps": steps });
    for (field, value, wrong) in [
        ("off", json!("blue"), "off"),
        ("otherwise", one("blue"), "otherwise"),
        (
            "otherwise",
            split(json!([share("old", 5_000)])),
            "otherwise",
        ),
        (
            "otherwise",
            split(json!([share("old", 5_000), share("old", 5_000)])),
            "otherwise",
        ),
        ("otherwise", steps(json!([])), "otherwise"),
        (
            "otherwise",
            steps(json!([{ "share_bps": 5000, "minutes": 1 }, { "share_bps": 100, "minutes": 1 }])),
            "otherwise",
        ),
    ] {
        assert_eq!(check(&with(field, value.clone())), [wrong], "{value}");
    }
}

#[test]
fn a_setting_points_only_to_what_is_there() {
    let asks = |clause: Value| json!([{ "id": "a", "all": [clause], "serve": one("new") }]);
    for (field, value, wrong) in [
        (
            "needs",
            json!([{ "flag": "nothing", "variation": "new" }]),
            "needs",
        ),
        (
            "needs",
            json!([{ "flag": "alone", "variation": "blue" }]),
            "needs",
        ),
        (
            "needs",
            json!([{ "flag": "other", "variation": "new" }]),
            "needs",
        ),
        (
            "needs",
            json!([{ "flag": "heading", "variation": "new" }]),
            "needs",
        ),
        (
            "chosen",
            json!([{ "kind": "visitor", "key": "", "variation": "new" }]),
            "chosen",
        ),
        (
            "rules",
            json!([{ "id": "a", "all": [], "serve": one("new") }]),
            "rules.all",
        ),
        (
            "rules",
            asks(json!({ "attribute": "", "is": "one_of", "values": ["a"] })),
            "rules.all",
        ),
        (
            "rules",
            asks(json!({ "attribute": "a", "is": "matches", "values": ["("] })),
            "rules.all",
        ),
        (
            "rules",
            asks(json!({ "is": "in_segment", "values": ["nobody"] })),
            "rules.all",
        ),
        (
            "rules",
            asks(json!({ "attribute": "a", "is": "less", "values": ["1"] })),
            "rules.all",
        ),
    ] {
        assert_eq!(check(&with(field, value.clone())), [wrong], "{value}");
    }
    let known = asks(json!({ "is": "in_segment", "values": ["vip"] }));
    assert_eq!(check(&with("rules", known)), [""; 0]);
    let twice = json!([heading()["rules"][0], heading()["rules"][0]]);
    assert_eq!(check(&with("rules", twice)), ["rules"]);
}

#[test]
fn values_are_of_the_kind_of_the_flag() {
    let check = |kind, values: [Value; 2]| {
        let named = values.into_iter().zip(["a", "b"]);
        let variations: Vec<_> = named
            .map(|(value, key)| Variation {
                key: key.to_owned(),
                name: String::new(),
                value,
            })
            .collect();
        check_variations(kind, &variations)
    };
    assert_eq!(
        check(ValueKind::Switch, [json!(true), json!(false)]),
        [""; 0]
    );
    assert_eq!(check(ValueKind::Number, [json!(1), json!(2.5)]), [""; 0]);
    assert_eq!(
        check(ValueKind::Data, [json!({ "a": 1 }), json!(null)]),
        [""; 0]
    );
    let mixed = check(ValueKind::Text, [json!("a"), json!(1)]);
    assert_eq!(mixed, ["variations.value"]);
    assert_eq!(check_variations(ValueKind::Data, &[]), ["variations"]);
}

#[test]
fn segments_do_not_ask_for_each_other_in_a_loop() {
    let asks = |name: &str| -> Segment {
        let clause = json!({ "is": "in_segment", "values": [name] });
        serde_json::from_value(json!({ "rules": [{ "all": [clause] }] })).unwrap()
    };
    assert_eq!(check_segment("new", &asks("vip"), &others()), [""; 0]);
    assert_eq!(check_segment("members", &asks("vip"), &others()), ["rules"]);
    assert_eq!(check_segment("vip", &asks("vip"), &others()), ["rules"]);
    let lost = check_segment("new", &asks("nobody"), &others());
    assert_eq!(lost, ["rules.all"]);
}

#[test]
fn a_new_flag_is_off_and_a_finished_one_says_so() {
    let variation = |key: &str, value: Value| Variation {
        key: key.to_owned(),
        name: String::new(),
        value,
    };
    let switch = [variation("on", json!(true)), variation("off", json!(false))];
    let first = Setting::first(&switch).unwrap();
    assert_eq!((first.is_on, first.off.as_str()), (false, "off"));
    let now: Timestamp = NOW.parse().unwrap();
    assert_eq!(first.same_for_all(now), Some("off"));
    let on = apply(&first, &[FlagStep::TurnOn], now).unwrap();
    assert_eq!(on.same_for_all(now), Some("on"));

    let read = |setting: Value| serde_json::from_value::<Setting>(setting).unwrap();
    assert_eq!(read(heading()).same_for_all(now), None);
    let mut change = gradual();
    change["rules"] = json!([]);
    let change = read(change);
    assert_eq!(change.same_for_all(now), None);
    let done = now + SignedDuration::from_hours(2);
    assert_eq!(change.same_for_all(done), Some("new"));
    assert_eq!(change.names(), ["old", "old", "new"]);
}

#[test]
fn a_group_is_never_one_person() {
    let by = |attribute: &str| By {
        attribute: Some(attribute.to_owned()),
        ..By::default()
    };
    for names in [
        "key",
        "Email",
        "user_email",
        "userEmail",
        "full-name",
        "/email",
        "id",
    ] {
        assert!(by(names).names_someone(), "{names}");
    }
    assert!(By::default().names_someone());
    for says in ["country", "level", "has_pass", "video"] {
        assert!(!by(says).names_someone(), "{says}");
    }
    let who: Who = serde_json::from_value(json!({ "visitor": {
        "key": "x", "from": "ana@example.com", "call": "+1 555 010 0199", "country": "US",
    }}))
    .unwrap();
    let said = ["from", "call", "country"].map(|name| who.says(&by(name)));
    assert_eq!(said, [None, None, Some("US".to_owned())]);
}
