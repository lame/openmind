//! Segments: groups of visitors to use in many flags.

use openmind_contract::flags::{
    FlagSegmentInfo, FlagSegments, GetSegmentKeys, ListInSegment, RemoveFlagSegment,
    SaveFlagSegment, SegmentKey, SegmentKeys, SegmentPlace,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::flag::{
    By, Clause, Environment, PERSON, Segment, SegmentRule, Test, VISITOR, check_segment,
};
use openmind_core::slug::Slug;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::flags::{SegmentRow, SettingRow};
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{approves, kept, known, makes, wrong};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::form::{Form, LONGEST_DESCRIPTION, LONGEST_NAME};
use crate::run::require;

const MOST_SEGMENTS: usize = 200;
const MOST_AT_ONCE: usize = 1_000;
const MOST_NAMED: u32 = 100_000;
const LONGEST_KEY: usize = 200;
const PAGE: u32 = 200;

/// The segments that need this one, directly or over others, and this one itself.
fn family(segment: &str, all: &[SegmentRow]) -> Vec<String> {
    let mut family = vec![segment.to_owned()];
    // Each round finds those that ask for one found before. There are no loops.
    let mut place = 0;
    while let Some(asked) = family.get(place).cloned() {
        let asking = all.iter().filter(|row| row.segment.asks().contains(&asked));
        let new: Vec<_> = asking
            .map(|row| row.key.clone())
            .filter(|key| !family.contains(key))
            .collect();
        family.extend(new);
        place = place.saturating_add(1);
    }
    family
}

/// Whether a live flag asks for the segment, directly or over others.
fn is_live(segment: &str, repos: &dyn Repos) -> Result<bool, Stop> {
    let family = family(segment, &repos.flags().segments()?);
    let live = repos.flags().settings(Some(Environment::Live))?;
    let asks = |row: &SettingRow| row.setting.asks().iter().any(|one| family.contains(one));
    Ok(live.iter().any(asks))
}

/// Whoever changes a group that visitors are already treated by changes what they see.
fn may_change(segment: &str, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    if is_live(segment, repos)? {
        return require(ask.actor, &approves());
    }
    Ok(())
}

/// What changing the segment takes.
fn about_segment(segment: &str, repos: &dyn Repos, risk: Risk) -> Result<About, Stop> {
    let mut permissions = vec![Permission::MarketingEdit];
    if is_live(segment, repos)? {
        permissions.push(Permission::MarketingApprove);
    }
    Ok(about::takes(permissions, risk))
}

fn note(segment: &str, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::FlagSegmentChanged {
        segment: segment.to_owned(),
    };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

fn find(key: &str, repos: &dyn Repos) -> Result<SegmentRow, Stop> {
    let mut rows = repos.flags().segments()?.into_iter();
    let row = rows.find(|row| row.key == key);
    Ok(row.ok_or(ProblemCode::NotFound)?)
}

/// The flags and segments that ask for it themselves.
fn used_by(segment: &str, all: &[SegmentRow], settings: &[SettingRow]) -> Vec<String> {
    let is_asked = |asks: Vec<String>| asks.iter().any(|one| one == segment);
    let flags = settings.iter().filter(|row| is_asked(row.setting.asks()));
    let segments = all.iter().filter(|row| is_asked(row.segment.asks()));
    let mut names: Vec<_> = flags.map(|row| row.flag.clone()).collect();
    names.extend(segments.map(|row| row.key.clone()));
    names.sort();
    names.dedup();
    names
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListFlagSegments {}

impl Query for ListFlagSegments {
    type Answer = FlagSegments;
    const FACTS: Facts = Facts {
        name: "list_flag_segments",
        path: "/api/v1/flags/segments",
        title: "Segments of visitors",
        description: "The groups of visitors that flags can use, with their rules, how many they name, and what uses them.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<FlagSegments, Stop> {
        let rows = repos.flags().segments()?;
        let settings = repos.flags().settings(None)?;
        let info = |row: &SegmentRow| FlagSegmentInfo {
            used_by: used_by(&row.key, &rows, &settings),
            key: row.key.clone(),
            name: row.name.clone(),
            description: row.description.clone(),
            rules: row.segment.rules.clone(),
            included: row.included,
            excluded: row.excluded,
            version: row.version,
        };
        Ok(FlagSegments {
            items: rows.iter().map(info).collect(),
        })
    }
}

impl Command for SaveFlagSegment {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "save_flag_segment",
        path: "/api/v1/flags/segments/save",
        title: "Save a segment of visitors",
        description: "Makes or changes a group of visitors by rules, such as everyone from one country. It is the same in both environments. A change reaches visitors at once where a live flag uses it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        let clause = Clause {
            kind: VISITOR.to_owned(),
            attribute: "country".to_owned(),
            is: Test::OneOf,
            values: vec!["US".into()],
            not: false,
        };
        Self {
            key: "from-the-us".to_owned(),
            name: "From the US".to_owned(),
            description: String::new(),
            rules: vec![SegmentRule {
                all: vec![clause],
                share: None,
                by: By::default(),
            }],
            version: 0,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let others = known::others(Environment::Live, repos)?;
        // Read as `run` reads it, so that both speak of the same segment.
        let key = self.key.trim();
        let is_there = others.segments.contains_key(key);
        match (is_there, self.version) {
            (false, 0) => Ok(about::takes(vec![Permission::MarketingEdit], self.risk())),
            (false, _) => Ok(About::default()),
            (true, _) => about_segment(key, repos, self.risk()),
        }
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut form = Form::default();
        let key = form.read::<Slug>("key", &self.key);
        let name = form.text("name", &self.name, LONGEST_NAME);
        let description = form.lines("description", &self.description, LONGEST_DESCRIPTION);
        form.finish()?;
        let row = SegmentRow {
            key: key?.as_str().to_owned(),
            name,
            description,
            segment: Segment {
                rules: self.rules.clone(),
            },
            included: 0,
            excluded: 0,
            version: self.version.max(1),
        };
        // The segments are the same in both.
        let others = known::others(Environment::Live, repos)?;
        wrong(&check_segment(&row.key, &row.segment, &others))?;
        let is_there = others.segments.contains_key(&row.key);
        match (is_there, self.version) {
            (false, 0) if others.segments.len() < MOST_SEGMENTS => {
                repos.flags().add_segment(&row)?;
            }
            (false, 0) => return Err(ProblemCode::WrongMoment.into()),
            (false, _) => return Err(ProblemCode::NotFound.into()),
            (true, _) => {
                may_change(&row.key, repos, ask)?;
                let saved = repos.flags().change_segment(&SegmentRow {
                    version: self.version,
                    ..row.clone()
                })?;
                kept(saved)?;
            }
        }
        note(&row.key, repos, ask)
    }
}

impl Command for RemoveFlagSegment {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_flag_segment",
        path: "/api/v1/flags/segments/remove",
        title: "Remove a segment of visitors",
        description: "Removes a group of visitors for good, with everyone it names. One that a flag or another segment uses can't be removed.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            key: "from-the-us".to_owned(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = find(&self.key, repos)?;
        if row.version != self.version {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        let settings = repos.flags().settings(None)?;
        if !used_by(&row.key, &repos.flags().segments()?, &settings).is_empty() {
            return Err(ProblemCode::InUse.into());
        }
        repos.flags().remove_segment(&row.key)?;
        note(&row.key, repos, ask)
    }
}

impl Command for ListInSegment {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "list_in_segment",
        path: "/api/v1/flags/segments/name",
        title: "Name visitors in a segment",
        description: "Puts named visitors or people in a segment or keeps them out of it, whatever its rules say, until a time if one is given. Up to 1,000 at once.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            segment: "from-the-us".to_owned(),
            kind: VISITOR.to_owned(),
            keys: vec!["3f1c9a52-7d0e-4b7c-9a55-1f2e3d4c5b6a".to_owned()],
            place: SegmentPlace::Included,
            until: None,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let rows = repos.flags().segments()?;
        if !rows.iter().any(|row| row.key == self.segment) {
            return Ok(About::default());
        }
        about_segment(&self.segment, repos, self.risk())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = find(&self.segment, repos)?;
        may_change(&row.key, repos, ask)?;
        let mut form = Form::default();
        form.check("kind", self.kind.parse::<Slug>().is_ok());
        form.check("keys", (1..=MOST_AT_ONCE).contains(&self.keys.len()));
        let is_full = row.included.saturating_add(row.excluded) >= MOST_NAMED;
        form.check("segment", !is_full || self.place == SegmentPlace::ByRules);
        form.check("until", self.until.is_none_or(|until| until > ask.now));
        for key in &self.keys {
            form.text("keys", key, LONGEST_KEY);
        }
        form.finish()?;
        for key in &self.keys {
            let key = key.trim();
            check_person(&self.kind, key, repos)?;
            self.set(&row.key, key, repos)?;
        }
        note(&row.key, repos, ask)
    }
}

/// A person is named by their id, and must be there.
fn check_person(kind: &str, key: &str, repos: &dyn Repos) -> Result<(), Stop> {
    if kind != PERSON {
        return Ok(());
    }
    let id = key.parse().map_err(|_| Refusal::wrong("keys"))?;
    repos.people().name(&id)?.ok_or(ProblemCode::NotFound)?;
    Ok(())
}

trait Set {
    fn set(&self, segment: &str, key: &str, repos: &dyn Repos) -> Result<(), DbFault>;
}

impl Set for ListInSegment {
    fn set(&self, segment: &str, key: &str, repos: &dyn Repos) -> Result<(), DbFault> {
        let is_in = match self.place {
            SegmentPlace::ByRules => return repos.flags().unlist_key(segment, &self.kind, key),
            SegmentPlace::Included => true,
            SegmentPlace::Excluded => false,
        };
        let key = SegmentKey {
            kind: self.kind.clone(),
            key: key.to_owned(),
            is_in,
            until: self.until,
        };
        repos.flags().list_key(segment, &key)
    }
}

impl Query for GetSegmentKeys {
    type Answer = SegmentKeys;
    const FACTS: Facts = Facts {
        name: "get_segment_keys",
        path: "/api/v1/flags/segments/named",
        title: "Who is named in a segment",
        description: "The visitors and people that a segment names, 200 at a time.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            segment: "from-the-us".to_owned(),
            after: None,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<SegmentKeys, Stop> {
        let after = self.after.as_deref().and_then(|text| text.split_once(':'));
        let items = repos.flags().keys(&self.segment, after, PAGE)?;
        let is_full = items.len() >= usize::try_from(PAGE).unwrap_or(usize::MAX);
        let last = items.last().filter(|_| is_full);
        Ok(SegmentKeys {
            next: last.map(|last| format!("{}:{}", last.kind, last.key)),
            items,
        })
    }
}
