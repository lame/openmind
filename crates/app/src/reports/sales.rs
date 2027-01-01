//! What was sold, what went back, and what the visits to each instructor's sessions were worth.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::problem::ProblemCode;
use openmind_contract::reports::{
    GetSalesReport, ListReportSales, ReportSale, ReportSales, SalesBefore, SalesReport, SalesSum,
    SoldOf, WorthOf,
};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Id, Person, Product, Service};
use openmind_core::money::Cents;
use openmind_core::report::{Days, SalesBehind};
use openmind_ports::apart::Numbers;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::report_sales::{
    OpenFor, OrderBehindRow, OrdersBehind, OrdersPaid, SoldRow, WorthRow,
};
use serde::{Deserialize, Serialize};

use super::questions::{self, Asked, Counted};
use super::{Counter, Reader, Sums, Wanted, What, about_report};
use crate::action::{Ask, CalledFrom, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::pieces::Pieces;

const PAGE: u32 = 100;
pub(crate) const NEEDED: [Permission; 2] = [Permission::ReportsView, Permission::MoneyView];

/// Which studios, and that reports may be seen there too, is checked by [`Wanted::read`].
fn sees_sales() -> Need {
    Need::CanSomewhere(Permission::MoneyView)
}

fn plus(one: Cents, more: Cents) -> Result<Cents, DbFault> {
    one.plus(more).map_err(|_| DbFault::TooLarge)
}

fn all(amounts: impl IntoIterator<Item = Cents>) -> Result<Cents, DbFault> {
    Cents::sum(amounts).map_err(|_| DbFault::TooLarge)
}

/// These days at each of the studios, on its own clock.
fn spans(wanted: &Wanted, days: Days) -> Result<Vec<OpenFor>, DbFault> {
    let studios = wanted.studios.iter().zip(&wanted.zones);
    let spans = studios.map(|(studio, zone)| {
        let since = zone.start_of(days.from()).ok_or(DbFault::TooLarge)?;
        let after = days.until().tomorrow().ok();
        let before = after.and_then(|day| zone.start_of(day));
        Ok(OpenFor {
            studio: studio.clone(),
            since,
            before: before.ok_or(DbFault::TooLarge)?,
        })
    });
    spans.collect()
}

/// Amounts of two currencies have no sum, so such studios are asked about one by one.
pub(crate) fn currency(wanted: &Wanted, repos: &dyn Repos) -> Result<String, Stop> {
    let merchants = repos.books().merchants()?;
    let mut currencies = Vec::new();
    for studio in &wanted.studios {
        let rules = repos.places().rules(studio)?;
        let merchant = rules.map(|rules| rules.merchant);
        let merchant = merchants
            .iter()
            .find(|one| Some(&one.id) == merchant.as_ref());
        currencies.extend(merchant.map(|one| one.currency));
    }
    let first = currencies.first().copied();
    match first.filter(|first| currencies.iter().all(|one| one == first)) {
        Some(currency) => Ok(currency.to_string()),
        None => Err(ProblemCode::TwoCurrencies.into()),
    }
}

/// What one stretch of days brought in.
struct Took {
    sold: Vec<SoldRow>,
    worth: Vec<WorthRow>,
    sum: SalesSum,
}

/// The orders of some days, and each product once.
#[derive(Clone, Default)]
struct Orders {
    paid: OrdersPaid,
    sold: BTreeMap<Id<Product>, SoldRow>,
}

impl Orders {
    fn add(&mut self, paid: &OrdersPaid, sold: &[SoldRow]) -> Result<(), DbFault> {
        self.paid = OrdersPaid {
            orders: self.paid.orders.saturating_add(paid.orders),
            tips: plus(self.paid.tips, paid.tips)?,
            tax: plus(self.paid.tax, paid.tax)?,
        };
        for more in sold {
            let Some(row) = self.sold.get_mut(&more.product) else {
                self.sold.insert(more.product.clone(), more.clone());
                continue;
            };
            row.count = row.count.saturating_add(more.count);
            row.sold = plus(row.sold, more.sold)?;
            row.discounts = plus(row.discounts, more.discounts)?;
            row.refunded = plus(row.refunded, more.refunded)?;
        }
        Ok(())
    }
}

fn orders(counter: Counter<'_>, days: Days) -> Result<Orders, DbFault> {
    let sales = counter.numbers.report_sales();
    let all = counter.by_parts(
        What::of("orders", days),
        |days| {
            let spans = spans(counter.wanted, days)?;
            Ok((sales.paid(&spans)?, sales.sold(&spans)?))
        },
        |all: &mut Orders, (paid, sold)| all.add(&paid, &sold),
    )?;
    Ok(all.sum.clone())
}

/// What visits were worth, by service and instructor.
#[derive(Default)]
struct Worth(BTreeMap<By, Cents>);

type By = (Id<Service>, Option<Id<Person>>);

fn worth(counter: Counter<'_>, days: Days) -> Result<Vec<WorthRow>, DbFault> {
    let sales = counter.numbers.report_sales();
    let all = counter.by_parts(
        What::of("worth", days),
        |days| sales.worth(counter.wanted.asked(days)),
        |all: &mut Worth, rows| {
            for row in rows {
                let sum = all.0.entry((row.service, row.instructor)).or_default();
                *sum = plus(*sum, row.worth)?;
            }
            Ok(())
        },
    )?;
    let all = all.sum.0.iter().filter(|(_, worth)| **worth != Cents::ZERO);
    let rows = all.map(|((service, instructor), worth)| WorthRow {
        service: service.clone(),
        instructor: instructor.clone(),
        worth: *worth,
    });
    Ok(rows.collect())
}

fn took(counter: Counter<'_>, days: Days) -> Result<Took, DbFault> {
    let Orders { paid, sold } = orders(counter, days)?;
    let (gifts, sold): (Vec<_>, Vec<_>) = sold.into_values().partition(|row| row.is_gift_card);
    let worth = worth(counter, days)?;
    let discounts = sold.iter().chain(&gifts).map(|row| row.discounts);
    let sum = SalesSum {
        orders: paid.orders,
        sold: all(sold.iter().map(|row| row.sold))?,
        discounts: all(discounts)?,
        gift_cards: all(gifts.iter().map(|row| row.sold))?,
        refunded: all(sold.iter().map(|row| row.refunded))?,
        tips: paid.tips,
        tax: paid.tax,
        visits_worth: all(worth.iter().map(|row| row.worth))?,
    };
    Ok(Took { sold, worth, sum })
}

fn products(rows: Vec<SoldRow>, counter: Counter<'_>) -> Result<Vec<SoldOf>, DbFault> {
    let lines = rows.into_iter().map(|row| {
        let name = counter.numbers.name_of(row.product.as_str())?;
        Ok(SoldOf {
            name: name.unwrap_or_default().trim().to_owned(),
            product_id: row.product,
            count: row.count,
            sold: row.sold,
            discounts: row.discounts,
            refunded: row.refunded,
        })
    });
    let mut lines: Vec<_> = lines.collect::<Result<_, DbFault>>()?;
    lines.sort_by(|one, other| (other.sold, &one.name).cmp(&(one.sold, &other.name)));
    Ok(lines)
}

fn worth_of(sums: Sums<Cents>, counter: Counter<'_>) -> Result<Vec<WorthOf>, DbFault> {
    let lines = counter.named(sums)?.into_iter();
    let lines = lines.map(|(id, name, worth)| WorthOf { id, name, worth });
    Ok(lines.collect())
}

fn report(counter: Counter<'_>, currency: &str) -> Result<SalesReport, DbFault> {
    let wanted = counter.wanted;
    let before = wanted.before;
    let now = took(counter, wanted.days)?;
    let then = took(counter, before)?;
    let (mut services, mut instructors) = (Sums::new(), Sums::new());
    for row in now.worth {
        add_worth(&mut services, row.service.as_str(), row.worth)?;
        if let Some(instructor) = &row.instructor {
            add_worth(&mut instructors, instructor.as_str(), row.worth)?;
        }
    }
    Ok(SalesReport {
        from: wanted.days.from(),
        until: wanted.days.until(),
        counted_until: wanted.now,
        currency: currency.to_owned(),
        total: now.sum,
        before: SalesBefore {
            from: before.from(),
            until: before.until(),
            sum: then.sum,
        },
        by_product: products(now.sold, counter)?,
        by_service: worth_of(services, counter)?,
        by_instructor: worth_of(instructors, counter)?,
    })
}

fn add_worth(sums: &mut Sums<Cents>, id: &str, more: Cents) -> Result<(), DbFault> {
    let sum = sums.entry(id.to_owned()).or_default();
    *sum = plus(*sum, more)?;
    Ok(())
}

/// What these days brought in.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct WhatSold {
    pub wanted: Wanted,
    /// That of all these studios: [`currency`].
    pub currency: String,
}

impl From<WhatSold> for Asked {
    fn from(asked: WhatSold) -> Self {
        Self::Sales(asked)
    }
}

impl Counted for WhatSold {
    type Answer = SalesReport;

    fn count(
        &self,
        numbers: &dyn Numbers,
        pieces: Option<&Pieces>,
    ) -> Result<SalesReport, DbFault> {
        let counter = Counter {
            wanted: &self.wanted,
            numbers,
            pieces,
        };
        report(counter, &self.currency)
    }

    fn stood_at(answer: &mut SalesReport, until: Timestamp) {
        answer.counted_until = until;
    }
}

/// The orders behind a number of these days.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct WhichOrders {
    wanted: Wanted,
    currency: String,
    number: SalesBehind,
    product: Option<Id<Product>>,
    below: Option<u32>,
}

impl From<WhichOrders> for Asked {
    fn from(asked: WhichOrders) -> Self {
        Self::Orders(asked)
    }
}

impl Counted for WhichOrders {
    type Answer = ReportSales;

    fn count(&self, numbers: &dyn Numbers, _: Option<&Pieces>) -> Result<ReportSales, DbFault> {
        let behind = OrdersBehind {
            number: self.number,
            product: self.product.as_ref(),
            below: self.below,
            most: PAGE.saturating_add(1),
        };
        let wanted = &self.wanted;
        let spans = spans(wanted, wanted.days)?;
        let rows = numbers.report_sales().orders_behind(&spans, behind)?;
        let page = usize::try_from(PAGE).unwrap_or(usize::MAX);
        let has_more = rows.len() > page;
        let items = rows.into_iter().take(page).map(|row| line(row, wanted));
        Ok(ReportSales {
            counted_until: wanted.now,
            currency: self.currency.clone(),
            has_more,
            items: items.collect(),
        })
    }

    fn stood_at(answer: &mut ReportSales, until: Timestamp) {
        answer.counted_until = until;
    }
}

impl Query for GetSalesReport {
    type Answer = SalesReport;
    const FACTS: Facts = Facts {
        name: "sales_report",
        path: "/api/v1/reports/sales",
        title: "What was sold",
        description: "Sales, discounts, refunds, tips and tax over at most a year, by product, beside the days before, and what the visits were worth by service and by instructor. Only for those who may see money.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    const RULED_BY: RuledBy = RuledBy::TakesThere;

    fn example() -> Self {
        Self {
            studio_id: None,
            from: Date::constant(2026, 1, 1),
            until: Date::constant(2026, 1, 31),
        }
    }

    fn needs(&self) -> Need {
        sees_sales()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_report(self.studio_id.as_ref(), &NEEDED, Risk::Draft, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SalesReport, Stop> {
        let (studio, days) = (self.studio_id.as_ref(), (self.from, self.until));
        let wanted = Wanted::read(studio, days, &NEEDED, repos, Reader::of(ask))?;
        let currency = currency(&wanted, repos)?;
        let asked = WhatSold { wanted, currency };
        Ok(questions::ask(&asked, repos, ask.pieces)?)
    }
}

fn line(row: OrderBehindRow, wanted: &Wanted) -> ReportSale {
    let mut places = wanted.studios.iter().zip(&wanted.zones);
    let zone = places.find(|(studio, _)| **studio == row.studio);
    let name = row.buyer;
    ReportSale {
        order_id: row.order,
        number: row.number,
        buyer_name: name.map(|name| format!("{} {}", name.given, name.family).trim().to_owned()),
        amount: row.amount,
        on_day: zone.map_or_else(|| wanted.days.until(), |(_, zone)| zone.day(row.at)),
    }
}

impl Query for ListReportSales {
    type Answer = ReportSales;
    const FACTS: Facts = Facts {
        name: "report_orders",
        path: "/api/v1/reports/orders",
        title: "The orders behind a number",
        description: "The orders behind one number of the sales, such as those with a discount, the latest first, a hundred at a time. Only for those who may see money.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    const RULED_BY: RuledBy = RuledBy::TakesThere;

    fn example() -> Self {
        Self {
            number: SalesBehind::Refunded,
            studio_id: None,
            from: Date::constant(2026, 1, 1),
            until: Date::constant(2026, 1, 31),
            product_id: None,
            below: None,
        }
    }

    fn needs(&self) -> Need {
        sees_sales()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_report(self.studio_id.as_ref(), &NEEDED, Risk::Draft, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ReportSales, Stop> {
        if self.number == SalesBehind::Tips && self.product_id.is_some() {
            return Err(Refusal::wrong("product_id").into());
        }
        let (studio, days) = (self.studio_id.as_ref(), (self.from, self.until));
        let wanted = Wanted::read(studio, days, &NEEDED, repos, Reader::of(ask))?;
        let asked = WhichOrders {
            currency: currency(&wanted, repos)?,
            wanted,
            number: self.number,
            product: self.product_id.clone(),
            below: self.below,
        };
        Ok(questions::ask(&asked, repos, ask.pieces)?)
    }
}
