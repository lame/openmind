//! All that is known of the work in a studio, and the statements that follow from it.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use openmind_contract::pay::PaySum;
use openmind_core::id::{Id, Person, Studio};
use openmind_core::money::Cents;
use openmind_core::pay::{Agreed, HoursOn, PayGap, PayState, Statement, Worked, statement};
use openmind_core::time_card::{PayPeriod, WeekState, after};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::pay::{Of, StatementRow, WorkAsked};

use super::{LOOKS_BACK, may_change, name};
use crate::action::{Ask, Stop};
use crate::board::zone;
use crate::cash::merchant_of;

/// The first and the last day of a pay period.
pub(super) type Days = (Date, Date);

/// A statement is looked for in the statements of a year more, so that a class that was moved is not
/// paid twice.
const LONGER: i32 = 366;

pub(super) struct Work {
    pub studio: Id<Studio>,
    days: Days,
    /// The day it is in the studio.
    today: Date,
    agreed: BTreeMap<Id<Person>, Vec<Agreed>>,
    worked: BTreeMap<Id<Person>, Worked>,
    balances: BTreeMap<Id<Person>, Cents>,
    holds: BTreeMap<Id<Person>, String>,
    released: Vec<StatementRow>,
    /// Pay periods from this day on are looked at for what was left open. `None`: none are.
    first_open: Option<Date>,
}

fn by_person<T>(all: Vec<Of<T>>) -> BTreeMap<Id<Person>, Vec<T>> {
    let mut found: BTreeMap<_, Vec<T>> = BTreeMap::new();
    for Of { person, what } in all {
        found.entry(person).or_default().push(what);
    }
    found
}

fn one_each<T>(all: Vec<Of<T>>) -> BTreeMap<Id<Person>, T> {
    all.into_iter().map(|one| (one.person, one.what)).collect()
}

/// The days of these statements, and those of the period itself.
fn span(released: &[StatementRow], days: Days) -> Days {
    released.iter().fold(days, |(from, until), row| {
        (from.min(row.from), until.max(row.until))
    })
}

/// Pay is worked out here since the studio keeps its books here and something was agreed.
fn first_open(
    studio: &Id<Studio>,
    agreed: &BTreeMap<Id<Person>, Vec<Agreed>>,
    since: Date,
    repos: &dyn Repos,
) -> Result<Option<Date>, Stop> {
    let merchant = merchant_of(studio, repos)?;
    let live = merchant.live_from.map(|at| merchant.zone.day(at));
    let standing = agreed.values().flatten().filter(|one| one.stands());
    let first = standing.map(|one| one.from).min();
    Ok(live
        .zip(first)
        .map(|(live, first)| live.max(first).max(since)))
}

impl Work {
    /// `person` is `None` for everyone.
    pub fn load(
        studio: &Id<Studio>,
        person: Option<&Id<Person>>,
        days: Days,
        repos: &dyn Repos,
        ask: &Ask<'_>,
    ) -> Result<Self, Stop> {
        let pay = repos.pay();
        let since = after(days.1, LOOKS_BACK.saturating_neg());
        let released = pay.statements(studio, person, since)?;
        let (from, until) = span(&released, days);
        let agreed = by_person(pay.agreed(studio, person)?);
        // Only the list of everyone names who was left behind.
        let first_open = match person {
            Some(_) => None,
            None => first_open(studio, &agreed, since, repos)?,
        };
        let from = first_open.map_or(from, |first| from.min(first));
        let asked = WorkAsked {
            studio,
            person,
            from,
            until,
        };
        let mut work = Self {
            studio: studio.clone(),
            days,
            today: zone(studio, repos)?.day(ask.now),
            agreed,
            first_open,
            worked: BTreeMap::new(),
            balances: one_each(pay.balances(studio, person)?),
            holds: one_each(pay.holds(studio, days.0)?),
            released,
        };
        for (person, taught) in by_person(pay.taught(asked, ask.now)?) {
            work.of(person).taught = taught;
        }
        for (person, extras) in by_person(pay.extras(asked)?) {
            work.of(person).extras = extras;
        }
        let paid = pay.paid(studio, person, after(from, LONGER.saturating_neg()))?;
        for (person, paid) in by_person(paid) {
            work.of(person).paid = paid;
        }
        work.add_hours(asked, repos)?;
        for row in work.released.clone() {
            work.of(row.person).released.push((row.from, row.until));
        }
        Ok(work)
    }

    fn of(&mut self, person: Id<Person>) -> &mut Worked {
        self.worked.entry(person).or_default()
    }

    fn add_hours(&mut self, asked: WorkAsked<'_>, repos: &dyn Repos) -> Result<(), DbFault> {
        let cards = repos.time_cards();
        for line in cards.pay_lines(asked.studio, asked.from, asked.until)? {
            if asked.person.is_none_or(|person| *person == line.person_id) {
                self.of(line.person_id).hours.push(HoursOn {
                    day: line.day,
                    minutes: u32::from(line.minutes),
                    is_approved: line.state == WeekState::Approved,
                });
            }
        }
        Ok(())
    }

    /// Everyone who may be owed something.
    pub fn people(&self) -> BTreeSet<Id<Person>> {
        self.agreed
            .keys()
            .chain(self.worked.keys())
            .cloned()
            .collect()
    }

    /// The statement that was released for these days.
    pub fn kept(&self, person: &Id<Person>, days: Days) -> Option<&StatementRow> {
        let mut all = self.released.iter();
        all.find(|row| row.person == *person && (row.from, row.until) == days)
    }

    /// What is owed for the pay period, as it stands now.
    pub fn draft(&self, person: &Id<Person>) -> Result<Statement, DbFault> {
        let mut made = self.owed(person, self.days)?;
        if self.today <= self.days.1 && !(made.lines.is_empty() && made.gaps.is_empty()) {
            made.gaps.insert(0, PayGap::NotOver);
        }
        Ok(made)
    }

    fn owed(&self, person: &Id<Person>, days: Days) -> Result<Statement, DbFault> {
        let agreed = self.agreed.get(person).map_or(&[][..], Vec::as_slice);
        let nothing = Worked::default();
        let worked = self.worked.get(person).unwrap_or(&nothing);
        statement(agreed, worked, days).map_err(|_| DbFault::TooLarge)
    }

    /// What someone was paid too much before, and is still open.
    pub fn balance(&self, person: &Id<Person>) -> Cents {
        self.balances.get(person).copied().unwrap_or_default()
    }

    pub fn is_held(&self, person: &Id<Person>) -> bool {
        self.holds.contains_key(person)
    }

    /// Also where nothing is owed.
    pub fn sum(
        &self,
        person: &Id<Person>,
        repos: &dyn Repos,
        ask: &Ask<'_>,
    ) -> Result<PaySum, Stop> {
        let sum = match self.kept(person, self.days) {
            Some(row) => of_kept(row),
            None => self.of_draft(person, self.draft(person)?)?,
        };
        named(sum, &self.studio, repos, ask)
    }

    fn of_draft(&self, person: &Id<Person>, made: Statement) -> Result<PaySum, DbFault> {
        let held = self.holds.get(person).cloned();
        let has_lines = !made.lines.is_empty();
        let is_missing = !(made.gaps.is_empty() && (made.late.is_empty() || has_lines));
        let state = match (&held, is_missing) {
            (Some(_), _) => PayState::Held,
            (None, true) => PayState::Open,
            (None, false) if has_lines => PayState::Ready,
            (None, false) => PayState::Nothing,
        };
        let carried = self.balance(person);
        Ok(PaySum {
            person_id: person.clone(),
            person: String::new(),
            state,
            statement_id: None,
            total: made.total,
            carried,
            to_pay: to_pay(made.total, carried)?,
            gaps: made.gaps,
            late: made.late,
            held_because: held,
            paid: None,
            may_change: false,
        })
    }

    /// Pay periods before this one for which something is still open.
    pub fn left_behind(&self, person: &Id<Person>, every: PayPeriod) -> Result<Vec<Days>, DbFault> {
        let mut found = Vec::new();
        let Some(first) = self.first_open else {
            return Ok(found);
        };
        let mut days = every.around(after(self.days.0, -1));
        while days.0 >= first {
            if self.is_open(person, days)? {
                found.push(days);
            }
            days = every.around(after(days.0, -1));
        }
        Ok(found)
    }

    /// Whether something of these days is owed or missing. Days that were released are not: what
    /// changed in them comes on the next statement.
    fn is_open(&self, person: &Id<Person>, days: Days) -> Result<bool, DbFault> {
        let made = self.owed(person, days)?;
        let released = self.worked.get(person).map_or(&[][..], |of| &of.released);
        let is_in = |day: Date, (from, until): Days| from <= day && day <= until;
        let is_open = |day: Date| is_in(day, days) && !released.iter().any(|one| is_in(day, *one));
        Ok(!made.gaps.is_empty() || made.lines.iter().any(|line| is_open(line.day)))
    }
}

/// With the name, and whether the caller can change it.
pub(super) fn named(
    sum: PaySum,
    studio: &Id<Studio>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<PaySum, Stop> {
    Ok(PaySum {
        person: name(&sum.person_id, repos)?,
        may_change: may_change(studio, &sum.person_id, ask)?,
        ..sum
    })
}

/// Never below zero.
pub(super) fn to_pay(total: Cents, carried: Cents) -> Result<Cents, DbFault> {
    let sum = total.plus(carried).map_err(|_| DbFault::TooLarge)?;
    Ok(sum.max(Cents::ZERO))
}

pub(super) fn of_kept(row: &StatementRow) -> PaySum {
    let state = match &row.paid {
        Some(_) => PayState::Paid,
        None if row.to_pay.is_zero() => PayState::Nothing,
        None => PayState::Released,
    };
    PaySum {
        person_id: row.person.clone(),
        person: String::new(),
        state,
        statement_id: Some(row.id.clone()),
        total: row.total,
        carried: row.carried,
        to_pay: row.to_pay,
        gaps: Vec::new(),
        late: Vec::new(),
        held_because: None,
        paid: row.paid.clone(),
        may_change: false,
    }
}
