//! Reports: how many came, who comes back, and who is behind each number.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Actor, Need, Permission, Scope};
use openmind_core::id::{Id, Studio};
use openmind_core::report::Days;
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::reports::Asked;

use crate::about;
use crate::action::{Ask, Refusal, Risk, Stop};
use crate::form::Form;

pub mod attendance;
pub mod email;
pub mod people;
pub mod retention;
pub mod sales;

/// What every report needs. Which studios it is about is checked by [`Wanted::read`].
fn sees_reports() -> Need {
    Need::CanSomewhere(Permission::ReportsView)
}

/// For whom, and when.
#[derive(Clone, Copy)]
pub(crate) struct Reader<'a> {
    pub actor: &'a Actor,
    pub now: Timestamp,
}

impl<'a> Reader<'a> {
    fn of(ask: &Ask<'a>) -> Self {
        let (actor, now) = (ask.actor, ask.now);
        Self { actor, now }
    }
}

/// What was asked for, after it was checked.
pub(crate) struct Wanted {
    studios: Vec<Id<Studio>>,
    zones: Vec<Zone>,
    now: Timestamp,
    days: Days,
    today: Date,
    ahead_ms: i64,
}

impl Wanted {
    /// `studio` or, without one, every studio where the caller may do all of `needed`. Days that are
    /// still to come are left out.
    pub(crate) fn read(
        studio: Option<&Id<Studio>>,
        (from, until): (Date, Date),
        needed: &[Permission],
        repos: &dyn Repos,
        reader: Reader<'_>,
    ) -> Result<Self, Stop> {
        let studios = studios(studio, needed, repos, reader.actor)?;
        let days_there = studios
            .iter()
            .map(|here| (here.zone.day(reader.now), &here.zone));
        let latest = days_there.clone().map(|(day, _)| day).max();
        // Nothing has run out while it is still the day before somewhere.
        let earliest = days_there.min_by_key(|(day, _)| *day);
        let Some((latest, (today, zone))) = latest.zip(earliest) else {
            return Err(ProblemCode::NotFound.into());
        };
        let mut form = Form::default();
        form.check("from", from <= latest);
        form.check("until", Days::new(from, until).is_some());
        form.finish()?;
        let days = Days::new(from, until.min(latest)).ok_or_else(|| Refusal::wrong("until"))?;
        Ok(Self {
            days,
            today,
            ahead_ms: zone.ahead_ms(reader.now),
            now: reader.now,
            studios: studios.iter().map(|here| here.id.clone()).collect(),
            zones: studios.into_iter().map(|here| here.zone).collect(),
        })
    }

    fn asked(&self, days: Days) -> Asked<'_> {
        Asked {
            studios: &self.studios,
            days,
            now: self.now,
            today: self.today,
            ahead_ms: self.ahead_ms,
        }
    }

    /// Whether the other is about more studios.
    pub(crate) fn has_fewer_studios_than(&self, other: &Self) -> bool {
        self.studios.len() < other.studios.len()
    }

    /// The days to hold these against.
    fn before(&self) -> Result<Days, Stop> {
        let before = self.days.before();
        Ok(before.ok_or_else(|| Refusal::wrong("from"))?)
    }
}

/// What a report is about: the studio named, or every studio, for those who may see it.
pub(crate) fn about_report(
    studio: Option<&Id<Studio>>,
    needed: &[Permission],
    risk: Risk,
    repos: &dyn Repos,
) -> Result<About, Stop> {
    let rows = repos.places().studios()?;
    let places = match studio {
        Some(named) if rows.iter().any(|row| row.id == *named) => {
            vec![Scope::Studio(named.clone())]
        }
        Some(_) => return Ok(About::default()),
        None => rows.into_iter().map(|row| Scope::Studio(row.id)).collect(),
    };
    Ok(About {
        places,
        ..about::takes(needed.to_vec(), risk)
    })
}

/// A studio that a report is about, and its clock.
struct Here {
    id: Id<Studio>,
    zone: Zone,
}

/// Also those that have closed, because what happened there still counts.
fn studios(
    named: Option<&Id<Studio>>,
    needed: &[Permission],
    repos: &dyn Repos,
    actor: &Actor,
) -> Result<Vec<Here>, Stop> {
    let all = repos.places().studios()?.into_iter();
    let all = all.map(|row| Here {
        id: row.id,
        zone: row.time_zone,
    });
    let mut wanted: Vec<_> = all
        .filter(|here| named.is_none_or(|named| *named == here.id))
        .collect();
    if wanted.is_empty() {
        return Err(ProblemCode::NotFound.into());
    }
    wanted.retain(|Here { id, .. }| {
        let may = |permission: &Permission| {
            let need = Need::Can(*permission, Scope::Studio(id.clone()));
            actor.meets(&need).is_ok()
        };
        needed.iter().all(may)
    });
    if wanted.is_empty() {
        return Err(ProblemCode::NotAllowed.into());
    }
    Ok(wanted)
}

/// Sums by the id of a service or an instructor.
type Sums<T> = BTreeMap<String, T>;

fn add<T: Copy + Default>(sums: &mut Sums<T>, id: &str, more: T, plus: fn(T, T) -> T) {
    let sum = sums.entry(id.to_owned()).or_default();
    *sum = plus(*sum, more);
}

/// The sums with the names of what they are about, by name.
fn named<T>(sums: Sums<T>, repos: &dyn Repos) -> Result<Vec<(String, String, T)>, DbFault> {
    let named = sums.into_iter().map(|(id, sum)| {
        let name = repos.change_sets().name_of(&id)?.unwrap_or_default();
        Ok((id, name.trim().to_owned(), sum))
    });
    let mut named: Vec<_> = named.collect::<Result<_, DbFault>>()?;
    named.sort_by(|one, other| (&one.1, &one.0).cmp(&(&other.1, &other.0)));
    Ok(named)
}
