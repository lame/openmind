//! Reports: how many came, who comes back, and who is behind each number.

use std::collections::BTreeMap;
use std::rc::Rc;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Actor, Need, Permission, Scope};
use openmind_core::id::{Id, Person, Studio};
use openmind_core::report::{Days, Part, cut};
use openmind_core::zone::Zone;
use openmind_ports::apart::Numbers;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::reports::{Asked, Holders, HoldersUntil};
use serde::{Deserialize, Serialize};

use crate::about;
use crate::action::{Ask, Refusal, Risk, Stop};
use crate::form::Form;
use crate::pieces::{LOOK, Pieces, at_once, piece, room, walk};

pub mod attendance;
pub mod email;
pub mod people;
pub mod questions;
pub mod retention;
pub mod sales;

/// The last person who was counted.
type LastPerson = Option<Id<Person>>;

/// What is read by day, and how many times as long as usual a session takes there.
#[derive(Clone, Copy)]
struct What<'a> {
    name: &'a str,
    days: Days,
    times: u32,
}

impl<'a> What<'a> {
    fn of(name: &'a str, days: Days) -> Self {
        let times = 1;
        Self { name, days, times }
    }

    /// First visits. Each asks for everything that client did before and after, so the days are cut
    /// much smaller: in the first weeks of a studio every client is new.
    fn of_first_visits(name: &'a str, days: Days) -> Self {
        let times = 4;
        Self { name, days, times }
    }
}

/// How many sessions there are on each day.
type Busy = BTreeMap<Date, u32>;

/// How far we are, and what it came to.
#[derive(Default)]
struct Through<At, T> {
    at: At,
    sum: T,
}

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
        Self {
            actor: ask.actor,
            now: ask.now,
        }
    }
}

/// What was asked for, after it was checked.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Wanted {
    studios: Vec<Id<Studio>>,
    zones: Vec<Zone>,
    now: Timestamp,
    days: Days,
    /// The days to hold these against.
    before: Days,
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
        let before = days.before().ok_or_else(|| Refusal::wrong("from"))?;
        let opens = |day: Date| {
            let mut here = studios.iter();
            here.all(|here| here.zone.start_of(day).is_some())
        };
        let mut form = Form::default();
        form.check("from", opens(before.from()) && opens(days.from()));
        form.check("until", days.until().tomorrow().is_ok_and(opens));
        form.finish()?;
        Ok(Self {
            days,
            before,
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
}

/// Counts for one question, part by part.
#[derive(Clone, Copy)]
struct Counter<'a> {
    wanted: &'a Wanted,
    numbers: &'a dyn Numbers,
    pieces: Option<&'a Pieces>,
}

impl Counter<'_> {
    /// One part of what a report is about. `what` is for its name.
    fn piece<T: 'static>(
        &self,
        what: &str,
        days: Days,
        size: u32,
        read: impl FnOnce(Asked<'_>) -> Result<T, DbFault>,
    ) -> Result<Rc<T>, DbFault> {
        let name = format!("{what} {} {}", days.from(), days.until());
        piece(self.pieces, name, size, || read(self.wanted.asked(days)))
    }

    /// How much there is on each day, counted month by month, so that no count is long.
    fn busy(&self, days: Days) -> Result<Rc<Through<usize, Busy>>, DbFault> {
        let months = cut(days.from(), days.until(), &BTreeMap::new(), 1);
        let name = format!("busy days {} {}", days.from(), days.until());
        walk(self.pieces, &name, |so_far: &mut Through<usize, Busy>| {
            let Some(month) = months.get(so_far.at) else {
                return Ok(false);
            };
            room(self.pieces, LOOK)?;
            let reports = self.numbers.reports();
            let more = reports.busy_days(&self.wanted.studios, month.days)?;
            so_far.sum.extend(more);
            so_far.at = so_far.at.saturating_add(1);
            Ok(true)
        })
    }

    /// What `read` finds in all these days, part by part, and `add` puts together. Only for what can be
    /// added up by day.
    fn by_parts<T: Default + 'static, P>(
        &self,
        what: What<'_>,
        read: impl Fn(Days) -> Result<P, DbFault>,
        add: impl Fn(&mut T, P) -> Result<(), DbFault>,
    ) -> Result<Rc<Through<usize, T>>, DbFault> {
        let What { name, days, times } = what;
        let busy = self.busy(days)?;
        let most = at_once(self.pieces).div_ceil(times);
        let parts = cut(days.from(), days.until(), &busy.sum, most);
        let name = format!("{name} {} {}", days.from(), days.until());
        walk(self.pieces, &name, |so_far: &mut Through<usize, T>| {
            let Some(Part { days, size }) = parts.get(so_far.at) else {
                return Ok(false);
            };
            room(self.pieces, size.saturating_mul(times))?;
            add(&mut so_far.sum, read(*days)?)?;
            so_far.at = so_far.at.saturating_add(1);
            Ok(true)
        })
    }

    /// The same for what is counted by person: whoever had a pass, some at a time.
    fn by_holders<T: Default + 'static, P>(
        &self,
        name: &str,
        read: impl Fn(Asked<'_>, Holders<'_>) -> Result<P, DbFault>,
        add: impl Fn(&mut T, P),
    ) -> Result<Rc<Through<LastPerson, T>>, DbFault> {
        let some = at_once(self.pieces);
        walk(self.pieces, name, |so_far: &mut Through<LastPerson, T>| {
            let after = so_far.at.as_ref();
            // To find where they end is quick beside reading them.
            let end = format!("end of {name} {}", after.map_or("", Id::as_str));
            let end = piece(self.pieces, end, 0, || {
                self.numbers.reports().some_holders(after, some)
            })?;
            let Some(HoldersUntil { person, passes }) = end.as_ref() else {
                return Ok(false);
            };
            room(self.pieces, *passes)?;
            let until = Some(person);
            let holders = Holders { after, until };
            let asked = self.wanted.asked(self.wanted.days);
            add(&mut so_far.sum, read(asked, holders)?);
            so_far.at = Some(person.clone());
            Ok(true)
        })
    }

    /// The sums with the names of what they are about, by name.
    fn named<T>(&self, sums: Sums<T>) -> Result<Vec<(String, String, T)>, DbFault> {
        let named = sums.into_iter().map(|(id, sum)| {
            let name = self.numbers.name_of(&id)?.unwrap_or_default();
            Ok((id, name.trim().to_owned(), sum))
        });
        let mut named: Vec<_> = named.collect::<Result<_, DbFault>>()?;
        named.sort_by(|one, other| (&one.1, &one.0).cmp(&(&other.1, &other.0)));
        Ok(named)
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
