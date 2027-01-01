//! The books: writing what happened to money, the statement, and closing a month.

use std::collections::BTreeMap;
use std::rc::Rc;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::books::{BookOwner, BooksCheck, CloseMonth, MoneyStatement, StatementLine};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::books::{
    BalancedEntry, BooksError, EntryKind, Group, Line, SourceKind, entry_day, mismatches,
};
use openmind_core::id::{Id, Merchant, Studio};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_core::report::{Part, cut};
use openmind_ports::database::DbFault;
use openmind_ports::repos::books::{
    BookRepo, Checked, EntryRow, LastEntry, MerchantRow, Source, Standing,
};
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::Form;
use crate::pieces::{Pieces, at_once, piece};
use crate::reports::questions::Compared;

/// Something that happened to money.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Happened<'a> {
    /// The proof that its books are kept here. Before a merchant goes live, they are elsewhere.
    pub merchant: &'a KeepsBooks,
    pub studio: Option<&'a Id<Studio>>,
    pub at: Timestamp,
    pub source: Source,
}

/// Writes an entry, once. Doing it again with the same amounts changes nothing, so a step that
/// runs twice does no harm. With other amounts it fails: that is a [`correct`]ion.
pub fn write(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    what: &Happened<'_>,
    entry: Option<BalancedEntry>,
) -> Result<(), DbFault> {
    let day = what.merchant.zone().day(what.at);
    write_on(repos, ask, what, day, entry)
}

/// The same, for a day that is over. In a closed month it is today.
pub fn write_on(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    what: &Happened<'_>,
    day: Date,
    entry: Option<BalancedEntry>,
) -> Result<(), DbFault> {
    let Some(entry) = entry else {
        return Ok(());
    };
    let revision = match repos.books().last(entry.kind(), &what.source)? {
        None => 1,
        Some(LastEntry { row, standing }) => match standing {
            Standing::Counts if row.entry == entry => return Ok(()),
            // The database refuses the second one.
            Standing::Counts => row.revision,
            Standing::TakenBack => row.revision.saturating_add(1),
        },
    };
    let row = EntryRow {
        id: ask.new_id()?,
        merchant: what.merchant.id().clone(),
        studio: what.studio.cloned(),
        on_day: open_day(repos, ask, what.merchant, day)?,
        source: what.source.clone(),
        revision,
        reverses: None,
        entry,
    };
    repos.books().write(&row, ask.now)
}

/// Takes the last entry about this back and writes the right one. Both are kept, and in a closed
/// month neither changes what was there. The right one stands on the day of the wrong one, so income
/// does not move to another month because its amount was corrected.
pub fn correct(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    what: &Happened<'_>,
    wrong: &EntryRow,
    right: Option<BalancedEntry>,
) -> Result<(), DbFault> {
    take_back(repos, ask, what.merchant, wrong, wrong.on_day)?;
    write_on(repos, ask, what, wrong.on_day, right)
}

pub(crate) fn take_back(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    merchant: &KeepsBooks,
    wrong: &EntryRow,
    day: Date,
) -> Result<(), DbFault> {
    let back = EntryRow {
        id: ask.new_id()?,
        merchant: wrong.merchant.clone(),
        studio: wrong.studio.clone(),
        on_day: open_day(repos, ask, merchant, day)?,
        source: Source {
            kind: SourceKind::JournalEntry,
            id: wrong.id.as_str().to_owned(),
        },
        revision: 1,
        reverses: Some(wrong.id.clone()),
        entry: wrong.entry.reversed(),
    };
    repos.books().write(&back, ask.now)
}

/// What was written about this was right, and is over from the day of `what`, such as a debt that
/// is let go. The days before keep what they said.
pub fn call_off(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    what: &Happened<'_>,
    kind: EntryKind,
) -> Result<(), DbFault> {
    match repos.books().last(kind, &what.source)? {
        Some(LastEntry {
            row,
            standing: Standing::Counts,
        }) => {
            let day = what.merchant.zone().day(what.at);
            take_back(repos, ask, what.merchant, &row, day)
        }
        Some(_) | None => Ok(()),
    }
}

/// Brings what the books say about this to what is right now, whatever they said before.
pub fn settle(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    what: &Happened<'_>,
    kind: EntryKind,
    right: Option<BalancedEntry>,
) -> Result<(), DbFault> {
    match repos.books().last(kind, &what.source)? {
        Some(LastEntry {
            row,
            standing: Standing::Counts,
        }) => {
            if right.as_ref() == Some(&row.entry) {
                return Ok(());
            }
            correct(repos, ask, what, &row, right)
        }
        Some(_) | None => write(repos, ask, what, right),
    }
}

/// The proof that the books of this merchant are kept here, or `None`.
pub fn keeper(repos: &dyn Repos, id: &Id<Merchant>) -> Result<Option<KeepsBooks>, DbFault> {
    let mut all = repos.books().merchants()?.into_iter();
    let row = all.find(|row| row.id == *id);
    Ok(row.and_then(|row| KeepsBooks::check(row.id, row.zone, row.state)))
}

/// A posting that is no longer a sum of its lines is a fault of ours.
pub fn sums<T>(made: Result<T, BooksError>) -> Result<T, DbFault> {
    made.map_err(|_| DbFault::TooLarge)
}

/// A merchant, and whether others come after them.
type AndMore = (Id<Merchant>, bool);

/// Whose books are counted a second time now, and whether others come after them.
pub(crate) fn next_to_check(
    after: Option<&str>,
    repos: &dyn Repos,
) -> Result<Option<AndMore>, DbFault> {
    let mut all = repos.books().merchants()?.into_iter();
    if let Some(after) = after {
        all.by_ref().find(|row| row.id.as_str() == after);
    }
    let mut left = all.filter_map(|row| KeepsBooks::check(row.id, row.zone, row.state));
    let next = left.next().map(|merchant| merchant.id().clone());
    Ok(next.map(|merchant| (merchant, left.next().is_some())))
}

/// Keeps what differs for a person to look at.
pub(crate) fn keep_checks(
    merchant: &Id<Merchant>,
    compared: &Compared,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<(), DbFault> {
    let off = mismatches(&compared.checks).map_err(|_| DbFault::TooLarge)?;
    let at = compared.stood_at.unwrap_or(now);
    repos.books().keep_check(merchant, &Checked { at, off })
}

/// The day to write something on: its own, or today when that month is closed.
pub(crate) fn open_day(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    merchant: &KeepsBooks,
    day: Date,
) -> Result<Date, DbFault> {
    let closed = repos.books().closed_through(merchant.id())?;
    Ok(entry_day(day, closed, merchant.zone().day(ask.now)))
}

/// The merchant that was named, or the only one there is.
pub(crate) fn merchant(
    repos: &dyn Repos,
    named: Option<&Id<Merchant>>,
) -> Result<MerchantRow, Stop> {
    let mut all = repos.books().merchants()?;
    match named {
        Some(id) => all.retain(|row| row.id == *id),
        None if all.len() > 1 => {
            return Err(Refusal::fields(&[("merchant_id", FieldCode::Missing)]).into());
        }
        None => {}
    }
    let found = all.into_iter().next();
    found.ok_or_else(|| ProblemCode::NotFound.into())
}

/// To look at, it need not be named: the answer says whose it is.
pub(crate) fn merchant_or_first(
    repos: &dyn Repos,
    named: Option<&Id<Merchant>>,
) -> Result<MerchantRow, Stop> {
    let mut all = repos.books().merchants()?.into_iter();
    let found = all.find(|row| named.is_none_or(|id| row.id == *id));
    found.ok_or_else(|| ProblemCode::NotFound.into())
}

/// Money is shown and closed for a whole merchant, so a role in one studio is not enough.
pub(crate) fn for_the_company(permission: Permission) -> Need {
    Need::Can(permission, Scope::Company)
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMoneyStatement {
    /// Whose books. Left out, those of the first merchant.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
    /// The first day, such as `2027-01-01`.
    #[schemars(with = "String")]
    pub from: Date,
    /// The last day. It counts too.
    #[schemars(with = "String")]
    pub until: Date,
}

impl Query for GetMoneyStatement {
    type Answer = MoneyStatement;
    const FACTS: Facts = Facts {
        name: "money_statement",
        path: "/api/v1/money/statement",
        title: "Income, costs, and what is owed",
        description: "What a merchant earned and spent over some days, and what it has and owes at the end of them. A pass counts as income when it is used, not when it is sold.",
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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MoneyStatement, Stop> {
        let mut form = Form::default();
        form.check("until", self.from <= self.until);
        form.finish()?;
        let merchant = merchant_or_first(repos, self.merchant_id.as_ref())?;
        let books = repos.books();
        let merchants = books.merchants()?.into_iter().map(|row| BookOwner {
            merchant_id: row.id,
            name: row.name,
        });
        let (earned, standing) = totals(repos, ask.pieces, &merchant.id, (self.from, self.until))?;
        let earned = lines(&earned, |group| {
            matches!(group, Group::Income | Group::Cost)
        });
        let standing = lines(&standing, |group| matches!(group, Group::Has | Group::Owes));
        let income = sum(&earned, Group::Income)?;
        let costs = sum(&earned, Group::Cost)?;
        let check = books.last_check(&merchant.id)?;
        Ok(MoneyStatement {
            check: check.map(|Checked { at, off }| BooksCheck { at, off }),
            closed_through: books.closed_through(&merchant.id)?,
            merchant_id: merchant.id,
            merchant_name: merchant.name,
            currency: merchant.currency.to_string(),
            earned,
            income,
            costs,
            result: income.minus(costs).map_err(|_| DbFault::TooLarge)?,
            standing,
            merchants: merchants.collect(),
        })
    }
}

/// Four entries are read as fast as one session with its bookings.
const ENTRIES: u32 = 4;
/// What it costs to count the entries of each day of a month.
const COUNTED: u32 = 50;

/// The word of an account, and the other merchant it is about.
type AccountKey = (&'static str, Option<Id<Merchant>>);

/// Each account once, in the order of their words.
#[derive(Default)]
struct Totals(BTreeMap<AccountKey, Line>);

impl Totals {
    fn add(&mut self, lines: &[Line]) -> Result<(), DbFault> {
        for line in lines {
            let other = line.account.other_merchant().cloned();
            let sum = self.0.entry((line.account.word(), other));
            let sum = sum.or_insert_with(|| Line {
                account: line.account.clone(),
                amount: Cents::ZERO,
            });
            sum.amount = sum
                .amount
                .plus(line.amount)
                .map_err(|_| DbFault::TooLarge)?;
        }
        Ok(())
    }

    fn lines(self) -> Vec<Line> {
        let lines = self.0.into_values();
        lines.filter(|line| line.amount != Cents::ZERO).collect()
    }
}

/// The sums of these days, and those of all days up to the last of them.
fn totals(
    repos: &dyn Repos,
    pieces: Option<&Pieces>,
    merchant: &Id<Merchant>,
    (from, until): (Date, Date),
) -> Result<(Vec<Line>, Vec<Line>), DbFault> {
    let books = repos.books();
    let (mut in_days, mut all) = (Totals::default(), Totals::default());
    let Some((first, last)) = books.first_and_last(merchant)? else {
        return Ok((Vec::new(), Vec::new()));
    };
    let some = at_once(pieces).saturating_mul(ENTRIES);
    let mut busy = BTreeMap::new();
    // Months, so that no count is long.
    for month in cut(first, until.min(last), &BTreeMap::new(), some) {
        let name = format!("entries of {}", month.days.from());
        let days = piece(pieces, name, COUNTED, || {
            books.busy_days(merchant, month.days)
        })?;
        busy.extend(days.iter());
    }
    let before = from.yesterday().ok();
    let before = before.map(|day| cut(first, day.min(until).min(last), &busy, some));
    for part in before.unwrap_or_default() {
        all.add(&read_part(books, pieces, merchant, part)?)?;
    }
    for part in cut(from.max(first), until.min(last), &busy, some) {
        let lines = read_part(books, pieces, merchant, part)?;
        in_days.add(&lines)?;
        all.add(&lines)?;
    }
    Ok((in_days.lines(), all.lines()))
}

fn read_part(
    books: &dyn BookRepo,
    pieces: Option<&Pieces>,
    merchant: &Id<Merchant>,
    part: Part,
) -> Result<Rc<Vec<Line>>, DbFault> {
    let (from, until) = (part.days.from(), part.days.until());
    piece(
        pieces,
        format!("{from} {until}"),
        part.size.div_ceil(ENTRIES),
        || books.totals(merchant, Some(from), until),
    )
}

fn lines(totals: &[Line], wanted: fn(Group) -> bool) -> Vec<StatementLine> {
    let wanted = totals.iter().filter(|line| wanted(line.account.group()));
    let shown = wanted.map(|line| StatementLine {
        account: line.account.word().to_owned(),
        group: line.account.group(),
        amount: line.plain(),
        other_merchant_id: line.account.other_merchant().cloned(),
    });
    shown.collect()
}

fn sum(lines: &[StatementLine], group: Group) -> Result<Cents, DbFault> {
    let of_group = lines.iter().filter(|line| line.group == group);
    Cents::sum(of_group.map(|line| line.amount)).map_err(|_| DbFault::TooLarge)
}

impl Command for CloseMonth {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "close_month",
        path: "/api/v1/money/close-month",
        title: "Close a month",
        description: "Closes the books up to the last day of a month that is over. Nothing can be written there afterwards: a later correction is dated on the day it is made. It cannot be undone.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            merchant_id: None,
            through: Date::constant(2026, 11, 30),
        }
    }

    fn needs(&self) -> Need {
        for_the_company(Permission::MoneyEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let merchant = merchant(repos, self.merchant_id.as_ref())?;
        let closed = repos.books().closed_through(&merchant.id)?;
        let mut form = Form::default();
        form.check("through", self.through == self.through.last_of_month());
        form.check("through", self.through < merchant.zone.day(ask.now));
        form.check("through", closed.is_none_or(|closed| closed < self.through));
        form.finish()?;
        let by = ask.person()?;
        let books = repos.books();
        books.close(&merchant.id, self.through, by, ask.now)?;
        let event = DomainEvent::BooksClosed {
            merchant: merchant.id,
            through: self.through,
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
