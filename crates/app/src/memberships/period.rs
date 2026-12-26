//! The periods of a membership: how one begins, is billed, paid, or let go, and which pass it gives.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::problem::ProblemCode;
use openmind_core::books::{EntryKind, Sale, SoldAs, SourceKind, sale};
use openmind_core::id::{Id, Order, Product};
use openmind_core::membership::{
    Agreement, Days, MembershipEvent, MembershipState, Rhythm, rolled_over,
};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_core::order::{
    Fulfilment, LineAsk, OrderAsk, OrderEvent, OrderState, PricedOrder, TaxRate, price_order,
};
use openmind_core::pass::{PassSource, PassState, Promised, UsesLeft, Window};
use openmind_core::product::{Coverage, MembershipTerms, ProductTerms, UsesPerPeriod};
use openmind_core::tax::rate_on;
use openmind_ports::database::DbFault;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::memberships::{
    Bill, MembershipRow, PeriodRow, PeriodState, pass_source,
};
use openmind_ports::repos::orders::{OrderLineRow, OrderRow, SoldThrough};
use openmind_ports::repos::passes::{NewPass, UseReason, UseRow};
use openmind_ports::repos::{DomainEvent, MembershipChange, Repos, Saved};

use super::charge::charge;
use super::{Work, earning};
use crate::action::{Ask, Stop};
use crate::books::{Happened, call_off, sums, write};
use crate::prices::versions;
use crate::sales::{moves, source};

pub fn note(
    row: &MembershipRow,
    what: MembershipChange,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let membership = row.id.clone();
    let event = DomainEvent::MembershipChanged { membership, what };
    repos.events().add(&event, ask.actor, ask.now)
}

/// Writes what changed. The row then has the version that is stored.
pub fn save(row: &mut MembershipRow, repos: &dyn Repos) -> Result<(), Stop> {
    match repos.memberships().change(row)? {
        Saved::Yes => {
            row.version = row.version.saturating_add(1);
            Ok(())
        }
        Saved::SomeoneElseChangedIt => Err(ProblemCode::ChangedMeanwhile.into()),
    }
}

pub fn goes(row: &mut MembershipRow, event: MembershipEvent) -> Result<(), Stop> {
    row.state = row.state.next(event).map_err(|_| ProblemCode::NotOpen)?;
    Ok(())
}

pub fn rhythm(row: &MembershipRow) -> Rhythm {
    Rhythm {
        every: row.agreement.terms.every,
        anchor: row.anchor,
    }
}

fn day_before(day: Date) -> Date {
    day.yesterday().unwrap_or(day)
}

/// Its pass for a period, good on these days. One that was made ahead, or stood still, is good
/// again.
pub fn give_pass(
    row: &MembershipRow,
    number: u32,
    days: Days,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<openmind_core::id::Pass>, DbFault> {
    let mut passes = repos.memberships().passes(&row.id)?.into_iter();
    let last = day_before(days.until);
    if let Some((pass, _)) = passes.find(|(_, of)| *of == number) {
        repos.passes().set_days(&pass, days.from, last)?;
        repos.passes().set_state(&pass, PassState::Active)?;
        return Ok(pass);
    }
    let pass = NewPass {
        id: ask.new_id()?,
        person: row.person.clone(),
        product: row.product.clone(),
        merchant: row.merchant.clone(),
        source: PassSource::Membership,
        source_id: Some(pass_source(&row.id, number)),
        uses: match row.agreement.terms.uses {
            UsesPerPeriod::Unlimited => None,
            UsesPerPeriod::Count(count) => Some(u32::from(count.get())),
        },
        // What was paid is earned by the day, so a visit is worth nothing by itself.
        value: Cents::ZERO,
        from: Some(days.from),
        until: Some(last),
    };
    repos.passes().add(&pass, ask.now)?;
    Ok(pass.id)
}

/// The pass of the period after this one, so that a member can book ahead. Not past the last day.
pub fn give_next_pass(
    row: &MembershipRow,
    number: u32,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let days = rhythm(row).period(row.next_bill_on);
    if row.end_on.is_none_or(|end| days.from < end) {
        give_pass(row, number.saturating_add(1), days, repos, ask)?;
    }
    Ok(())
}

/// The passes that someone gets who joins today, as `join` gives them.
pub fn first_passes<'a>(
    terms: &MembershipTerms,
    today: Date,
    covers: &'a [Coverage],
) -> Vec<Promised<'a>> {
    let rhythm = Rhythm::from_day(terms.every, today);
    let first = rhythm.period(today);
    let both = [first, rhythm.period(first.until)];
    let left = match terms.uses {
        UsesPerPeriod::Unlimited => UsesLeft::Unlimited,
        UsesPerPeriod::Count(count) => UsesLeft::Count(u32::from(count.get())),
    };
    let passes = both.into_iter().map(|days| Promised {
        window: Window::Fixed {
            from: days.from,
            until: Some(day_before(days.until)),
        },
        left,
        covers,
    });
    passes.collect()
}

/// The visits that move on from the period before.
fn roll_over(
    row: &MembershipRow,
    number: u32,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let passes = repos.memberships().passes(&row.id)?;
    let of = |wanted: u32| passes.iter().find(|(_, number)| *number == wanted);
    let Some(((last, _), (this, _))) = of(number.saturating_sub(1)).zip(of(number)) else {
        return Ok(());
    };
    let last = repos.passes().get(last)?;
    let more = last.map_or(0, |last| rolled_over(&row.agreement.terms, last.facts.left));
    if more == 0 {
        return Ok(());
    }
    let line = UseRow {
        id: ask.new_id()?,
        pass: this.clone(),
        booking: None,
        uses: i64::from(more).saturating_neg(),
        value: Cents::ZERO,
        reason: UseReason::Adjustment,
        by: None,
    };
    repos.passes().add_use(&line, ask.now)
}

/// Its passes stand still, or are good again.
pub fn set_passes(
    row: &MembershipRow,
    from: PassState,
    to: PassState,
    repos: &dyn Repos,
) -> Result<(), DbFault> {
    for (pass, _) in repos.memberships().passes(&row.id)? {
        let state = repos.passes().get(&pass)?.map(|pass| pass.facts.state);
        if state == Some(from) {
            repos.passes().set_state(&pass, to)?;
        }
    }
    Ok(())
}

/// The last period of its rhythm, without the days that were made up.
pub fn last_period(row: &MembershipRow, repos: &dyn Repos) -> Result<Option<PeriodRow>, DbFault> {
    let mut periods = repos.memberships().periods(&row.id)?.into_iter();
    Ok(periods.find(|period| period.number > 0))
}

/// The first period, as it was sold.
#[derive(Clone, Copy, Debug)]
pub struct Joined<'a> {
    pub line: &'a OrderLineRow,
    /// What was paid for it, without tax.
    pub value: Cents,
    /// What each later one costs.
    pub price: Cents,
}

/// Someone paid for the first period, so the membership begins today.
pub fn join(
    joined: &Joined<'_>,
    order: &OrderRow,
    books: &KeepsBooks,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Joined { line, value, price } = *joined;
    let terms = membership_terms(repos.products().terms(&line.product)?)?;
    let person = line.for_person.clone();
    let person = person.ok_or(DbFault::Corrupt {
        column: "for_person_id",
    })?;
    let today = books.zone().day(ask.now);
    let rhythm = Rhythm::from_day(terms.every, today);
    let days = rhythm.period(today);
    let row = MembershipRow {
        id: ask.new_id()?,
        payer: order.buyer.clone().unwrap_or_else(|| person.clone()),
        person,
        product: line.product.clone(),
        merchant: order.merchant.clone(),
        studio: order.studio.clone(),
        state: MembershipState::Active,
        committed_until: terms
            .commitment
            .map(|months| today.saturating_add(jiff::Span::new().months(months.get()))),
        agreement: Agreement { terms, price },
        anchor: rhythm.anchor,
        started_on: today,
        next_bill_on: days.until,
        not_before: None,
        end_on: None,
        hold: None,
        created_at: ask.now,
        version: 1,
    };
    repos.memberships().add(&row)?;
    repos.memberships().add_period(&PeriodRow {
        bill: Some(Bill {
            order: order.id.clone(),
            line: line.id.clone(),
        }),
        state: PeriodState::Paid,
        ..period(&row, 1, days, value)
    })?;
    give_pass(&row, 1, days, repos, ask)?;
    give_next_pass(&row, 1, repos, ask)?;
    Ok(note(&row, MembershipChange::Joined, repos, ask)?)
}

pub fn membership_terms(terms: Option<ProductTerms>) -> Result<MembershipTerms, DbFault> {
    match terms {
        Some(ProductTerms::Membership(terms)) => Ok(terms),
        Some(_) | None => Err(DbFault::Corrupt {
            column: "terms_json",
        }),
    }
}

/// A period that costs this much, of which nothing is earned yet.
pub fn period(row: &MembershipRow, number: u32, days: Days, amount: Cents) -> PeriodRow {
    PeriodRow {
        membership: row.id.clone(),
        days,
        number,
        amount,
        earned: Cents::ZERO,
        earned_until: Some(days.from),
        bill: None,
        state: PeriodState::Paid,
        tries: 0,
        next_try_at: None,
    }
}

/// What a period costs at this price, with the tax of the day.
pub fn price_period(
    product: &Id<Product>,
    price: Cents,
    seller: &MerchantRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<PricedOrder, DbFault> {
    let rate = repos.products().tax_of(product)?;
    let rates = repos.products().tax_rates()?;
    let day = seller.zone.day(now);
    let tax = rate.map_or(TaxRate::NONE, |id| rate_on(&versions(&rates, &id), day));
    let line = LineAsk {
        sold: SoldAs::Memberships,
        unit: price,
        quantity: std::num::NonZeroU32::MIN,
        tax,
    };
    let priced = price_order(&OrderAsk {
        lines: vec![line],
        discount: None,
        tax: seller.tax_mode,
        tip: Cents::ZERO,
    });
    priced.map_err(|_| DbFault::TooLarge)
}

/// The order of a period, at the price that was agreed.
fn order_of(
    row: &MembershipRow,
    seller: &MerchantRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(OrderRow, OrderLineRow), DbFault> {
    let price = row.agreement.price;
    let priced = price_period(&row.product, price, seller, repos, ask.now)?;
    let order = OrderRow {
        id: ask.new_id()?,
        number: repos.orders().next_number()?,
        merchant: row.merchant.clone(),
        studio: row.studio.clone(),
        buyer: Some(row.payer.clone()),
        sold_by: None,
        through: SoldThrough::Billing,
        state: OrderState::AwaitingPayment,
        currency: seller.currency,
        subtotal: priced.subtotal,
        discount: priced.discount,
        tax: priced.tax,
        tip: priced.tip,
        total: priced.total,
        expires_at: None,
        created_at: ask.now,
        paid_at: None,
        version: 1,
    };
    let line = OrderLineRow {
        id: ask.new_id()?,
        product: row.product.clone(),
        price: None,
        for_person: Some(row.person.clone()),
        quantity: 1,
        unit: row.agreement.price,
        discount: Cents::ZERO,
        tax: priced.tax,
        total: priced.total,
        gives: Fulfilment::Membership,
    };
    Ok((order, line))
}

/// A new period begins. It is owed from now on, and the member has its pass at once.
pub fn bill(row: &mut MembershipRow, days: Days, work: &Work<'_>) -> Result<(), Stop> {
    let Work {
        seller,
        books,
        repos,
        ask,
    } = *work;
    let number = last_period(row, repos)?.map_or(1, |last| last.number.saturating_add(1));
    if row.agreement.price > Cents::ZERO {
        let (order, line) = order_of(row, seller, repos, ask)?;
        repos.orders().add(&order, std::slice::from_ref(&line))?;
        let goods = line.total.minus(line.tax).map_err(|_| DbFault::TooLarge)?;
        let owed = PeriodRow {
            bill: Some(Bill {
                order: order.id.clone(),
                line: line.id.clone(),
            }),
            state: PeriodState::Due,
            ..period(row, number, days, goods)
        };
        repos.memberships().add_period(&owed)?;
        charge(row, owed, repos, ask)?;
        let what = sale_of(&order.id, row, books, ask);
        let owed = Sale {
            goods: vec![(SoldAs::Memberships, goods)],
            tax: order.tax,
            tips: Cents::ZERO,
        };
        write(repos, ask, &what, sums(sale(&owed))?)?;
    } else {
        let free = period(row, number, days, Cents::ZERO);
        repos.memberships().add_period(&free)?;
    }
    row.next_bill_on = days.until;
    save(row, repos)?;
    give_pass(row, number, days, repos, ask)?;
    roll_over(row, number, repos, ask)?;
    give_next_pass(row, number, repos, ask)?;
    Ok(note(row, MembershipChange::Billed, repos, ask)?)
}

fn sale_of<'a>(
    order: &Id<Order>,
    row: &'a MembershipRow,
    books: &'a KeepsBooks,
    ask: &Ask<'_>,
) -> Happened<'a> {
    Happened {
        merchant: books,
        studio: Some(&row.studio),
        at: ask.now,
        source: source(SourceKind::Order, order.as_str()),
    }
}

/// Whether nobody paid for one of its periods in time.
fn owes_for_long(row: &MembershipRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    let periods = repos.memberships().periods(&row.id)?;
    let mut states = periods.iter().map(|period| period.state);
    Ok(states.any(|state| state == PeriodState::Uncollected))
}

/// The member agreed to so many months with it, so days without it come on top.
pub fn stays_longer(row: &mut MembershipRow, without: Days) {
    let days = jiff::Span::new().days(without.count());
    row.committed_until = row.committed_until.map(|until| until.saturating_add(days));
}

/// Nothing is owed for too long any more, so the passes are good again. The days that nobody was
/// billed for while they were not are left out: the next period begins today.
fn wake(
    row: &mut MembershipRow,
    today: Date,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if row.state != MembershipState::PastDue || owes_for_long(row, repos)? {
        return Ok(());
    }
    goes(row, MembershipEvent::Paid)?;
    set_passes(row, PassState::Paused, PassState::Active, repos)?;
    if row.next_bill_on >= today {
        return save(row, repos);
    }
    let without = Days {
        from: row.next_bill_on,
        until: today,
    };
    stays_longer(row, without);
    row.anchor = Rhythm::from_day(row.agreement.terms.every, today).anchor;
    row.next_bill_on = today;
    save(row, repos)?;
    let number = last_period(row, repos)?.map_or(0, |last| last.number);
    Ok(give_next_pass(row, number, repos, ask)?)
}

/// The money for a period that was billed came.
pub fn paid(
    mut period: PeriodRow,
    books: &KeepsBooks,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let row = repos.memberships().get(&period.membership)?;
    let mut row = row.ok_or(ProblemCode::NotFound)?;
    period.state = PeriodState::Paid;
    period.next_try_at = None;
    repos.memberships().change_period(&period)?;
    wake(&mut row, books.zone().day(ask.now), repos, ask)?;
    Ok(note(&row, MembershipChange::Paid, repos, ask)?)
}

/// Nobody has to pay for it any more, from today. So it is no income, also not for the days that
/// passed.
pub fn let_go(row: &MembershipRow, mut period: PeriodRow, work: &Work<'_>) -> Result<(), Stop> {
    let Work {
        books, repos, ask, ..
    } = *work;
    if let Some(Bill { order: id, .. }) = &period.bill {
        let order = repos.orders().get(id)?;
        moves(
            &mut order.ok_or(ProblemCode::NotFound)?,
            OrderEvent::GivenUp,
            repos,
        )?;
        let what = sale_of(id, row, books, ask);
        call_off(repos, ask, &what, EntryKind::Sale)?;
    }
    let back = period.earned.negated();
    earning::write_down(back, &row.studio, books.zone().day(ask.now), work)?;
    period.amount = Cents::ZERO;
    period.earned = Cents::ZERO;
    period.state = PeriodState::Waived;
    period.next_try_at = None;
    repos.memberships().change_period(&period)?;
    Ok(())
}

/// Staff let go of a period that is owed.
pub fn waive(row: &mut MembershipRow, period: PeriodRow, work: &Work<'_>) -> Result<(), Stop> {
    let Work {
        books, repos, ask, ..
    } = *work;
    let_go(row, period, work)?;
    wake(row, books.zone().day(ask.now), repos, ask)?;
    Ok(note(row, MembershipChange::Waived, repos, ask)?)
}
