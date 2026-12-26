//! Everything a decision looks up, read before it.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use openmind_contract::flags::FlagState;
use openmind_core::experiment::Draw;
use openmind_core::flag::{Environment, Known, Others, Segment, Setting, Who};
use openmind_core::keys::{Purpose, RootKey};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;

use crate::action::Ask;

pub(super) struct Read<'a> {
    settings: BTreeMap<String, Setting>,
    pub segments: BTreeMap<String, Segment>,
    listed: BTreeMap<String, bool>,
    root: &'a RootKey,
    now: Timestamp,
}

impl<'a> Read<'a> {
    /// With `only`, just those flags and the ones they need.
    pub fn of(
        environment: Environment,
        only: Option<&[String]>,
        who: &Who,
        repos: &dyn Repos,
        ask: &'a Ask<'_>,
    ) -> Result<Self, DbFault> {
        let segments = repos.flags().segment_rules()?.into_iter().collect();
        Ok(Self {
            settings: settings(environment, only, repos)?,
            segments,
            listed: repos.flags().naming(who, ask.now)?.into_iter().collect(),
            root: &ask.secrets.root,
            now: ask.now,
        })
    }
}

fn settings(
    environment: Environment,
    only: Option<&[String]>,
    repos: &dyn Repos,
) -> Result<BTreeMap<String, Setting>, DbFault> {
    let Some(only) = only else {
        let all = repos.flags().deciding(environment, None)?;
        return Ok(all.into_iter().collect());
    };
    let mut found = BTreeMap::new();
    let mut looked_for: BTreeSet<_> = only.iter().cloned().collect();
    let mut next = only.to_vec();
    while !next.is_empty() {
        let rows = repos.flags().deciding(environment, Some(&next))?;
        let needs = rows.iter().flat_map(|(_, setting)| &setting.needs);
        let needs: BTreeSet<_> = needs.map(|need| need.flag.clone()).collect();
        next = needs.difference(&looked_for).cloned().collect();
        looked_for.extend(needs);
        found.extend(rows);
    }
    Ok(found)
}

impl Known for Read<'_> {
    fn setting(&self, flag: &str) -> Option<&Setting> {
        self.settings.get(flag)
    }

    fn segment(&self, segment: &str) -> Option<&Segment> {
        self.segments.get(segment)
    }

    fn listed(&self, segment: &str, _who: &Who) -> Option<bool> {
        self.listed.get(segment).copied()
    }

    fn draw(&self, text: &str) -> Draw {
        Draw::of(self.root.mark(Purpose::FlagDraw, text))
    }

    fn now(&self) -> Timestamp {
        self.now
    }
}

/// What the setting of a flag in this environment can point to.
pub(super) fn others(environment: Environment, repos: &dyn Repos) -> Result<Others, DbFault> {
    let settings = repos.flags().settings(Some(environment))?.into_iter();
    let mut needs: BTreeMap<_, Vec<_>> = settings
        .map(|row| {
            let needs = row.setting.needs.into_iter().map(|need| need.flag);
            (row.flag, needs.collect())
        })
        .collect();
    let mut flags = repos.flags().flags()?;
    flags.retain(|flag| flag.state != FlagState::Archived);
    let flags = flags.into_iter().map(|flag| {
        let variations = flag.variations.into_iter().map(|one| one.key).collect();
        let needs = needs.remove(&flag.key).unwrap_or_default();
        (flag.key, (variations, needs))
    });
    let segments = repos.flags().segments()?.into_iter();
    Ok(Others {
        flags: flags.collect(),
        segments: segments.map(|row| (row.key, row.segment.asks())).collect(),
    })
}
