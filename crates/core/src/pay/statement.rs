//! A statement: what is owed for some days, and why.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    Agreed, ClassIncome, DaysOfSalary, HOUR, HoursAtRate, Known, PayAbout, PayBasis, PayGap,
    PayPart, PayTerms, Taught, for_part, for_session, part_of, salary_before, worth,
};
use crate::id::{Id, PayExtra};
use crate::money::{AmountError, Cents};
use crate::time_card::{Week, after};

/// The time that someone wrote down for a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoursOn {
    pub day: Date,
    pub minutes: u32,
    /// Its week is.
    pub is_approved: bool,
}

/// Something a person added to what is owed, or took off when it is below zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extra {
    pub id: Id<PayExtra>,
    pub day: Date,
    pub label: String,
    pub amount: Cents,
}

/// What was released for something so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paid {
    pub about: PayAbout,
    pub label: String,
    /// The day it was for.
    pub day: Date,
    pub amount: Cents,
}

/// All that is known of the work of a person in a studio, over the days of the statement and of
/// those before it that were released.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Worked {
    pub taught: Vec<Taught>,
    pub hours: Vec<HoursOn>,
    pub extras: Vec<Extra>,
    /// One for each thing.
    pub paid: Vec<Paid>,
    /// The first and last days of the statements that were released, not older than the rest of this.
    pub released: Vec<(Date, Date)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OwedLine {
    pub about: PayAbout,
    /// The name of the service, or what a person wrote. Empty for hours and a salary.
    pub label: String,
    #[schemars(with = "String")]
    pub day: Date,
    pub basis: PayBasis,
    /// What it is worth altogether.
    pub worth: Cents,
    /// What an earlier statement paid for it.
    pub paid_before: Cents,
    /// What this statement pays. Below zero, it was paid too much before.
    pub amount: Cents,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Statement {
    /// By day.
    pub lines: Vec<OwedLine>,
    /// Empty: it can be released.
    pub gaps: Vec<PayGap>,
    /// What is missing for days that were released already. It holds nothing up, and comes on a later
    /// statement once it is known.
    pub late: Vec<PayGap>,
    pub total: Cents,
}

/// Something that may be paid.
struct Item {
    about: PayAbout,
    label: String,
    day: Date,
    found: Found,
}

enum Found {
    Worth(Cents, PayBasis),
    /// It is part of a salary, or is not paid.
    Nothing,
    Gap(PayGap),
}

/// What is owed for these days, and for what changed in days that were released before.
pub fn statement(
    agreed: &[Agreed],
    worked: &Worked,
    days: (Date, Date),
) -> Result<Statement, AmountError> {
    let mut made = Statement::default();
    let mut paid: BTreeMap<_, _> = worked.paid.iter().map(|one| (&one.about, one)).collect();
    let items = items(agreed, worked, days)?;
    for item in &items {
        let before = paid.remove(&item.about);
        let is_new = is_in(item.day, days);
        let was_released = worked.released.iter().any(|days| is_in(item.day, *days));
        if is_new || was_released {
            add(&mut made, item, before, was_released)?;
        }
    }
    for gone in paid.into_values() {
        let is_told = worked.released.iter().any(|days| is_in(gone.day, *days));
        if is_told && !gone.amount.is_zero() {
            made.lines.push(taken_back(gone));
        }
    }
    made.lines.sort_by(|one, other| {
        (one.day, &one.label, &one.about).cmp(&(other.day, &other.label, &other.about))
    });
    made.total = Cents::sum(made.lines.iter().map(|line| line.amount))?;
    Ok(made)
}

fn is_in(day: Date, (from, until): (Date, Date)) -> bool {
    from <= day && day <= until
}

fn taken_back(gone: &Paid) -> OwedLine {
    OwedLine {
        about: gone.about.clone(),
        label: gone.label.clone(),
        day: gone.day,
        basis: PayBasis::Gone,
        worth: Cents::ZERO,
        paid_before: gone.amount,
        amount: gone.amount.negated(),
    }
}

fn add(
    made: &mut Statement,
    item: &Item,
    before: Option<&Paid>,
    was_released: bool,
) -> Result<(), AmountError> {
    let paid = before.map_or(Cents::ZERO, |paid| paid.amount);
    let (worth, basis) = match &item.found {
        Found::Worth(worth, basis) => (*worth, basis.clone()),
        Found::Nothing if paid.is_zero() => return Ok(()),
        Found::Nothing => (Cents::ZERO, PayBasis::Gone),
        Found::Gap(gap) => {
            let gaps = if was_released {
                &mut made.late
            } else {
                &mut made.gaps
            };
            gaps.push(gap.clone());
            return Ok(());
        }
    };
    let amount = worth.minus(paid)?;
    if amount.is_zero() && (before.is_some() || was_released) {
        return Ok(());
    }
    made.lines.push(OwedLine {
        about: item.about.clone(),
        label: item.label.clone(),
        day: item.day,
        basis,
        worth,
        paid_before: paid,
        amount,
    });
    Ok(())
}

fn items(agreed: &[Agreed], worked: &Worked, days: (Date, Date)) -> Result<Vec<Item>, AmountError> {
    let mut all = Vec::new();
    let taught = worked.taught.iter();
    for taught in taught.filter(|taught| taught.known != Known::Ahead) {
        all.push(session(agreed, taught)?);
    }
    let mut weeks: BTreeMap<Date, Vec<&HoursOn>> = BTreeMap::new();
    for hours in &worked.hours {
        let monday = Week::of(hours.day).monday();
        weeks.entry(monday).or_default().push(hours);
    }
    for (monday, hours) in weeks {
        all.push(hours_of(agreed, monday, &hours)?);
    }
    for monday in mondays(&worked.released, days) {
        all.extend(salary(agreed, monday)?);
    }
    all.extend(worked.extras.iter().map(|extra| Item {
        about: PayAbout::Extra(extra.id.clone()),
        label: extra.label.clone(),
        day: extra.day,
        found: Found::Worth(extra.amount, PayBasis::Extra),
    }));
    Ok(all)
}

/// The weeks that these days are made of. They begin on a Monday and end on a Sunday.
fn mondays(released: &[(Date, Date)], days: (Date, Date)) -> BTreeSet<Date> {
    let all = released.iter().copied().chain([days]);
    all.flat_map(|(from, until)| {
        let first = Week::of(from).monday();
        // On the last day that a calendar has, there is no later one.
        let later = |monday: &Date| Some(after(*monday, 7)).filter(|next| next > monday);
        std::iter::successors(Some(first), later).take_while(move |monday| *monday <= until)
    })
    .collect()
}

fn session(agreed: &[Agreed], taught: &Taught) -> Result<Item, AmountError> {
    let terms = for_session(agreed, &taught.service, taught.day).map(|one| one.terms);
    Ok(Item {
        about: PayAbout::Session(taught.session.clone()),
        label: taught.label.clone(),
        day: taught.day,
        found: session_worth(terms, taught)?,
    })
}

fn session_worth(terms: Option<PayTerms>, taught: &Taught) -> Result<Found, AmountError> {
    let (session_id, label, day) = (taught.session.clone(), taught.label.clone(), taught.day);
    let Some(terms) = terms else {
        let gap = PayGap::NoTermsForSession {
            session_id,
            label,
            day,
        };
        return Ok(Found::Gap(gap));
    };
    if !taught.counts_for(&terms) {
        return Ok(Found::Nothing);
    }
    if taught.known != Known::Final && follows_people(&terms) {
        let gap = PayGap::NotFinal {
            session_id,
            label,
            day,
        };
        return Ok(Found::Gap(gap));
    }
    let Some((worth, people)) = worth(&terms, taught)? else {
        return Ok(Found::Nothing);
    };
    let is_share = matches!(terms, PayTerms::Share { .. });
    let basis = PayBasis::Session {
        terms,
        people,
        minutes: taught.minutes,
        income: is_share.then_some(ClassIncome {
            brought_in: taught.brought_in,
            member_visits: taught.member_visits,
        }),
    };
    Ok(Found::Worth(worth, basis))
}

/// Whether pay depends on who came.
fn follows_people(terms: &PayTerms) -> bool {
    match terms {
        PayTerms::PerSession { bonus, .. } => bonus.is_some(),
        PayTerms::PerPerson { .. } | PayTerms::Share { .. } => true,
        PayTerms::PerTaughtHour { .. }
        | PayTerms::Hourly { .. }
        | PayTerms::Salary { .. }
        | PayTerms::NotPaidHere => false,
    }
}

/// The hours of a week. A new rate can begin in the middle of it.
fn hours_of(agreed: &[Agreed], monday: Date, hours: &[&HoursOn]) -> Result<Item, AmountError> {
    let mut parts: BTreeMap<Cents, u32> = BTreeMap::new();
    let mut has_no_terms = false;
    for one in hours {
        let own = for_part(agreed, PayPart::Hours, one.day);
        match own.map(|own| own.terms) {
            Some(PayTerms::Hourly { rate }) => {
                let minutes = parts.entry(rate).or_default();
                *minutes = minutes.saturating_add(one.minutes);
            }
            _ => has_no_terms |= for_part(agreed, PayPart::Rest, one.day).is_none(),
        }
    }
    let found = if has_no_terms {
        Found::Gap(PayGap::NoTermsForHours { monday })
    } else if parts.is_empty() {
        Found::Nothing
    } else if hours.iter().any(|one| !one.is_approved) {
        Found::Gap(PayGap::HoursNotApproved { monday })
    } else {
        let worth = parts
            .iter()
            .map(|(rate, minutes)| part_of(*rate, *minutes, HOUR));
        let worth = Cents::sum(worth.collect::<Result<Vec<_>, _>>()?)?;
        let parts = parts.into_iter();
        let parts = parts.map(|(rate, minutes)| HoursAtRate { rate, minutes });
        Found::Worth(
            worth,
            PayBasis::Hours {
                parts: parts.collect(),
            },
        )
    };
    Ok(Item {
        about: PayAbout::Hours(monday),
        label: String::new(),
        day: monday,
        found,
    })
}

/// What the salary is for a week, if there is one then.
fn salary(agreed: &[Agreed], monday: Date) -> Result<Option<Item>, AmountError> {
    let mut parts: Vec<DaysOfSalary> = Vec::new();
    let mut worth = Cents::ZERO;
    for nth in 0..7 {
        let day = after(monday, nth);
        let own = for_part(agreed, PayPart::Rest, day);
        let Some(PayTerms::Salary { yearly }) = own.map(|own| own.terms) else {
            continue;
        };
        let more = salary_before(yearly, after(day, 1))?.minus(salary_before(yearly, day)?)?;
        worth = worth.plus(more)?;
        match parts.last_mut().filter(|last| last.yearly == yearly) {
            Some(last) => last.days = last.days.saturating_add(1),
            None => parts.push(DaysOfSalary { yearly, days: 1 }),
        }
    }
    Ok((!parts.is_empty()).then(|| Item {
        about: PayAbout::Salary(monday),
        label: String::new(),
        day: monday,
        found: Found::Worth(worth, PayBasis::Salary { parts }),
    }))
}
