//! Every entry of the books, for the accountant.

use jiff::civil::Date;
use openmind_contract::books::{Journal, JournalInfo, JournalLine};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Id, JournalEntry, Merchant};
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::{JournalAsked, JournalRow};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::books::{for_the_company, merchant_or_first};
use crate::form::Form;

const PAGE: usize = 500;

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListJournal {
    /// Whose books. Left out, those of the first merchant.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
    /// The first day.
    #[schemars(with = "String")]
    pub from: Date,
    /// The last day. It counts too.
    #[schemars(with = "String")]
    pub until: Date,
    /// The entries after this one.
    #[serde(default)]
    pub after: Option<Id<JournalEntry>>,
}

impl Query for ListJournal {
    type Answer = Journal;
    const FACTS: Facts = Facts {
        name: "list_journal",
        path: "/api/v1/money/journal",
        title: "Every entry of the books",
        description: "The journal of a merchant over some days, 500 entries at a time, with the debits and credits of each. It has sums and the numbers of orders and passes, and no names of clients.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            merchant_id: None,
            from: Date::constant(2026, 11, 1),
            until: Date::constant(2026, 11, 30),
            after: None,
        }
    }

    fn needs(&self) -> Need {
        for_the_company(Permission::MoneyView)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Journal, Stop> {
        let mut form = Form::default();
        form.check("until", self.from <= self.until);
        form.finish()?;
        let merchant = merchant_or_first(repos, self.merchant_id.as_ref())?;
        let one_more = u32::try_from(PAGE).unwrap_or(u32::MAX).saturating_add(1);
        let rows = repos.books().journal(JournalAsked {
            merchant: &merchant.id,
            from: self.from,
            until: self.until,
            after: self.after.as_ref(),
            most: one_more,
        })?;
        let has_more = rows.len() > PAGE;
        let items: Vec<_> = rows.into_iter().take(PAGE).map(info).collect();
        let last = items.last().filter(|_| has_more);
        Ok(Journal {
            next: last.map(|one| one.entry_id.clone()),
            items,
            merchant_id: merchant.id,
            currency: merchant.currency.to_string(),
        })
    }
}

fn info(row: JournalRow) -> JournalInfo {
    let lines = row.lines.into_iter().map(|line| JournalLine {
        account: line.account.word().to_owned(),
        other_merchant_id: line.account.other_merchant().cloned(),
        amount: line.amount,
    });
    JournalInfo {
        entry_id: row.id,
        day: row.on_day,
        kind: row.kind,
        source: row.source.kind,
        source_id: row.source.id,
        studio: row.studio,
        payee: row.payee,
        lines: lines.collect(),
    }
}
