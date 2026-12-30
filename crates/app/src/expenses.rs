//! What a studio spends besides what the books know by themselves: writing it down, and taking it back.

use jiff::civil::Date;
use openmind_contract::expenses::{AddExpense, ExpenseAdded, ExpenseInfo, Expenses, RemoveExpense};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::books::{EntryKind, SourceKind, spent};
use openmind_core::expense::{ExpenseKind, PaidFrom};
use openmind_core::id::{Expense, Id, Merchant};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_core::time_card::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::books::{LastEntry, MerchantRow, Source, Standing};
use openmind_ports::repos::expenses::{ExpenseRow, SpentRow};
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::books::{
    Happened, for_the_company, keeper, merchant, merchant_or_first, open_day, sums, take_back,
    write_on,
};
use crate::form::Form;

/// More than any studio writes down in a month.
const MOST: u32 = 500;
const LONGEST_PAYEE: usize = 100;
const LONGEST_NOTE: usize = 300;
/// How long ago something can have been paid.
const LOOKS_BACK: i32 = 366;

fn source(id: &Id<Expense>) -> Source {
    Source {
        kind: SourceKind::Expense,
        id: id.as_str().to_owned(),
    }
}

fn changed(row: &ExpenseRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let event = DomainEvent::ExpenseChanged {
        merchant: row.merchant.clone(),
        expense: row.id.clone(),
    };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListExpenses {
    /// Whose books. Left out, those of the first merchant.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
    /// The first day.
    #[schemars(with = "String")]
    pub from: Date,
    /// The last day. It counts too.
    #[schemars(with = "String")]
    pub until: Date,
}

impl Query for ListExpenses {
    type Answer = Expenses;
    const FACTS: Facts = Facts {
        name: "list_expenses",
        path: "/api/v1/money/expenses",
        title: "What was spent",
        description: "The bills that a person wrote down, such as rent and supplies, by the day they count in the books. Fees of Stripe and pay for people who work here are not in it: money_statement has them.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            merchant_id: None,
            from: Date::constant(2026, 11, 1),
            until: Date::constant(2026, 11, 30),
        }
    }

    fn needs(&self) -> Need {
        for_the_company(Permission::MoneyView)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Expenses, Stop> {
        let mut form = Form::default();
        form.check("until", self.from <= self.until);
        form.finish()?;
        let merchant = merchant_or_first(repos, self.merchant_id.as_ref())?;
        let days = (self.from, self.until);
        let one_more = MOST.saturating_add(1);
        let rows = repos.expenses().spent(&merchant.id, days, one_more)?;
        let has_more = u32::try_from(rows.len()).is_ok_and(|long| long > MOST);
        let studios = repos.places().studios()?;
        let shown = rows.into_iter().zip(0..MOST).map(|(row, _)| {
            let studio = studios
                .iter()
                .find(|studio| row.expense.studio.as_ref() == Some(&studio.id));
            info(row, studio.map(|studio| studio.name.clone()))
        });
        Ok(Expenses {
            items: shown.collect(),
            has_more,
            merchant_id: merchant.id,
            currency: merchant.currency.to_string(),
        })
    }
}

fn info(
    SpentRow {
        expense,
        counts_on,
        amount,
    }: SpentRow,
    studio: Option<String>,
) -> ExpenseInfo {
    ExpenseInfo {
        expense_id: expense.id,
        studio_id: expense.studio,
        studio,
        day: expense.day,
        counts_on,
        kind: expense.kind,
        payee: expense.payee,
        amount,
        from: expense.from,
        note: expense.note,
        is_removed: expense.is_removed,
    }
}

/// Whether the studio is one of this merchant. Only money from a drawer needs one.
fn fits_studio(
    asked: &AddExpense,
    whose: &MerchantRow,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    let Some(studio) = &asked.studio_id else {
        return Ok(asked.from == PaidFrom::Bank);
    };
    let rules = repos.places().rules(studio)?;
    Ok(rules.is_some_and(|rules| rules.merchant == whose.id))
}

fn row(
    asked: &AddExpense,
    whose: &MerchantRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<ExpenseRow, Stop> {
    let today = whose.zone.day(ask.now);
    let earliest = after(today, LOOKS_BACK.saturating_neg());
    // Before that, the books are elsewhere.
    let began = whose.live_from.map(|at| whose.zone.day(at));
    let earliest = began.map_or(earliest, |began| began.max(earliest));
    let mut form = Form::default();
    form.check("day", earliest <= asked.day && asked.day <= today);
    form.check("amount", asked.amount > Cents::ZERO);
    form.check("studio_id", fits_studio(asked, whose, repos)?);
    let payee = form.text("payee", &asked.payee, LONGEST_PAYEE);
    let note = asked.note.as_deref().filter(|note| !note.trim().is_empty());
    let note = note.map(|note| form.text("note", note, LONGEST_NOTE));
    form.finish()?;
    Ok(ExpenseRow {
        id: ask.new_id()?,
        merchant: whose.id.clone(),
        studio: asked.studio_id.clone(),
        day: asked.day,
        kind: asked.kind,
        payee,
        amount: asked.amount,
        from: asked.from,
        note,
        is_removed: false,
    })
}

impl Command for AddExpense {
    type Done = ExpenseAdded;
    const FACTS: Facts = Facts {
        name: "add_expense",
        path: "/api/v1/money/expenses/add",
        title: "Write an expense down",
        description: "Says that a bill was paid, such as rent, from the bank or the cash drawer. It moves no money. Fees of Stripe and pay that was released are in the books already.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            merchant_id: None,
            studio_id: None,
            day: Date::constant(2027, 1, 4),
            kind: ExpenseKind::Rent,
            payee: "Harbour Properties".to_owned(),
            amount: Cents::from(180_000),
            from: PaidFrom::Bank,
            note: None,
        }
    }

    fn needs(&self) -> Need {
        for_the_company(Permission::MoneyEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ExpenseAdded, Stop> {
        let whose = merchant(repos, self.merchant_id.as_ref())?;
        let books = KeepsBooks::check(whose.id.clone(), whose.zone.clone(), whose.state);
        let books = books.ok_or(ProblemCode::NotLive)?;
        let row = row(self, &whose, repos, ask)?;
        repos.expenses().add(&row, ask.person()?, ask.now)?;
        let what = Happened {
            merchant: &books,
            studio: row.studio.as_ref(),
            at: ask.now,
            source: source(&row.id),
        };
        let entry = sums(spent(row.kind, row.from, row.amount))?;
        let counts_on = open_day(repos, ask, &books, row.day)?;
        write_on(repos, ask, &what, counts_on, entry)?;
        changed(&row, repos, ask)?;
        Ok(ExpenseAdded {
            expense_id: row.id,
            counts_on,
        })
    }
}

impl Command for RemoveExpense {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_expense",
        path: "/api/v1/money/expenses/remove",
        title: "Take an expense back",
        description: "Takes an expense out of the books that was written down by mistake. If its month is closed, it is taken back today, and that month stays as it was.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            expense_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        for_the_company(Permission::MoneyEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let removed = repos
            .expenses()
            .remove(&self.expense_id, ask.person()?, ask.now)?;
        let row = removed.ok_or(ProblemCode::NotFound)?;
        let books = keeper(repos, &row.merchant)?.ok_or(ProblemCode::NotLive)?;
        let last = repos.books().last(EntryKind::Expense, &source(&row.id))?;
        if let Some(LastEntry {
            row: wrong,
            standing: Standing::Counts,
        }) = last
        {
            take_back(repos, ask, &books, &wrong, wrong.on_day)?;
        }
        changed(&row, repos, ask)?;
        Ok(Done {})
    }
}
