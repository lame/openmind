//! What the old system answered about places and clients, compared with what we would have said.
//! Nothing here reads a clock or a database.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::FutureUses;
use super::plan::Fetched;
use crate::id::{Id, Person};

/// An answer older than this is taken and not compared.
pub const OLDEST: SignedDuration = SignedDuration::from_mins(10);
/// One further ahead than this is taken and not compared.
pub const AHEAD: SignedDuration = SignedDuration::from_mins(1);
/// How long an id of the old system may be.
pub const LONGEST_ID: usize = 64;
/// How many classes one answer may name.
pub const MOST_CLASSES: usize = 200;
/// How many passes one answer may name.
pub const MOST_PASSES: usize = 100;

/// What the website's server says that the old system answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OldAnswer {
    /// When the old system answered.
    #[schemars(with = "String")]
    pub at: Timestamp,
    pub said: OldSaid,
}

/// What it answered, in the words of the old system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum OldSaid {
    Places {
        #[schemars(length(max = 200))]
        classes: Vec<OldPlaceLeft>,
    },
    Client {
        #[schemars(length(max = 64))]
        client_id: String,
        /// Only classes that start before this moment.
        #[schemars(with = "String")]
        classes_until: Timestamp,
        /// Only passes bought or started on or after this day.
        #[schemars(with = "String")]
        passes_since: Date,
        #[schemars(length(max = 200))]
        classes: Vec<String>,
        #[schemars(length(max = 100))]
        passes: Vec<OldPassLeft>,
    },
}

/// One class with the places that the old system said it has left.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OldPlaceLeft {
    #[schemars(length(max = 64))]
    pub class_id: String,
    pub left: u32,
}

/// One pass with the visits that the old system said it has left. `None`: without a limit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OldPassLeft {
    #[schemars(length(max = 64))]
    pub pass_id: String,
    pub left: Option<u32>,
}

impl OldAnswer {
    /// Whether the answer has the limits of its shape.
    pub fn is_well_formed(&self) -> bool {
        match &self.said {
            OldSaid::Places { classes } => {
                classes.len() <= MOST_CLASSES
                    && classes.iter().all(|one| is_well_formed_id(&one.class_id))
            }
            OldSaid::Client {
                client_id,
                classes,
                passes,
                ..
            } => {
                is_well_formed_id(client_id)
                    && classes.len() <= MOST_CLASSES
                    && classes.iter().all(|one| is_well_formed_id(one))
                    && passes.len() <= MOST_PASSES
                    && passes.iter().all(|one| is_well_formed_id(&one.pass_id))
            }
        }
    }
}

fn is_well_formed_id(id: &str) -> bool {
    id.chars().count() <= LONGEST_ID
}

/// Whether an answer was about the places of classes or about one client.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SaidKind {
    Places,
    Client,
}

/// One side of a comparison.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SaidSide {
    Places {
        left: u32,
    },
    Client {
        /// The class numbers that are still to come.
        classes: Vec<String>,
        passes: Vec<SaidPass>,
    },
}

/// One pass in a side of a comparison. `None`: without a limit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaidPass {
    pub pass_id: String,
    pub left: Option<u32>,
}

/// The visits left of each pass, by its id there. `None`: without a limit.
pub type PassLefts = BTreeMap<String, Option<u32>>;

/// Which class, or which client, a difference is about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SaidAbout {
    Class {
        name: String,
        #[schemars(with = "String")]
        starts_at: Timestamp,
    },
    Client {
        person_id: Id<Person>,
        person_name: String,
    },
}

/// How many were compared, and how many differed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Tally {
    pub compared: u32,
    pub differ: u32,
}

/// Whether a moment that the old system answered is close enough to compare.
pub fn is_in_time(said_at: Timestamp, now: Timestamp) -> bool {
    let is_old = now.checked_sub(OLDEST).is_ok_and(|from| said_at < from);
    let is_ahead = now.checked_add(AHEAD).is_ok_and(|to| said_at > to);
    !is_old && !is_ahead
}

/// Whether a class that starts at this moment is still to come at `now`. Instants, not local days,
/// so a clock change does not move it.
pub fn is_still_to_come(starts_at: Timestamp, now: Timestamp) -> bool {
    starts_at > now
}

/// Whether a class that starts at this moment is one that the old system names.
pub fn is_in_class_window(starts_at: Timestamp, until: Timestamp) -> bool {
    starts_at < until
}

/// Whether a pass of ours is one that the old system names: bought, else started, on or after
/// `since`. A pass whose day is not known is left out.
pub fn is_in_pass_window(bought: Option<Date>, starts: Option<Date>, since: Date) -> bool {
    bought.or(starts).is_some_and(|day| day >= since)
}

/// Whether an answer at this moment is the newer one to keep.
pub fn is_newer(at: Timestamp, kept: Option<Timestamp>) -> bool {
    kept.is_none_or(|kept| at >= kept)
}

/// The visits left of a pass as the old system says them. One that takes the visits of coming
/// bookings later still counts those that are taken off here already.
pub fn left_as_said(left: Option<u32>, held: u32, future_uses: FutureUses) -> Option<u32> {
    match (left, future_uses) {
        (None, _) => None,
        (Some(left), FutureUses::AlreadyTaken) => Some(left),
        (Some(left), FutureUses::NotYet) => Some(left.saturating_add(held)),
    }
}

/// The moment since which a row differs without a break. `None` when it does not differ now.
pub fn differs_since(
    was: Option<(bool, Option<Timestamp>)>,
    differs: bool,
    at: Timestamp,
) -> Option<Timestamp> {
    if !differs {
        return None;
    }
    match was {
        Some((true, Some(since))) => Some(since),
        _ => Some(at),
    }
}

/// When the last reading that covered a class or a client began. `None`: nothing was read yet.
pub fn reading_began(fetched: Option<&Fetched>, class: Option<&str>) -> Option<Timestamp> {
    let fetched = fetched?;
    let daily = fetched.began_at.unwrap_or(fetched.at);
    let quick = fetched
        .soon
        .as_ref()
        .filter(|soon| class.is_some_and(|class| soon.classes.iter().any(|id| id == class)))
        .map(|soon| soon.began_at);
    Some(quick.map_or(daily, |quick| quick.max(daily)))
}

/// Whether a notice heard at that moment still waits for a reading that covered it.
pub fn waits_for_reading(
    fetched: Option<&Fetched>,
    class: Option<&str>,
    heard_at: Timestamp,
) -> bool {
    reading_began(fetched, class).is_none_or(|began| heard_at > began)
}

/// Whether any of these notices still waits for a reading. Each has the class it speaks of, if any.
pub fn is_skipped(fetched: Option<&Fetched>, heard: &[(Option<String>, Timestamp)]) -> bool {
    heard
        .iter()
        .any(|(class, at)| waits_for_reading(fetched, class.as_deref(), *at))
}

/// What became of one class in an answer about places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceCheck {
    /// A notice of the class still waits for a reading.
    Skipped { class_id: String },
    /// The class is not known here, or it is over or has begun.
    Unknown { class_id: String },
    Compared {
        class_id: String,
        theirs: u32,
        ours: u32,
        differs: bool,
    },
}

/// Compares an answer about places, one class after the other. `ours` has only the classes that are
/// known here and still to come, with the places left. `skipped` has those with a waiting notice.
pub fn compare_places(
    said: &[OldPlaceLeft],
    ours: &BTreeMap<String, u32>,
    skipped: &BTreeSet<String>,
) -> Vec<PlaceCheck> {
    said.iter()
        .map(|one| {
            let class_id = one.class_id.clone();
            if skipped.contains(&class_id) {
                return PlaceCheck::Skipped { class_id };
            }
            let Some(left) = ours.get(&class_id).copied() else {
                return PlaceCheck::Unknown { class_id };
            };
            PlaceCheck::Compared {
                class_id,
                theirs: one.left,
                ours: left,
                differs: one.left != left,
            }
        })
        .collect()
}

/// Where a class that the old system names stands here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassHere {
    /// It is known here and still to come.
    Coming,
    /// It is known here and already past.
    Past,
    /// Its line of business changed over, so it is not compared.
    Moved,
    /// We know no such class.
    Unknown,
}

/// What became of an answer about a client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClientCheck {
    /// The old system named a class that we do not know at all.
    Unknown,
    Compared {
        theirs: SaidSide,
        ours: SaidSide,
        differs: bool,
    },
}

/// Compares an answer about a client. `class_here` tells of each old class number that it names
/// where it stands here. `our_classes` are the old class numbers of their coming bookings here.
/// `passes` are the passes named by the old system and the passes of ours, each with the visits
/// left. `None`: passes are not compared, only classes.
pub fn compare_client(
    classes: &[String],
    passes: Option<(&[OldPassLeft], &PassLefts)>,
    class_here: &BTreeMap<String, ClassHere>,
    our_classes: &BTreeSet<String>,
) -> ClientCheck {
    let mut theirs_classes = BTreeSet::new();
    for class_id in classes {
        match class_here
            .get(class_id)
            .copied()
            .unwrap_or(ClassHere::Unknown)
        {
            ClassHere::Unknown => return ClientCheck::Unknown,
            ClassHere::Past | ClassHere::Moved => {}
            ClassHere::Coming => {
                theirs_classes.insert(class_id.clone());
            }
        }
    }
    let (theirs_passes, our_passes) = match passes {
        Some((said, ours)) => compared_passes(said, ours),
        None => (BTreeMap::new(), BTreeMap::new()),
    };
    let theirs = client_side(theirs_classes, theirs_passes);
    let ours = client_side(our_classes.clone(), our_passes);
    let differs = theirs != ours;
    ClientCheck::Compared {
        theirs,
        ours,
        differs,
    }
}

/// When only classes were compared, keeps a difference in passes that the kept answer had, so it
/// does not vanish. If the kept answer had no difference in passes, nothing is added.
pub fn keep_pass_difference(
    (theirs, ours, differs): (SaidSide, SaidSide, bool),
    kept: Option<(&SaidSide, &SaidSide)>,
) -> (SaidSide, SaidSide, bool) {
    let Some((kept_theirs, kept_ours)) = kept else {
        return (theirs, ours, differs);
    };
    let kept_theirs = passes_of(kept_theirs);
    let kept_ours = passes_of(kept_ours);
    if kept_theirs == kept_ours {
        return (theirs, ours, differs);
    }
    (
        with_passes(theirs, kept_theirs),
        with_passes(ours, kept_ours),
        true,
    )
}

fn passes_of(side: &SaidSide) -> PassLefts {
    match side {
        SaidSide::Client { passes, .. } => {
            pass_map(passes.iter().map(|one| (one.pass_id.clone(), one.left)))
        }
        SaidSide::Places { .. } => BTreeMap::new(),
    }
}

fn with_passes(side: SaidSide, passes: PassLefts) -> SaidSide {
    match side {
        SaidSide::Client { classes, .. } => client_side(classes.into_iter().collect(), passes),
        other @ SaidSide::Places { .. } => other,
    }
}

/// The passes of both sides that can be compared. A pass that the old system names and that we do
/// not have here is left out of both sides. A pass of ours with visits left that they do not name
/// is only ours.
fn compared_passes(said: &[OldPassLeft], our_passes: &PassLefts) -> (PassLefts, PassLefts) {
    let theirs_all = pass_map(said.iter().map(|one| (one.pass_id.clone(), one.left)));
    let mut theirs = BTreeMap::new();
    let mut ours = BTreeMap::new();
    for (pass_id, left) in theirs_all {
        if let Some(our_left) = our_passes.get(&pass_id) {
            theirs.insert(pass_id.clone(), left);
            ours.insert(pass_id, *our_left);
        }
    }
    for (pass_id, left) in our_passes {
        let is_extras = left.is_none_or(|left| left > 0);
        if is_extras && !theirs.contains_key(pass_id) {
            ours.insert(pass_id.clone(), *left);
        }
    }
    (theirs, ours)
}

fn pass_map(passes: impl Iterator<Item = (String, Option<u32>)>) -> BTreeMap<String, Option<u32>> {
    passes.collect()
}

fn client_side(classes: BTreeSet<String>, passes: BTreeMap<String, Option<u32>>) -> SaidSide {
    let passes = passes
        .into_iter()
        .map(|(pass_id, left)| SaidPass { pass_id, left })
        .collect();
    SaidSide::Client {
        classes: classes.into_iter().collect(),
        passes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::FutureUses;
    use crate::import::plan::Soon;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn said(json: &str) -> OldAnswer {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn the_shape_refuses_what_none_says_and_too_much() {
        let good = said(
            r#"{"at":"2027-01-05T13:00:00Z","said":{"type":"places",
                "classes":[{"class_id":"8","left":4}]}}"#,
        );
        assert!(good.is_well_formed());
        let extra = r#"{"at":"2027-01-05T13:00:00Z","said":{"type":"places",
            "classes":[{"class_id":"8","left":4}],"more":1}}"#;
        assert!(serde_json::from_str::<OldAnswer>(extra).is_err());
        let long = "x".repeat(LONGEST_ID + 1);
        let bad = said(&format!(
            r#"{{"at":"2027-01-05T13:00:00Z","said":{{"type":"client",
                "client_id":"{long}","classes_until":"2027-01-06T00:00:00Z",
                "passes_since":"2026-01-01","classes":[],"passes":[]}}}}"#
        ));
        assert!(!bad.is_well_formed());
        let many: Vec<_> = (0..=MOST_CLASSES)
            .map(|n| format!(r#"{{"class_id":"{n}","left":0}}"#))
            .collect();
        let too_many = said(&format!(
            r#"{{"at":"2027-01-05T13:00:00Z","said":{{"type":"places",
                "classes":[{}]}}}}"#,
            many.join(",")
        ));
        assert!(!too_many.is_well_formed());
    }

    #[test]
    fn an_answer_must_be_near_our_clock() {
        let now = at("2027-01-05T13:00:00Z");
        assert!(is_in_time(at("2027-01-05T12:50:00Z"), now));
        assert!(!is_in_time(at("2027-01-05T12:49:59Z"), now));
        assert!(is_in_time(at("2027-01-05T13:01:00Z"), now));
        assert!(!is_in_time(at("2027-01-05T13:01:01Z"), now));
    }

    #[test]
    fn places_compare_and_unknown_or_past_ones_are_not_kept() {
        let ours = BTreeMap::from([("7".to_owned(), 3), ("8".to_owned(), 4)]);
        let said = [
            OldPlaceLeft {
                class_id: "7".to_owned(),
                left: 3,
            },
            OldPlaceLeft {
                class_id: "8".to_owned(),
                left: 2,
            },
            OldPlaceLeft {
                class_id: "9".to_owned(),
                left: 5,
            },
        ];
        let checks = compare_places(&said, &ours, &BTreeSet::new());
        assert_eq!(
            checks,
            [
                PlaceCheck::Compared {
                    class_id: "7".to_owned(),
                    theirs: 3,
                    ours: 3,
                    differs: false
                },
                PlaceCheck::Compared {
                    class_id: "8".to_owned(),
                    theirs: 2,
                    ours: 4,
                    differs: true
                },
                PlaceCheck::Unknown {
                    class_id: "9".to_owned()
                }
            ]
        );
    }

    #[test]
    fn a_pending_notice_skips_a_class_places() {
        let ours = BTreeMap::from([("8".to_owned(), 4)]);
        let said = [OldPlaceLeft {
            class_id: "8".to_owned(),
            left: 4,
        }];
        let skipped = BTreeSet::from(["8".to_owned()]);
        assert_eq!(
            compare_places(&said, &ours, &skipped),
            [PlaceCheck::Skipped {
                class_id: "8".to_owned()
            }]
        );
    }

    #[test]
    fn clients_compare_classes_and_passes() {
        let mut here = BTreeMap::new();
        here.insert("7".to_owned(), ClassHere::Coming);
        here.insert("8".to_owned(), ClassHere::Coming);
        here.insert("6".to_owned(), ClassHere::Past);
        let old_classes = ["6".to_owned(), "7".to_owned(), "8".to_owned()];
        let old_passes = [OldPassLeft {
            pass_id: "55".to_owned(),
            left: Some(6),
        }];
        let our_classes = BTreeSet::from(["7".to_owned(), "8".to_owned()]);
        let our_passes = BTreeMap::from([("55".to_owned(), Some(6))]);
        let same = compare_client(
            &old_classes,
            Some((&old_passes, &our_passes)),
            &here,
            &our_classes,
        );
        assert_eq!(
            same,
            ClientCheck::Compared {
                theirs: SaidSide::Client {
                    classes: vec!["7".to_owned(), "8".to_owned()],
                    passes: vec![SaidPass {
                        pass_id: "55".to_owned(),
                        left: Some(6)
                    }],
                },
                ours: SaidSide::Client {
                    classes: vec!["7".to_owned(), "8".to_owned()],
                    passes: vec![SaidPass {
                        pass_id: "55".to_owned(),
                        left: Some(6)
                    }],
                },
                differs: false,
            }
        );
        let different = compare_client(
            &old_classes,
            Some((&old_passes, &our_passes)),
            &here,
            &BTreeSet::from(["7".to_owned()]),
        );
        let ClientCheck::Compared { differs, .. } = different else {
            panic!("{different:?}");
        };
        assert!(differs);
    }

    #[test]
    fn a_class_we_do_not_know_makes_a_client_unknown() {
        let here = BTreeMap::from([("7".to_owned(), ClassHere::Coming)]);
        let check = compare_client(
            &["7".to_owned(), "99".to_owned()],
            Some((&[], &BTreeMap::new())),
            &here,
            &BTreeSet::from(["7".to_owned()]),
        );
        assert_eq!(check, ClientCheck::Unknown);
    }

    #[test]
    fn a_named_pass_that_we_do_not_know_is_left_out_of_both_sides() {
        let here = BTreeMap::new();
        let check = compare_client(
            &[],
            Some((
                &[OldPassLeft {
                    pass_id: "55".to_owned(),
                    left: Some(6),
                }],
                &BTreeMap::new(),
            )),
            &here,
            &BTreeSet::new(),
        );
        assert_eq!(
            check,
            ClientCheck::Compared {
                theirs: SaidSide::Client {
                    classes: Vec::new(),
                    passes: Vec::new(),
                },
                ours: SaidSide::Client {
                    classes: Vec::new(),
                    passes: Vec::new(),
                },
                differs: false,
            }
        );
    }

    #[test]
    fn a_pass_of_the_import_with_visits_left_that_they_do_not_name_differs() {
        let here = BTreeMap::new();
        let check = compare_client(
            &[],
            Some((
                &[],
                &BTreeMap::from([("55".to_owned(), Some(6)), ("56".to_owned(), Some(0))]),
            )),
            &here,
            &BTreeSet::new(),
        );
        let ClientCheck::Compared {
            theirs,
            ours,
            differs,
        } = check
        else {
            panic!("{check:?}");
        };
        assert!(differs);
        assert_eq!(
            theirs,
            SaidSide::Client {
                classes: Vec::new(),
                passes: Vec::new()
            }
        );
        assert_eq!(
            ours,
            SaidSide::Client {
                classes: Vec::new(),
                passes: vec![SaidPass {
                    pass_id: "55".to_owned(),
                    left: Some(6)
                }]
            }
        );
    }

    #[test]
    fn passes_can_be_left_out_of_both_sides_while_classes_still_compare() {
        let here = BTreeMap::from([("7".to_owned(), ClassHere::Coming)]);
        let check = compare_client(
            &["7".to_owned()],
            None,
            &here,
            &BTreeSet::from(["7".to_owned()]),
        );
        assert_eq!(
            check,
            ClientCheck::Compared {
                theirs: SaidSide::Client {
                    classes: vec!["7".to_owned()],
                    passes: Vec::new(),
                },
                ours: SaidSide::Client {
                    classes: vec!["7".to_owned()],
                    passes: Vec::new(),
                },
                differs: false,
            }
        );
        let different = compare_client(
            &["7".to_owned()],
            None,
            &here,
            &BTreeSet::from(["8".to_owned()]),
        );
        assert!(matches!(
            different,
            ClientCheck::Compared { differs: true, .. }
        ));
    }

    #[test]
    fn a_class_and_a_pass_have_their_windows() {
        let starts_at = at("2027-01-06T23:00:00Z");
        let until = at("2027-01-06T22:00:00Z");
        assert!(!is_in_class_window(starts_at, until));
        assert!(is_in_class_window(starts_at, at("2027-01-07T00:00:00Z")));
        let since: Date = "2027-01-01".parse().unwrap();
        let later: Date = "2027-01-02".parse().unwrap();
        let earlier: Date = "2026-12-31".parse().unwrap();
        assert!(is_in_pass_window(Some(later), None, since));
        assert!(!is_in_pass_window(Some(earlier), None, since));
        // The start day counts when the bought day is not known.
        assert!(is_in_pass_window(None, Some(later), since));
        assert!(!is_in_pass_window(None, Some(earlier), since));
        assert!(!is_in_pass_window(None, None, since));
    }

    fn side(classes: &[&str], named: bool, left: Option<u32>) -> SaidSide {
        let passes = if named {
            vec![SaidPass {
                pass_id: "55".to_owned(),
                left,
            }]
        } else {
            Vec::new()
        };
        SaidSide::Client {
            classes: classes.iter().map(|id| (*id).to_owned()).collect(),
            passes,
        }
    }

    #[test]
    fn a_pass_difference_stays_when_only_classes_are_compared() {
        let kept_theirs = side(&["7"], true, Some(6));
        let kept_ours = side(&["7"], true, Some(7));
        let theirs = side(&["7", "8"], false, None);
        let ours = theirs.clone();
        let (found_theirs, found_ours, differs) = keep_pass_difference(
            (theirs.clone(), ours.clone(), false),
            Some((&kept_theirs, &kept_ours)),
        );
        assert!(differs);
        assert_eq!(found_theirs, side(&["7", "8"], true, Some(6)));
        assert_eq!(found_ours, side(&["7", "8"], true, Some(7)));
        let same_theirs = side(&["7"], true, Some(7));
        let same_ours = same_theirs.clone();
        let (found_theirs, found_ours, differs) = keep_pass_difference(
            (theirs.clone(), ours.clone(), false),
            Some((&same_theirs, &same_ours)),
        );
        assert!(!differs);
        assert_eq!(found_theirs, theirs);
        assert_eq!(found_ours, ours);
        let (found_theirs, found_ours, differs) =
            keep_pass_difference((theirs.clone(), ours.clone(), true), None);
        assert!(differs);
        assert_eq!(found_theirs, theirs);
        assert_eq!(found_ours, ours);
    }

    fn fetched(daily: &str, soon: Option<(&str, &str, Vec<&str>)>) -> Fetched {
        let soon = soon.map(|(ended, began, classes)| Soon {
            at: at(ended),
            began_at: at(began),
            round: 2,
            classes: classes.into_iter().map(str::to_owned).collect(),
            left: Vec::new(),
            goes_on: true,
            day: "2027-01-05".parse().unwrap(),
            asked: 0,
            is_over: false,
            stopped: false,
        });
        Fetched {
            at: at(daily),
            round: 1,
            covers: Vec::new(),
            began_at: Some(at(daily)),
            goes_on: true,
            soon,
        }
    }

    #[test]
    fn a_notice_heard_after_the_reading_began_skips() {
        let daily = fetched("2027-01-05T13:00:00Z", None);
        let notice = [(Some("8".to_owned()), at("2027-01-05T13:01:00Z"))];
        assert!(is_skipped(Some(&daily), &notice));
        let before = [(Some("8".to_owned()), at("2027-01-05T12:59:00Z"))];
        assert!(!is_skipped(Some(&daily), &before));
        assert!(is_skipped(None, &notice));
    }

    #[test]
    fn a_quick_reading_covers_only_the_classes_it_read() {
        let daily = fetched(
            "2027-01-05T13:00:00Z",
            Some(("2027-01-05T13:10:00Z", "2027-01-05T13:07:00Z", vec!["8"])),
        );
        let covered = [(Some("8".to_owned()), at("2027-01-05T13:05:00Z"))];
        assert!(!is_skipped(Some(&daily), &covered));
        let other = [(Some("7".to_owned()), at("2027-01-05T13:05:00Z"))];
        assert!(is_skipped(Some(&daily), &other));
    }

    #[test]
    fn a_difference_keeps_the_moment_since_which_it_stands_without_a_break() {
        let first = at("2027-01-05T13:00:00Z");
        let second = at("2027-01-05T13:05:00Z");
        assert_eq!(differs_since(None, true, first), Some(first));
        assert_eq!(
            differs_since(Some((true, Some(first))), true, second),
            Some(first)
        );
        assert_eq!(
            differs_since(Some((true, Some(first))), false, second),
            None
        );
        assert_eq!(
            differs_since(Some((false, None)), true, second),
            Some(second)
        );
    }

    #[test]
    fn a_system_that_takes_visits_later_says_more_left() {
        let left = Some(4);
        assert_eq!(left_as_said(left, 2, FutureUses::AlreadyTaken), Some(4));
        assert_eq!(left_as_said(left, 2, FutureUses::NotYet), Some(6));
        assert_eq!(left_as_said(None, 2, FutureUses::NotYet), None);
        assert_eq!(left_as_said(Some(0), 2, FutureUses::NotYet), Some(2));
    }

    #[test]
    fn a_class_is_still_to_come_by_its_instant_across_a_clock_change() {
        let starts = at("2027-03-14T13:30:00Z");
        assert!(is_still_to_come(starts, at("2027-03-14T12:30:00Z")));
        assert!(!is_still_to_come(starts, at("2027-03-14T14:30:00Z")));
    }
}
