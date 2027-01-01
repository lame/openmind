//! What someone who works here can see of their own pay.

use jiff::civil::Date;
use openmind_contract::pay::{GetMyPay, MyPay, MyPayStatement};
use openmind_core::access::{ApiScope, Need};
use openmind_core::time_card::after;
use openmind_ports::repos::Repos;
use openmind_ports::repos::pay::StatementRow;

use super::currency;
use crate::action::{Ask, CalledFrom, Facts, Query, Stop};

const PAGE: usize = 12;

/// One page, and what to ask for next. Statements that end on the same day stay together.
fn page(mut rows: Vec<StatementRow>) -> (Vec<StatementRow>, Option<Date>) {
    let Some(next) = rows.get(PAGE).map(|row| row.until) else {
        return (rows, None);
    };
    rows.retain(|row| row.until > next);
    (rows, Some(after(next, 1)))
}

fn shown(row: StatementRow, repos: &dyn Repos) -> Result<MyPayStatement, Stop> {
    let studio = repos.change_sets().name_of(row.studio.as_str())?;
    Ok(MyPayStatement {
        studio: studio.unwrap_or_default(),
        currency: currency(&row.studio, repos)?,
        lines: repos.pay().lines(&row.id)?,
        statement_id: row.id,
        from: row.from,
        until: row.until,
        total: row.total,
        carried: row.carried,
        to_pay: row.to_pay,
        paid: row.paid,
    })
}

impl Query for GetMyPay {
    type Answer = MyPay;
    const FACTS: Facts = Facts {
        name: "get_my_pay",
        path: "/api/v1/me/pay",
        title: "My pay",
        description: "The caller's own pay statements that were released, the newest first, with every line and whether it was paid.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self { before: None }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MyPay, Stop> {
        ask.check_not_held_back()?;
        let most = u32::try_from(PAGE.saturating_add(1)).unwrap_or(u32::MAX);
        let rows = repos
            .pay()
            .statements_of(ask.person()?, self.before, most)?;
        let (rows, older) = page(rows);
        let items = rows.into_iter().map(|row| shown(row, repos));
        Ok(MyPay {
            items: items.collect::<Result<_, _>>()?,
            older,
        })
    }
}
