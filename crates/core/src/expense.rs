//! What a studio spends besides what the books know by themselves, and a month next to others.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::books::{Account, Group, Line};
use crate::money::{AmountError, Cents};

/// What was paid for.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ExpenseKind {
    Rent,
    Utilities,
    Supplies,
    Marketing,
    Software,
    Insurance,
    /// Pay that did not go through a pay statement, and what an employer pays on top.
    Wages,
    /// Taxes of the business itself, and licences.
    Tax,
    Other,
    /// Tax that clients paid with their purchases, sent to the state. It is no cost.
    SalesTax,
    /// Tips of clients, given to whom they are for. They are no cost.
    Tips,
}

impl ExpenseKind {
    pub fn account(self) -> Account {
        match self {
            Self::Rent
            | Self::Utilities
            | Self::Supplies
            | Self::Marketing
            | Self::Software
            | Self::Insurance
            | Self::Wages
            | Self::Tax
            | Self::Other => Account::OtherExpense,
            Self::SalesTax => Account::TaxPayable,
            Self::Tips => Account::TipsPayable,
        }
    }

    fn is_cost(self) -> bool {
        self.account().group() == Group::Cost
    }
}

/// Where the money came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaidFrom {
    /// Also by card or check.
    Bank,
    /// The cash drawer of a studio.
    Drawer,
}

/// What the books say about the days of a month.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spent {
    pub totals: Vec<Line>,
    /// Of what a person wrote down.
    pub on: BTreeMap<ExpenseKind, Cents>,
}

/// A line of the report: an account, and what was paid for where a person said so.
pub type MonthLine = (Account, Option<ExpenseKind>);

impl Spent {
    /// What was earned and what it cost. Other costs are split by what they were for, and what is
    /// left of them came about by itself, such as money missing in the drawer.
    pub fn lines(&self) -> Result<BTreeMap<MonthLine, Cents>, AmountError> {
        let mut lines = BTreeMap::new();
        for line in &self.totals {
            if matches!(line.account.group(), Group::Income | Group::Cost) {
                lines.insert((line.account.clone(), None), line.plain());
            }
        }
        for (kind, amount) in self.on.iter().filter(|(kind, _)| kind.is_cost()) {
            let left = lines.entry((kind.account(), None)).or_default();
            *left = left.minus(*amount)?;
            lines.insert((kind.account(), Some(*kind)), *amount);
        }
        lines.retain(|_, amount| !amount.is_zero());
        Ok(lines)
    }

    /// The tax that came in with what was sold, whether it was sent on by now or not.
    pub fn tax_taken(&self) -> Result<Cents, AmountError> {
        let of_tax = |line: &&Line| line.account == Account::TaxPayable;
        let owed = self
            .totals
            .iter()
            .find(of_tax)
            .map_or(Cents::ZERO, Line::plain);
        let sent = self.on.get(&ExpenseKind::SalesTax);
        owed.plus(sent.copied().unwrap_or_default())
    }

    /// One of a closed month that is taken back in this one is below zero, and is not paid here.
    fn kinds(&self) -> BTreeSet<ExpenseKind> {
        let there = self.on.iter().filter(|(_, amount)| **amount > Cents::ZERO);
        there.map(|(kind, _)| *kind).collect()
    }
}

/// What was paid in both months before, and not in this one. Someone may have forgotten it.
pub fn not_written_down(month: &Spent, [before, long_before]: [&Spent; 2]) -> Vec<ExpenseKind> {
    let (usual, now) = (long_before.kinds(), month.kinds());
    let missing = before.kinds().into_iter();
    missing
        .filter(|kind| usual.contains(kind) && !now.contains(kind))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cents(amount: i64) -> Cents {
        Cents::new(amount).unwrap()
    }

    fn spent(totals: &[(Account, i64)], on: &[(ExpenseKind, i64)]) -> Spent {
        let totals = totals.iter().map(|(account, amount)| Line {
            account: account.clone(),
            amount: cents(*amount),
        });
        Spent {
            totals: totals.collect(),
            on: on
                .iter()
                .map(|(kind, amount)| (*kind, cents(*amount)))
                .collect(),
        }
    }

    #[test]
    fn other_costs_are_split_by_what_they_were_for() {
        let month = spent(
            &[
                (Account::Bank, -90_000),
                (Account::RevenueClasses, -500_000),
                (Account::OtherExpense, 90_700),
                (Account::ProcessingFees, 1_000),
            ],
            &[
                (ExpenseKind::Rent, 80_000),
                (ExpenseKind::Supplies, 10_000),
                (ExpenseKind::SalesTax, 3_000),
            ],
        );
        let lines: Vec<_> = month.lines().unwrap().into_iter().collect();
        assert_eq!(
            lines,
            [
                ((Account::RevenueClasses, None), cents(500_000)),
                ((Account::ProcessingFees, None), cents(1_000)),
                ((Account::OtherExpense, None), cents(700)),
                (
                    (Account::OtherExpense, Some(ExpenseKind::Rent)),
                    cents(80_000)
                ),
                (
                    (Account::OtherExpense, Some(ExpenseKind::Supplies)),
                    cents(10_000)
                ),
            ]
        );
    }

    #[test]
    fn nothing_is_left_when_a_person_wrote_all_of_it_down() {
        let month = spent(
            &[(Account::OtherExpense, 80_000)],
            &[(ExpenseKind::Rent, 80_000)],
        );
        assert_eq!(month.lines().unwrap().len(), 1);
    }

    #[test]
    fn money_too_much_in_the_drawer_makes_the_rest_smaller() {
        let month = spent(
            &[(Account::OtherExpense, 79_500)],
            &[(ExpenseKind::Rent, 80_000)],
        );
        let rest = month.lines().unwrap()[&(Account::OtherExpense, None)];
        assert_eq!(rest, cents(-500));
    }

    #[test]
    fn tax_that_was_sent_on_still_came_in() {
        let month = spent(
            &[(Account::TaxPayable, 1_000)],
            &[(ExpenseKind::SalesTax, 3_000)],
        );
        assert_eq!(month.tax_taken(), Ok(cents(2_000)));
        assert_eq!(Spent::default().tax_taken(), Ok(Cents::ZERO));
    }

    #[test]
    fn only_what_was_paid_twice_in_a_row_is_missed() {
        let [rent, internet, mats] = [
            ExpenseKind::Rent,
            ExpenseKind::Utilities,
            ExpenseKind::Supplies,
        ];
        let long_before = spent(&[], &[(rent, 1), (internet, 1)]);
        let before = spent(&[], &[(rent, 1), (internet, 1), (mats, 1)]);
        let now = spent(&[], &[(internet, 1)]);
        assert_eq!(not_written_down(&now, [&before, &long_before]), [rent]);
        // Taken back, it is not there.
        let back = spent(&[], &[(internet, 0), (rent, 1)]);
        assert_eq!(not_written_down(&back, [&before, &long_before]), [internet]);
        let of_november = spent(&[], &[(internet, 1), (rent, -1)]);
        assert_eq!(
            not_written_down(&of_november, [&before, &long_before]),
            [rent]
        );
    }
}
