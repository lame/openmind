//! What each day brought in, and what was begun at a desk and is not paid yet.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use jiff::SignedDuration;
use jiff::civil::Date;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sales::{GetSalesDays, ListUnfinishedSales, Orders, SalesDay, SalesDays};
use openmind_core::access::{ApiScope, Need};
use openmind_core::id::{Id, Studio};
use openmind_core::money::Cents;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::orders::{Moved, Span};

use super::lists::{all, sees_sales};
use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::schedule::days;

const MOST_DAYS: i32 = 31;
/// At one time at the desks of a studio.
const MOST_UNFINISHED: u32 = 50;
/// Long after the slowest card payment is settled.
const LOOKS_BACK: SignedDuration = SignedDuration::from_hours(31 * 24);

/// From the start of one day to the end of another, on the clock of a studio.
pub fn span(
    studio: &Id<Studio>,
    (from, to): (Date, Date),
    repos: &dyn Repos,
) -> Result<Span, Stop> {
    let zone = zone_of(studio, repos)?;
    let after = to.tomorrow().ok();
    Ok(Span {
        since: zone.start_of(from).ok_or(DbFault::TooLarge)?,
        before: after
            .and_then(|day| zone.start_of(day))
            .ok_or(DbFault::TooLarge)?,
    })
}

fn zone_of(studio: &Id<Studio>, repos: &dyn Repos) -> Result<openmind_core::zone::Zone, Stop> {
    let mut studios = repos.places().studios()?.into_iter();
    let studio = studios.find(|one| one.id == *studio);
    Ok(studio.ok_or(ProblemCode::NotFound)?.time_zone)
}

#[derive(Default)]
struct Sums {
    sales: u32,
    total: Cents,
    paid_back: Cents,
}

fn plus(one: Cents, more: Cents) -> Result<Cents, DbFault> {
    one.plus(more).map_err(|_| DbFault::TooLarge)
}

impl Query for GetSalesDays {
    type Answer = SalesDays;
    const FACTS: Facts = Facts {
        name: "get_sales_days",
        path: "/api/v1/desk/sales/days",
        title: "What each day brought in",
        description: "How many sales a studio made on each day, what was paid for them with tax and tips, and what went back on that day. At most 31 days, on the clock of the studio. What was paid with credit or a gift card counts too, so this is no sum of new money.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            from: "2027-01-01".into(),
            to: "2027-01-31".into(),
        }
    }

    fn needs(&self) -> Need {
        sees_sales(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<SalesDays, Stop> {
        let within = span(
            &self.studio_id,
            days(&self.from, &self.to, MOST_DAYS)?,
            repos,
        )?;
        let zone = zone_of(&self.studio_id, repos)?;
        let of = |one: &Moved| (Reverse(zone.day(one.at)), one.currency);
        let mut sums: BTreeMap<_, Sums> = BTreeMap::new();
        for sale in repos.orders().taken(&self.studio_id, within)? {
            let day = sums.entry(of(&sale)).or_default();
            day.sales = day.sales.saturating_add(1);
            day.total = plus(day.total, sale.amount)?;
        }
        for back in repos.orders().given_back(&self.studio_id, within)? {
            let day = sums.entry(of(&back)).or_default();
            day.paid_back = plus(day.paid_back, back.amount)?;
        }
        let items = sums
            .into_iter()
            .map(|((Reverse(day), currency), sums)| SalesDay {
                day,
                currency: currency.to_string(),
                sales: sums.sales,
                total: sums.total,
                paid_back: sums.paid_back,
            });
        Ok(SalesDays {
            items: items.collect(),
        })
    }
}

impl Query for ListUnfinishedSales {
    type Answer = Orders;
    const FACTS: Facts = Facts {
        name: "list_unfinished_sales",
        path: "/api/v1/desk/sales/unfinished",
        title: "Sales that wait to be paid",
        description: "What someone began to sell at a desk and nobody has paid yet, the newest first. Each holds its prices for half an hour and can be paid or called off until then. One whose card payment is still on its way stays until that is settled.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_sales(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Orders, Stop> {
        let since = ask.now.checked_sub(LOOKS_BACK).unwrap_or(ask.now);
        let rows = repos
            .orders()
            .unfinished(&self.studio_id, ask.now, since, MOST_UNFINISHED)?;
        all(rows, repos, ask.now)
    }
}
