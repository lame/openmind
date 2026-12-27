//! The drawer of a studio: what should be in it, and counting what is.

use openmind_contract::books::{CashCounted, CashDrawer, CountCash};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::Need;
use openmind_core::books::{SourceKind, cash_counted};
use openmind_core::id::{Id, Studio};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::{CashCountRow, MerchantRow, Source};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::books::{Happened, merchant, sums, write};
use crate::form::Form;
use crate::sales::lists::sees_sales;
use crate::sales::sells_at;

const MOST: u32 = 50;
const LONGEST_NOTE: usize = 300;

pub(crate) fn merchant_of(studio: &Id<Studio>, repos: &dyn Repos) -> Result<MerchantRow, Stop> {
    let rules = repos.places().rules(studio)?;
    let rules = rules.ok_or(ProblemCode::NotFound)?;
    merchant(repos, Some(&rules.merchant))
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetCashDrawer {
    pub studio_id: Id<Studio>,
}

impl Query for GetCashDrawer {
    type Answer = CashDrawer;
    const FACTS: Facts = Facts {
        name: "get_cash_drawer",
        path: "/api/v1/money/cash",
        title: "The cash drawer",
        description: "What should be in the cash drawer of a studio by the books, and the last times it was counted.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_sales(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<CashDrawer, Stop> {
        drawer(&self.studio_id, repos)
    }
}

fn drawer(studio: &Id<Studio>, repos: &dyn Repos) -> Result<CashDrawer, Stop> {
    let merchant = merchant_of(studio, repos)?;
    let counts = repos.books().cash_counts(studio, MOST)?.into_iter();
    let items = counts.map(|(row, by_name)| CashCounted {
        cash_count_id: row.id,
        at: row.at,
        by_name,
        expected: row.expected,
        counted: row.counted,
        banked: row.banked,
        note: row.note,
    });
    Ok(CashDrawer {
        currency: merchant.currency.to_string(),
        expected: repos.books().cash_in(studio)?,
        items: items.collect(),
    })
}

impl Command for CountCash {
    type Done = CashDrawer;
    const FACTS: Facts = Facts {
        name: "count_cash",
        path: "/api/v1/money/cash/count",
        title: "Count the cash drawer",
        description: "Says how much is in the cash drawer of a studio, and how much of it was then taken to the bank. The books follow the count. What is missing is a cost.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            expected: Cents::ZERO,
            counted: Cents::ZERO,
            banked: Cents::ZERO,
            note: None,
        }
    }

    fn needs(&self) -> Need {
        sells_at(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CashDrawer, Stop> {
        let mut form = Form::default();
        form.check("counted", self.counted >= Cents::ZERO);
        let is_there = self.banked >= Cents::ZERO && self.banked <= self.counted;
        form.check("banked", is_there);
        let note = self.note.as_deref().filter(|note| !note.trim().is_empty());
        let note = note.map(|note| form.text("note", note, LONGEST_NOTE));
        form.finish()?;
        let merchant = merchant_of(&self.studio_id, repos)?;
        let books = KeepsBooks::check(merchant.id, merchant.zone, merchant.state);
        let books = books.ok_or(ProblemCode::NotLive)?;
        let expected = repos.books().cash_in(&self.studio_id)?;
        if expected != self.expected {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        let row = CashCountRow {
            id: ask.new_id()?,
            merchant: books.id().clone(),
            studio: self.studio_id.clone(),
            by: ask.person()?.clone(),
            expected,
            counted: self.counted,
            banked: self.banked,
            note,
            at: ask.now,
        };
        repos.books().add_cash_count(&row)?;
        let what = Happened {
            merchant: &books,
            studio: Some(&self.studio_id),
            at: ask.now,
            source: Source {
                kind: SourceKind::CashCount,
                id: row.id.as_str().to_owned(),
            },
        };
        let entry = sums(cash_counted(row.expected, row.counted, row.banked))?;
        write(repos, ask, &what, entry)?;
        drawer(&self.studio_id, repos)
    }
}
