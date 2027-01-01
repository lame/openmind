//! Feature flags: what staff do with them.

use openmind_contract::typed::Line;
use std::collections::BTreeSet;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::flags::{
    ChangeFlag, CreateFlag, FlagCreated, FlagInfo, FlagState, Flags, SetFlagState, SettingInfo,
};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{Actor, ApiScope, Need, Permission, Scope};
use openmind_core::flag::{
    Environment, Purpose, Setting, ValueKind, Variation, check_setting, check_variations,
};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::flags::{FlagRow, NewSetting, SettingRow};
use openmind_ports::repos::{DomainEvent, Repos, Saved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::form::{Form, LONGEST_DESCRIPTION, LONGEST_NAME};

pub mod asking;
pub mod comparing;
pub mod counting;
mod known;
pub mod metrics;
pub mod plans;
pub mod rules;
pub mod segments;
pub mod setting;
pub mod telling;
pub mod triggers;
pub mod using;
pub mod visitors;
pub mod watching;

const MOST_TAGS: usize = 20;
/// That are not archived. A page can ask for all of them.
const MOST_FLAGS: usize = 300;
/// The version of a setting that nobody has set yet.
const FIRST: u32 = 1;
/// How long everyone must have had the same before we say that a flag can go.
const SETTLED: SignedDuration = SignedDuration::from_hours(24 * 7);

fn makes() -> Need {
    Need::CanSomewhere(Permission::MarketingEdit)
}

/// What visitors see changes only with someone who may approve it.
fn approves() -> Need {
    Need::CanSomewhere(Permission::MarketingApprove)
}

fn kept(saved: Saved) -> Result<(), ProblemCode> {
    match saved {
        Saved::Yes => Ok(()),
        Saved::SomeoneElseChangedIt => Err(ProblemCode::ChangedMeanwhile),
    }
}

/// Whoever has the flags open sees it, and the record says who did it.
fn tell(flag: &str, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let event = DomainEvent::FlagChanged {
        flag: flag.to_owned(),
    };
    repos.events().add(&event, ask.actor, ask.now)
}

fn note(flag: &str, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    tell(flag, repos, ask)?;
    Ok(Done {})
}

/// The flag, if nobody changed it since it was seen.
fn seen(key: &str, version: u32, repos: &dyn Repos) -> Result<FlagRow, Stop> {
    let row = repos.flags().flag(key)?.ok_or(ProblemCode::NotFound)?;
    if row.version != version {
        return Err(ProblemCode::ChangedMeanwhile.into());
    }
    Ok(row)
}

/// How it decides in both environments.
fn settings_of(flag: &str, repos: &dyn Repos) -> Result<Vec<SettingRow>, DbFault> {
    let mut rows = repos.flags().settings(None)?;
    rows.retain(|row| row.flag == flag);
    Ok(rows)
}

fn setting_of(flag: &str, environment: Environment, repos: &dyn Repos) -> Result<SettingRow, Stop> {
    let mut rows = settings_of(flag, repos)?.into_iter();
    let row = rows.find(|row| row.environment == environment);
    row.ok_or_else(|| ProblemCode::NotFound.into())
}

fn wrong(fields: &[&'static str]) -> Result<(), Refusal> {
    if fields.is_empty() {
        return Ok(());
    }
    let fields: Vec<_> = fields
        .iter()
        .map(|field| (*field, FieldCode::WrongForm))
        .collect();
    Err(Refusal::fields(&fields))
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListFlags {}

fn same_for_all(row: &SettingRow, now: Timestamp) -> Option<&str> {
    let was_set = row.version > FIRST;
    row.setting.same_for_all(now).filter(|_| was_set)
}

fn setting_info(row: SettingRow, now: Timestamp) -> SettingInfo {
    SettingInfo {
        same_for_all: same_for_all(&row, now).map(str::to_owned),
        setting: row.setting,
        version: row.version,
        changed_at: row.changed_at,
    }
}

/// Whether nothing depends on it any more. A gradual change settles when it has ended.
fn can_go(flag: &FlagRow, live: &SettingRow, now: Timestamp) -> bool {
    let then = now.checked_sub(SETTLED).unwrap_or(now);
    flag.purpose.is_for_a_while()
        && flag.state != FlagState::Archived
        && live.setting.is_on
        && live.changed_at <= then
        && same_for_all(live, then).is_some()
}

fn info(flag: FlagRow, live: SettingRow, test: SettingRow, now: Timestamp) -> FlagInfo {
    FlagInfo {
        can_go: can_go(&flag, &live, now),
        live: setting_info(live, now),
        test: setting_info(test, now),
        key: flag.key,
        name: flag.name,
        description: flag.description,
        purpose: flag.purpose,
        value_kind: flag.value_kind,
        variations: flag.variations,
        for_sites: flag.for_sites,
        two_people: flag.two_people,
        tags: flag.tags,
        keeper_id: flag.keeper,
        state: flag.state,
        created_at: flag.created_at,
        version: flag.version,
    }
}

impl Query for ListFlags {
    type Answer = Flags;
    const FACTS: Facts = Facts {
        name: "list_flags",
        path: "/api/v1/flags",
        title: "Feature flags",
        description: "The feature flags with their variations and how each decides, live and in the test environment. Says of each whether it can be taken out of the code.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Flags, Stop> {
        let mut settings = repos.flags().settings(None)?;
        let flags = repos.flags().flags()?;
        let needed = needed(&flags, &settings);
        let mut items = Vec::new();
        for flag in flags {
            let mut of = |environment| {
                let place = settings
                    .iter()
                    .position(|row| row.flag == flag.key && row.environment == environment);
                let place = place.ok_or(DbFault::Corrupt { column: "flag_key" })?;
                Ok::<_, DbFault>(settings.swap_remove(place))
            };
            let (live, test) = (of(Environment::Live)?, of(Environment::Test)?);
            let mut info = info(flag, live, test, ask.now);
            info.can_go &= !needed.contains(&info.key);
            items.push(info);
        }
        Ok(Flags { items })
    }
}

/// What a person says about a flag.
struct Said<'a> {
    name: &'a str,
    description: &'a str,
    tags: &'a [Line<1, 40>],
    value_kind: ValueKind,
    variations: &'a [Variation],
}

struct Described {
    name: String,
    description: String,
    tags: Vec<String>,
}

fn described(mut form: Form, said: &Said<'_>) -> Result<Described, Stop> {
    let name = form.text("name", said.name, LONGEST_NAME);
    let description = form.lines("description", said.description, LONGEST_DESCRIPTION);
    form.check("tags", said.tags.len() <= MOST_TAGS);
    let tags: BTreeSet<_> = said
        .tags
        .iter()
        .map(|tag| form.words("tags", tag).to_lowercase())
        .collect();
    for variation in said.variations {
        form.maybe_text("variations.name", &variation.name, LONGEST_NAME);
    }
    for field in check_variations(said.value_kind, said.variations) {
        form.check(field, false);
    }
    form.finish()?;
    Ok(Described {
        name,
        description,
        tags: tags.into_iter().collect(),
    })
}

fn switch() -> Vec<Variation> {
    let variation = |key: &str, value| Variation {
        key: key.to_owned(),
        name: String::new(),
        value: Value::Bool(value),
    };
    vec![variation("on", true), variation("off", false)]
}

impl Command for CreateFlag {
    type Done = FlagCreated;
    const FACTS: Facts = Facts {
        name: "create_flag",
        path: "/api/v1/flags/create",
        title: "Make a feature flag",
        description: "Makes a flag that decides which variation of something each visitor gets. Until it is set for the first time it decides nothing, and pages show what they have. One that web pages may ask for can be read by anyone, so it needs approval.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            key: "new-heading".into(),
            name: "New heading".into(),
            description: String::new().into(),
            purpose: Purpose::Release,
            value_kind: ValueKind::Switch,
            variations: Vec::new(),
            for_sites: true,
            tags: vec!["home".into()],
        }
    }

    fn needs(&self) -> Need {
        if self.for_sites { approves() } else { makes() }
    }

    /// Anyone can read a flag that is for sites, also in the test environment.
    fn risk(&self) -> Risk {
        if self.for_sites {
            Self::RISK
        } else {
            Risk::Draft
        }
    }

    fn about(&self, _repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let permission = if self.for_sites {
            Permission::MarketingApprove
        } else {
            Permission::MarketingEdit
        };
        Ok(about::takes(vec![permission], self.risk()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FlagCreated, Stop> {
        let is_plain = self.value_kind == ValueKind::Switch && self.variations.is_empty();
        let variations = if is_plain {
            switch()
        } else {
            self.variations.clone()
        };
        let mut form = Form::default();
        let key = form.take("key", &self.key);
        let said = Said {
            name: self.name.as_typed(),
            description: self.description.as_typed(),
            tags: &self.tags,
            value_kind: self.value_kind,
            variations: &variations,
        };
        let described = described(form, &said)?;
        let key = key?.as_str().to_owned();
        let flags = repos.flags().flags()?;
        if flags.iter().any(|flag| flag.key == key) {
            return Err(Refusal::fields(&[("key", FieldCode::Taken)]).into());
        }
        let in_use = flags
            .iter()
            .filter(|flag| flag.state != FlagState::Archived);
        if in_use.count() >= MOST_FLAGS {
            return Err(ProblemCode::WrongMoment.into());
        }
        let row = FlagRow {
            key: key.clone(),
            name: described.name,
            description: described.description,
            purpose: self.purpose,
            value_kind: self.value_kind,
            variations,
            for_sites: self.for_sites,
            two_people: false,
            tags: described.tags,
            keeper: Some(ask.person()?.clone()),
            state: FlagState::Active,
            created_at: ask.now,
            version: 1,
        };
        repos.flags().add_flag(&row)?;
        first_settings(&row, repos, ask)?;
        note(&key, repos, ask)?;
        Ok(FlagCreated { key })
    }
}

fn first_settings(flag: &FlagRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let setting = Setting::first(&flag.variations);
    let setting = setting.ok_or_else(|| Refusal::wrong("variations"))?;
    for environment in [Environment::Live, Environment::Test] {
        let new = NewSetting {
            flag: &flag.key,
            environment,
            setting: &setting,
            version: 1,
            note: "",
            by: Some(ask.person()?),
        };
        repos.flags().add_setting(&new, ask.now)?;
    }
    Ok(())
}

/// Once a flag was set anywhere, what its variations are stays. So the history tells what people
/// saw, going back brings it back, and nothing changes under a page. What another flag needs stays
/// too.
fn check_used(row: &FlagRow, new: &[Variation], repos: &dyn Repos) -> Result<(), Stop> {
    let value = |name: &str| new.iter().find(|one| one.key == name).map(|one| &one.value);
    let settings = repos.flags().settings(None)?;
    let was_set = |setting: &SettingRow| setting.flag == row.key && setting.version > FIRST;
    let needs = settings.iter().flat_map(|setting| &setting.setting.needs);
    let mut needed = needs.filter(|need| need.flag == row.key);
    if needed.any(|need| value(&need.variation).is_none()) {
        return Err(Refusal::wrong("variations").into());
    }
    if settings.iter().any(was_set) {
        for before in &row.variations {
            let after = value(&before.key).ok_or_else(|| Refusal::wrong("variations"))?;
            if *after != before.value {
                return Err(Refusal::wrong("variations.value").into());
            }
        }
    }
    let mut own = settings.iter().filter(|setting| setting.flag == row.key);
    if own.any(|own| own.setting.names().iter().any(|name| value(name).is_none())) {
        return Err(Refusal::wrong("variations").into());
    }
    Ok(())
}

/// Whoever could end it alone would not need a second person.
fn two_people(asked: Option<bool>, row: &FlagRow, ask: &Ask<'_>) -> Result<bool, Stop> {
    let now = asked.unwrap_or(row.two_people);
    let runs_it = Need::Can(Permission::CompanyEdit, Scope::Company);
    if row.two_people && !now && ask.actor.meets(&runs_it).is_err() {
        return Err(ProblemCode::NotAllowed.into());
    }
    if row.two_people && !now && matches!(ask.actor, Actor::Agent { .. }) {
        return Err(ProblemCode::NeedsPerson.into());
    }
    Ok(now)
}

impl Command for ChangeFlag {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_flag",
        path: "/api/v1/flags/change",
        title: "Change a feature flag",
        description: "Changes the name, the purpose and the variations of a flag, not who gets what. Once the flag was set, a variation keeps its value: add another one and set it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;

    fn example() -> Self {
        Self {
            key: "new-heading".into(),
            name: "The new heading".into(),
            description: "Asked for by the team at the front desk.".into(),
            purpose: Purpose::Release,
            variations: switch(),
            tags: Vec::new(),
            keeper_id: None,
            two_people: None,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let Some(row) = repos.flags().flag(self.key.as_typed())? else {
            return Ok(About::default());
        };
        let mut about = about::takes(vec![Permission::MarketingEdit], self.risk());
        if row.two_people && self.two_people == Some(false) {
            about.takes_company = vec![Permission::CompanyEdit];
            about.needs_person = true;
        }
        Ok(about)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = seen(self.key.as_typed(), self.version, repos)?;
        let said = Said {
            name: self.name.as_typed(),
            description: self.description.as_typed(),
            tags: &self.tags,
            value_kind: row.value_kind,
            variations: &self.variations,
        };
        let mut form = Form::default();
        if let Some(keeper) = &self.keeper_id {
            let is_known = repos.people().name(keeper)?.is_some();
            form.check("keeper_id", is_known);
        }
        let described = described(form, &said)?;
        check_used(&row, &self.variations, repos)?;
        let two_people = two_people(self.two_people, &row, ask)?;
        let row = FlagRow {
            name: described.name,
            description: described.description,
            purpose: self.purpose,
            variations: self.variations.clone(),
            tags: described.tags,
            keeper: self.keeper_id.clone(),
            ..row
        };
        kept(repos.flags().change_flag(&row)?)?;
        repos.flags().set_two_people(&row.key, two_people)?;
        note(&row.key, repos, ask)
    }
}

impl Command for SetFlagState {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_flag_state",
        path: "/api/v1/flags/state",
        title: "Archive a feature flag, or bring it back",
        description: "Says whether a flag is in use, not to be used for anything new, or archived, and whether web pages may ask for it. An archived flag decides nothing: pages show what they have. One that another flag needs can't be archived. One that points to what is not there any more comes back only after it was set anew.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSite),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            key: "new-heading".into(),
            state: FlagState::Archived,
            for_sites: true,
            version: 2,
        }
    }

    fn needs(&self) -> Need {
        approves()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut row = seen(self.key.as_typed(), self.version, repos)?;
        if self.state == FlagState::Archived {
            let needed = needed(&repos.flags().flags()?, &repos.flags().settings(None)?);
            if needed.contains(self.key.as_typed()) {
                return Err(ProblemCode::InUse.into());
            }
        } else if row.state == FlagState::Archived {
            check_comes_back(&row, repos)?;
        }
        if self.for_sites && !row.for_sites {
            check_live_alone(&row, repos)?;
        }
        row.state = self.state;
        row.for_sites = self.for_sites;
        kept(repos.flags().change_flag(&row)?)?;
        if row.state == FlagState::Archived || !row.for_sites {
            watching::end_all(&row.key, repos, ask)?;
        }
        note(&row.key, repos, ask)
    }
}

/// The flags that one needs that is not archived itself.
fn needed(flags: &[FlagRow], settings: &[SettingRow]) -> BTreeSet<String> {
    let archived = flags
        .iter()
        .filter(|flag| flag.state == FlagState::Archived);
    let archived: BTreeSet<_> = archived.map(|flag| &flag.key).collect();
    let settings = settings.iter().filter(|row| !archived.contains(&row.flag));
    let needs = settings.flat_map(|row| &row.setting.needs);
    needs.map(|need| need.flag.clone()).collect()
}

fn check_comes_back(row: &FlagRow, repos: &dyn Repos) -> Result<(), Stop> {
    if !still_fits(row, repos)? {
        return Err(ProblemCode::WrongMoment.into());
    }
    check_live_alone(row, repos)
}

/// One that is on would reach visitors at once, so a flag that needs two people is turned off first.
fn check_live_alone(row: &FlagRow, repos: &dyn Repos) -> Result<(), Stop> {
    if setting_of(&row.key, Environment::Live, repos)?
        .setting
        .is_on
    {
        plans::check_alone(row, Environment::Live)?;
    }
    Ok(())
}

/// While a flag was archived, what it points to may have gone, or come to need the flag itself.
fn still_fits(row: &FlagRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    for setting in settings_of(&row.key, repos)? {
        let others = known::others(setting.environment, repos)?;
        let has = row.variations.iter().map(|one| one.key.clone()).collect();
        if !check_setting(&row.key, &has, &setting.setting, &others).is_empty() {
            return Ok(false);
        }
    }
    Ok(true)
}
