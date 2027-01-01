//! A month of the books next to others, and what to look at before it is closed.

use std::collections::BTreeSet;
use std::rc::Rc;

use jiff::ToSpan;
use jiff::civil::Date;
use openmind_contract::books::{
    BeforeClosing, BookStudio, Compared, MonthReport, MonthReportLine, MonthState,
};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::books::Group;
use openmind_core::expense::{MonthLine, Spent, not_written_down};
use openmind_core::id::{Id, Merchant, Studio};
use openmind_core::money::{AmountError, Cents};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::MerchantRow;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::books::{for_the_company, merchant_or_first};
use crate::credit::studios_of;
use crate::pay::unreleased;
use crate::payouts::reading_of;
use crate::pieces::{Pieces, at_once, piece};

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMonthReport {
    /// Whose books. Left out, those of the first merchant.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
    /// Any day of the month, such as `2026-11-01`.
    #[schemars(with = "String")]
    pub month: Date,
}

fn too_large(_: AmountError) -> DbFault {
    DbFault::TooLarge
}

/// The first and last day of the month that is this many months before the one of a day.
fn month_before(day: Date, months: i32) -> Result<(Date, Date), DbFault> {
    let first = day.first_of_month().checked_sub(months.months());
    let first = first.map_err(|_| DbFault::TooLarge)?;
    Ok((first, first.last_of_month()))
}

struct Months<'a> {
    whose: &'a MerchantRow,
    month: Date,
    repos: &'a dyn Repos,
    pieces: Option<&'a Pieces>,
}

impl Months<'_> {
    fn spent(&self, months_ago: i32) -> Result<Rc<Spent>, DbFault> {
        let (from, until) = month_before(self.month, months_ago)?;
        let (id, repos) = (&self.whose.id, self.repos);
        let read = || {
            let sums = repos.expenses().sums(id, (from, until))?;
            Ok(Spent {
                totals: repos.books().totals(id, Some(from), until)?,
                on: sums.into_iter().collect(),
            })
        };
        // How much there is in a month is not known, so each has a turn of its own.
        piece(self.pieces, from.to_string(), at_once(self.pieces), read)
    }

    fn has(&self, months_ago: i32) -> Result<bool, DbFault> {
        let (from, until) = month_before(self.month, months_ago)?;
        self.repos.books().has_entries(&self.whose.id, from, until)
    }
}

/// This month, the one before, and the one a year before.
struct Three([Rc<Spent>; 3]);

impl Three {
    fn compared(
        &self,
        of: impl Fn(&Spent) -> Result<Cents, AmountError>,
    ) -> Result<Compared, DbFault> {
        let [now, before, year_before] = &self.0;
        Ok(Compared {
            amount: of(now).map_err(too_large)?,
            before: of(before).map_err(too_large)?,
            year_before: of(year_before).map_err(too_large)?,
        })
    }

    fn group(&self, group: Group) -> Result<Compared, DbFault> {
        self.compared(|month| {
            let totals = month.totals.iter();
            let of_group = totals.filter(|line| line.account.group() == group);
            Cents::sum(of_group.map(openmind_core::books::Line::plain))
        })
    }

    fn lines(&self) -> Result<Vec<MonthReportLine>, DbFault> {
        let mut known: BTreeSet<MonthLine> = BTreeSet::new();
        for month in &self.0 {
            known.extend(month.lines().map_err(too_large)?.into_keys());
        }
        let lines = known.into_iter().map(|line| {
            let amounts =
                self.compared(|month| Ok(month.lines()?.remove(&line).unwrap_or_default()))?;
            Ok(MonthReportLine {
                account: line.0.word().to_owned(),
                group: line.0.group(),
                expense: line.1,
                amounts,
            })
        });
        lines.collect()
    }
}

fn less(income: &Compared, costs: &Compared) -> Result<Compared, AmountError> {
    Ok(Compared {
        amount: income.amount.minus(costs.amount)?,
        before: income.before.minus(costs.before)?,
        year_before: income.year_before.minus(costs.year_before)?,
    })
}

/// What stands out in one studio.
fn of_studio(
    studio: &Id<Studio>,
    months: &Months<'_>,
    ask: &Ask<'_>,
) -> Result<Vec<BeforeClosing>, Stop> {
    let repos = months.repos;
    let (first, last) = month_before(months.month, 0)?;
    let name = repos.change_sets().name_of(studio.as_str())?;
    let name = name.unwrap_or_default();
    let mut found = Vec::new();
    if let Some((people, day)) = unreleased(studio, last, repos, ask)? {
        found.push(BeforeClosing::PayNotReleased {
            studio_id: studio.clone(),
            studio: name.clone(),
            people,
            day,
        });
    }
    let counted = repos.books().cash_counts(studio, 1)?.into_iter().next();
    let counted = counted.map(|(count, _)| months.whose.zone.day(count.at));
    let has_cash = !repos.books().cash_in(studio)?.is_zero();
    if has_cash && counted.is_none_or(|day| day < first) {
        found.push(BeforeClosing::CashNotCounted {
            studio_id: studio.clone(),
            studio: name,
        });
    }
    Ok(found)
}

/// Whether something of the month may still come from Stripe. An account that was disconnected is
/// never read again.
fn is_read_late(months: &Months<'_>) -> Result<bool, DbFault> {
    let (whose, repos) = (months.whose, months.repos);
    let account = repos.connections().last_card_account(&whose.id)?;
    if !account.is_some_and(|account| account.state.takes_cards()) {
        return Ok(false);
    }
    let (_, last) = month_before(months.month, 0)?;
    let reading = reading_of(&whose.id, repos)?;
    Ok(reading.is_none_or(|reading| whose.zone.day(reading.until) <= last))
}

fn to_do(three: &Three, months: &Months<'_>, ask: &Ask<'_>) -> Result<Vec<BeforeClosing>, Stop> {
    let repos = months.repos;
    let whose = months.whose;
    let mut found = Vec::new();
    for studio in studios_of(&whose.id, repos)? {
        found.extend(of_studio(&studio, months, ask)?);
    }
    let [now, before, _] = &three.0;
    let older = months.spent(2)?;
    let missing = not_written_down(now, [before, &older]);
    let missing = missing.into_iter();
    found.extend(missing.map(|expense| BeforeClosing::ExpenseMissing { expense }));
    if is_read_late(months)? {
        found.push(BeforeClosing::StripeNotRead);
    }
    let check = repos.books().last_check(&whose.id)?;
    if check.is_some_and(|check| !check.off.is_empty()) {
        found.push(BeforeClosing::BooksOff);
    }
    Ok(found)
}

fn studios(merchant: &Id<Merchant>, repos: &dyn Repos) -> Result<Vec<BookStudio>, DbFault> {
    let own = studios_of(merchant, repos)?;
    let all = repos.places().studios()?.into_iter();
    Ok(all
        .filter(|studio| own.contains(&studio.id))
        .map(|studio| BookStudio {
            studio_id: studio.id,
            name: studio.name,
        })
        .collect())
}

impl Query for GetMonthReport {
    type Answer = MonthReport;
    const FACTS: Facts = Facts {
        name: "month_report",
        path: "/api/v1/money/month",
        title: "A month next to others",
        description: "What a merchant earned and spent in a month, line by line, next to the month before and the same month a year before. For a month that is over and not closed, also what to look at first, such as pay that was not released.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            merchant_id: None,
            month: Date::constant(2026, 11, 1),
        }
    }

    fn needs(&self) -> Need {
        for_the_company(Permission::MoneyView)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MonthReport, Stop> {
        let whose = merchant_or_first(repos, self.merchant_id.as_ref())?;
        let months = Months {
            whose: &whose,
            month: self.month,
            repos,
            pieces: ask.pieces,
        };
        let (from, until) = month_before(self.month, 0)?;
        let three = Three([months.spent(0)?, months.spent(1)?, months.spent(12)?]);
        let today = whose.zone.day(ask.now);
        let closed = repos.books().closed_through(&whose.id)?;
        let state = match closed {
            Some(closed) if until <= closed => MonthState::Closed,
            Some(_) | None if until < today => MonthState::Over,
            Some(_) | None => MonthState::NotOver,
        };
        let to_do = match state {
            MonthState::Over => to_do(&three, &months, ask)?,
            MonthState::NotOver | MonthState::Closed => Vec::new(),
        };
        let (income, costs) = (three.group(Group::Income)?, three.group(Group::Cost)?);
        Ok(MonthReport {
            from,
            until,
            state,
            today,
            studios: studios(&whose.id, repos)?,
            has_before: months.has(1)?,
            has_year_before: months.has(12)?,
            lines: three.lines()?,
            result: less(&income, &costs).map_err(too_large)?,
            income,
            costs,
            tax: three.compared(Spent::tax_taken)?,
            to_do,
            currency: whose.currency.to_string(),
            merchant_id: whose.id.clone(),
        })
    }
}
