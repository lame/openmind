//! Releasing what people are owed, and saying that they got it.

use std::collections::BTreeSet;

use jiff::civil::Date;
use openmind_contract::me::Done;
use openmind_contract::pay::{MarkPayPaid, PayPaid, PayToRelease, ReleasePay};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Scope};
use openmind_core::books::{EntryKind, SourceKind, pay_paid, pay_released};
use openmind_core::id::{Id, Person, Studio};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_core::pay::{OwedLine, PaidHow};
use openmind_ports::decide::About;
use openmind_ports::repos::books::Source;
use openmind_ports::repos::pay::{Done as DoneBy, StatementRow};
use openmind_ports::repos::{DomainEvent, Repos};

use super::work::{Days, Work, to_pay};
use super::{books_of, check_may_change, decides_pay, period};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::board::zone;
use crate::books::{Happened, settle, sums, write_on};
use crate::form::Form;

/// More than any studio has, and few enough for one go.
const MOST_AT_ONCE: usize = 200;

fn happened<'a>(
    row: &'a StatementRow,
    kind: SourceKind,
    books: &'a KeepsBooks,
    ask: &Ask<'_>,
) -> Happened<'a> {
    Happened {
        merchant: books,
        studio: Some(&row.studio),
        at: ask.now,
        source: Source {
            kind,
            id: row.id.as_str().to_owned(),
        },
    }
}

/// Not twice the same one, and not too many.
fn check_each_once<T: Ord>(
    field: &'static str,
    all: impl ExactSizeIterator<Item = T>,
) -> Result<(), Stop> {
    let long = all.len();
    let mut form = Form::default();
    let once: BTreeSet<_> = all.collect();
    form.check(
        field,
        (1..=MOST_AT_ONCE).contains(&long) && once.len() == long,
    );
    Ok(form.finish()?)
}

/// A statement that is about to be kept.
struct Ready {
    row: StatementRow,
    lines: Vec<OwedLine>,
}

/// What is released has to be what the person saw, with nothing missing.
fn ready(one: &PayToRelease, days: Days, work: &Work, ask: &Ask<'_>) -> Result<Ready, Stop> {
    let person = &one.person_id;
    if work.kept(person, days).is_some() || work.is_held(person) {
        return Err(ProblemCode::WrongMoment.into());
    }
    let made = work.draft(person)?;
    let carried = work.balance(person);
    let pays = to_pay(made.total, carried)?;
    if (made.total, pays) != (one.total, one.to_pay) || made.lines.is_empty() {
        return Err(ProblemCode::ChangedMeanwhile.into());
    }
    if !made.gaps.is_empty() {
        return Err(ProblemCode::WrongMoment.into());
    }
    let row = StatementRow {
        id: ask.new_id()?,
        person: person.clone(),
        studio: work.studio.clone(),
        from: days.0,
        until: days.1,
        total: made.total,
        carried,
        to_pay: pays,
        paid: None,
    };
    Ok(Ready {
        row,
        lines: made.lines,
    })
}

/// Keeps it, and writes what it costs on the last day of the pay period.
fn release(
    Ready { row, lines }: &Ready,
    books: &KeepsBooks,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let by = DoneBy {
        by: ask.person()?,
        at: ask.now,
    };
    repos.pay().release(row, lines, by)?;
    let what = happened(row, SourceKind::PayStatement, books, ask);
    write_on(repos, ask, &what, row.until, sums(pay_released(row.total))?)?;
    let event = DomainEvent::PayReleased {
        person: row.person.clone(),
        statement: row.id.clone(),
    };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

/// Pay of several people at once, each asked by themselves.
fn pay_of<'a>(people: impl Iterator<Item = &'a Id<Person>>, studio: &Id<Studio>) -> Vec<About> {
    let there = About::at(Scope::Studio(studio.clone()));
    let each = people.map(|person| About {
        owner: Some(person.clone()),
        ..there.clone()
    });
    let mut all: Vec<_> = each.collect();
    if all.is_empty() {
        all.push(there);
    }
    all
}

impl Command for ReleasePay {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "release_pay",
        path: "/api/v1/pay/release",
        title: "Release pay statements",
        description: "Says that what people are owed for a pay period is right. Each can read their own from then on, it is a cost in the books, and it never changes any more. It moves no money.",
        from: CalledFrom::OwnPages,
        // Only a person says what is to be paid.
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            day: Date::constant(2027, 1, 4),
            people: vec![PayToRelease {
                person_id: Id::example(1),
                total: Cents::from(12_500),
                to_pay: Cents::from(12_500),
            }],
        }
    }

    fn needs(&self) -> Need {
        decides_pay(&self.studio_id)
    }

    fn about_each(&self, _repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Vec<About>, Stop> {
        let people = self.people.iter().map(|one| &one.person_id);
        Ok(pay_of(people, &self.studio_id))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        check_each_once("people", self.people.iter().map(|one| &one.person_id))?;
        let studio = &self.studio_id;
        let days = period(studio, self.day, repos)?;
        let books = books_of(studio, repos)?;
        // For one person it is not worth reading the work of everyone.
        let only = match self.people.as_slice() {
            [one] => Some(&one.person_id),
            _ => None,
        };
        let work = Work::load(studio, only, days, repos, ask)?;
        for one in &self.people {
            check_may_change(studio, &one.person_id, ask)?;
            release(&ready(one, days, &work, ask)?, &books, repos, ask)?;
        }
        Ok(Done {})
    }
}

/// Says that someone got their money, or takes that back.
fn mark(
    row: &StatementRow,
    paid: Option<&PayPaid>,
    books: &KeepsBooks,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    // Nothing to pay is never paid, and nobody is paid twice.
    if row.to_pay.is_zero() || row.paid.is_some() == paid.is_some() {
        return Err(ProblemCode::WrongMoment.into());
    }
    repos.pay().set_paid(&row.id, paid, ask.person()?)?;
    let what = happened(row, SourceKind::PaidStatement, books, ask);
    if let Some(paid) = paid {
        let entry = sums(pay_paid(paid.how, row.to_pay))?;
        write_on(repos, ask, &what, paid.on, entry)?;
    } else {
        settle(repos, ask, &what, EntryKind::InstructorPay, None)?;
    }
    let event = DomainEvent::PayPaid {
        person: row.person.clone(),
        statement: row.id.clone(),
        is_paid: paid.is_some(),
    };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

impl Command for MarkPayPaid {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "mark_pay_paid",
        path: "/api/v1/pay/mark-paid",
        title: "Say that people were paid",
        description: "Says on which day people got what their statements say, and how. Without that, it takes back that they were paid. It moves no money itself.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            statement_ids: vec![Id::example(1)],
            paid: Some(PayPaid {
                on: Date::constant(2027, 1, 20),
                how: PaidHow::Bank,
            }),
        }
    }

    fn needs(&self) -> Need {
        decides_pay(&self.studio_id)
    }

    fn about_each(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Vec<About>, Stop> {
        let rows = self
            .statement_ids
            .iter()
            .map(|id| repos.pay().statement(id));
        let rows: Vec<_> = rows.collect::<Result<_, _>>()?;
        let people = rows.iter().flatten().map(|row| &row.person);
        Ok(pay_of(people, &self.studio_id))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        check_each_once("statement_ids", self.statement_ids.iter())?;
        let books = books_of(&self.studio_id, repos)?;
        let today = zone(&self.studio_id, repos)?.day(ask.now);
        let paid = self.paid.as_ref();
        for id in &self.statement_ids {
            let row = repos.pay().statement(id)?;
            let row = row.filter(|row| row.studio == self.studio_id);
            let row = row.ok_or(ProblemCode::NotFound)?;
            check_may_change(&self.studio_id, &row.person, ask)?;
            let mut form = Form::default();
            let is_day = |on| row.from <= on && on <= today;
            form.check("paid", paid.is_none_or(|paid| is_day(paid.on)));
            form.finish()?;
            mark(&row, paid, &books, repos, ask)?;
        }
        Ok(Done {})
    }
}
