//! Bills for private sessions and classes. Whoever came and had no pass owes it. The bill gives a pass
//! that this visit uses up at once, so the books and a later refund work as for any visit.

use std::num::NonZeroU16;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sales::{Bill, Bills, LetBillGo, ListMyBills};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::appointment::PaidWhen;
use openmind_core::booking::BookingState;
use openmind_core::booking::policy::UnpaidClass;
use openmind_core::books::{EntryKind, Sale, SoldAs, SourceKind, sale};
use openmind_core::id::{Booking, Id, Merchant, Order, Pass, Person, Product};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_core::order::{Fulfilment, OrderEvent, OrderState};
use openmind_core::pass::{PassSource, PassState, PassUse, UsesLeft, Window, Wish, first_days};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::appointments::OptionRow;
use openmind_ports::repos::bookings::{BookingRow, BookingSource};
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::orders::{BookingPart, OrderLineRow, OrderRow, SoldThrough};
use openmind_ports::repos::passes::NewPass;

use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, RuledBy, Stop};
use crate::booking::Place;
use crate::booking::desk::{is_paid, used_since};
use crate::books::{Happened, call_off, keeper, sums, write};
use crate::checkout::off_the_reader;
use crate::deposits::come_back;
use crate::passes::worth::{bring_up_to_date, earliest_today};
use crate::passes::{give_back, right_of, take};
use crate::run::require;
use crate::sales::billing::{Owed, order_of};
use crate::sales::lists::all;
use crate::sales::shelf::{is_here, one_visit, price_of_visit};
use crate::sales::{goods, moves, source};
use crate::telling::bills::{plan, takes_cards};

const MOST_BILLS: u32 = 50;

/// How long after the bill it has to be paid. `None`: there are no bills for this.
fn days_to_pay(option: &OptionRow) -> Option<u16> {
    match option.paid {
        PaidWhen::AtBooking => None,
        // Of one with a deposit, this is only for who was never asked for it.
        PaidWhen::After | PaidWhen::Deposit => Some(0),
        PaidWhen::Invoice => Some(option.pay_days.map_or(0, std::num::NonZero::get)),
    }
}

/// Some instructors have a price of their own.
pub fn product_of<'a>(option: &'a OptionRow, place: &Place) -> &'a Id<Product> {
    let instructor = place.session.staging.instructor.as_ref();
    let mut staff = option.staff.iter();
    let own = staff.find(|one| Some(&one.person_id) == instructor);
    let own = own.and_then(|one| one.own_product_id.as_ref());
    own.unwrap_or(&option.product)
}

/// Whoever pays for this person, or else they themselves.
pub fn payer(person: &Id<Person>, repos: &dyn Repos) -> Result<Id<Person>, DbFault> {
    for one in repos.directory().guardians(person)? {
        if one.can_pay && is_here(&one.guardian, repos)? {
            return Ok(one.guardian);
        }
    }
    Ok(person.clone())
}

pub fn merchant_of(id: &Id<Merchant>, repos: &dyn Repos) -> Result<MerchantRow, Stop> {
    let mut merchants = repos.books().merchants()?.into_iter();
    let row = merchants.find(|one| one.id == *id);
    row.ok_or_else(|| ProblemCode::NotFound.into())
}

pub fn seller_of(
    place: &Place,
    repos: &dyn Repos,
) -> Result<Option<(MerchantRow, KeepsBooks)>, DbFault> {
    let mut merchants = repos.books().merchants()?.into_iter();
    let row = merchants.find(|one| one.id == place.rules.merchant);
    Ok(row.zip(place.books.clone()))
}

/// What this visit costs, unless it costs nothing. The price is that of the day on which it was
/// booked.
pub fn price_of(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<Cents>, DbFault> {
    let Some(option) = &place.option else {
        return Ok(None);
    };
    let product = product_of(option, place);
    let then = price_of_visit(product, &row.person, repos, row.created_at)?;
    let price = match then {
        Some(price) => Some(price),
        // It was not sold yet then, such as when the option costs something else now.
        None => price_of_visit(product, &row.person, repos, now)?,
    };
    Ok(price.filter(|price| *price > Cents::ZERO))
}

/// What someone has to pay for a visit, and by when.
pub struct Due {
    pub part: BookingPart,
    pub price: Cents,
    /// A pass for the visit, or nothing if it was had already.
    pub gives: Fulfilment,
    /// When the payer hears of it.
    pub tell_at: Timestamp,
    /// How long after that it has to be paid.
    pub days: u16,
}

/// They came to a class that nothing paid for. Whoever joined a course paid for it as a whole.
fn owes_class(row: &BookingRow, place: &Place, repos: &dyn Repos) -> Result<bool, Stop> {
    let came = matches!(row.state, BookingState::Booked | BookingState::Attended);
    if !came || place.option.is_some() || row.source == BookingSource::Import {
        return Ok(false);
    }
    if repos.passes().used_by(&row.id)?.is_some() {
        return Ok(false);
    }
    // What they bought for it on the web gave a pass, and its visit went back. A bill of ours was paid
    // or let go.
    let mut orders = repos.orders().of_booking(&row.id)?.into_iter();
    if orders.any(|(part, order)| part != BookingPart::Fee && order.through == SoldThrough::Billing)
    {
        return Ok(false);
    }
    let run = place.session.course.as_ref();
    let has_joined = run.map(|run| repos.courses().is_enrolled(run, &row.person));
    Ok(!has_joined.transpose()?.unwrap_or(false))
}

/// Whoever came to a class and paid nothing owes what one visit costs. A pass that they got since
/// pays first. Nobody knows whether someone whose booking was imported paid in the old system, so that
/// one stays as it is, for the desk. So does one that nothing is sold for.
pub fn bill_class(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if !owes_class(row, place, repos)? {
        return Ok(());
    }
    if let Some(used) = used_since(row, place, &Wish::Best, repos, ask)? {
        return Ok(take(&used, &row.id, repos, ask)?);
    }
    let Some((seller, _)) = seller_of(place, repos)? else {
        return Ok(());
    };
    let facts = place.facts();
    let session = (&facts.cover, facts.starts_at);
    let booked = (&row.person, row.created_at);
    let visit = one_visit(session, booked, &seller, (repos, ask.now))?;
    let Some(visit) = visit.filter(|visit| visit.price > Cents::ZERO) else {
        return Ok(());
    };
    let due = Due {
        part: BookingPart::Whole,
        price: visit.price,
        gives: Fulfilment::Pass,
        tell_at: ask.now,
        days: 0,
    };
    // An order whose visit went back pays for nothing here, and makes room for the bill.
    for (part, order) in repos.orders().of_booking(&row.id)? {
        if part != BookingPart::Fee {
            repos.orders().untie(&order.id)?;
        }
    }
    let sold = (&visit.product, facts.uses);
    let order = owe(row, place, sold, &due, (repos, ask))?;
    match (order, place.rules.booking.unpaid_class) {
        (Some(order), UnpaidClass::EmailBill) => Ok(plan(&order, ask.now, place, repos, ask)?),
        (Some(_), UnpaidClass::ListBill) | (None, _) => Ok(()),
    }
}

/// Bills a visit of a private session, if it was to be paid afterwards and nothing did. The payer
/// hears of it at `tell_at`.
pub fn bill(
    row: &BookingRow,
    place: &Place,
    tell_at: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let days = place.option.as_ref().and_then(days_to_pay);
    let Some(days) = days.filter(|_| place.books.is_some()) else {
        return Ok(());
    };
    if is_paid(row, repos)? {
        return Ok(());
    }
    let due = Due {
        part: BookingPart::Whole,
        price: price_of(row, place, repos, ask.now)?.unwrap_or(Cents::ZERO),
        gives: Fulfilment::Pass,
        tell_at,
        days,
    };
    make(row, place, &due, repos, ask)
}

/// Makes the bill of a private session, unless there is nothing to pay.
pub fn make(
    row: &BookingRow,
    place: &Place,
    due: &Due,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Some(option) = &place.option else {
        return Ok(());
    };
    let sold = (product_of(option, place), option.uses);
    match owe(row, place, sold, due, (repos, ask))? {
        Some(order) => Ok(plan(&order, due.tell_at, place, repos, ask)?),
        None => Ok(()),
    }
}

/// It is owed from now on, and nobody hears of it yet.
fn owe(
    row: &BookingRow,
    place: &Place,
    (product, uses): (&Id<Product>, NonZeroU16),
    due: &Due,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<Option<OrderRow>, Stop> {
    let Some((seller, books)) = seller_of(place, repos)? else {
        return Ok(None);
    };
    if due.price <= Cents::ZERO {
        return Ok(None);
    }
    let owed = Owed {
        studio: &place.studio.id,
        buyer: &payer(&row.person, repos)?,
        for_person: &row.person,
        product,
        sold: SoldAs::Classes,
        gives: due.gives,
        price: due.price,
        pay_by: Some(last_day(place, due.tell_at, due.days)),
    };
    // Nobody pays for it in a form any more that was open before.
    repos.bookings().untie(&row.id)?;
    let (order, line) = order_of(&owed, &seller, repos, ask)?;
    repos.orders().add(&order, std::slice::from_ref(&line))?;
    repos.orders().tie(&order.id, &row.id, due.part)?;
    let value = note_sale(&order, &books, repos, ask)?;
    if due.gives == Fulfilment::Pass {
        use_up((&line, value), (row, uses), &order, repos, ask)?;
    }
    Ok(Some(order))
}

fn last_day(place: &Place, from: Timestamp, days: u16) -> Date {
    let day = place.studio.time_zone.day(from);
    day.saturating_add(jiff::Span::new().days(days))
}

/// It is owed from now on. Answers what it is worth without tax.
pub fn note_sale(
    order: &OrderRow,
    books: &KeepsBooks,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Cents, DbFault> {
    let goods = goods(&repos.orders().lines(&order.id)?, repos)?;
    let value = Cents::sum(goods.iter().map(|(_, value)| *value));
    let owed = Sale {
        goods,
        tax: order.tax,
        tips: Cents::ZERO,
    };
    write(repos, ask, &sale_of(order, books, ask), sums(sale(&owed))?)?;
    value.map_err(|_| DbFault::TooLarge)
}

fn sale_of<'a>(order: &'a OrderRow, books: &'a KeepsBooks, ask: &Ask<'_>) -> Happened<'a> {
    Happened {
        merchant: books,
        studio: Some(&order.studio),
        at: ask.now,
        source: source(SourceKind::Order, order.id.as_str()),
    }
}

/// Gives the pass of the bill, which the visit takes.
pub fn use_up(
    (line, value): (&OrderLineRow, Cents),
    (row, visits): (&BookingRow, NonZeroU16),
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let terms = repos.products().terms(&line.product)?;
    let right = terms.as_ref().and_then(right_of);
    let (_, valid) = right.ok_or(DbFault::Corrupt { column: "kind" })?;
    let (from, until) = first_days(valid, earliest_today(repos, ask.now)?);
    let pass = NewPass {
        id: ask.new_id()?,
        person: row.person.clone(),
        product: line.product.clone(),
        merchant: order.merchant.clone(),
        source: PassSource::Order,
        source_id: Some(line.id.as_str().to_owned()),
        uses: Some(u32::from(visits.get())),
        value,
        from,
        until,
    };
    repos.passes().add(&pass, ask.now)?;
    let used = PassUse {
        pass: pass.id,
        uses: visits,
        value,
        left: UsesLeft::Count(0),
        window: Window::Fixed {
            from: Date::MIN,
            until: None,
        },
    };
    Ok(take(&used, &row.id, repos, ask)?)
}

/// Nobody has to pay it any more, so it is no income, and the visit is as if nothing paid for it.
pub fn let_go(mut order: OrderRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    moves(&mut order, OrderEvent::GivenUp, repos)?;
    off_the_reader(&order.id, repos, ask)?;
    let visit = repos.orders().visit_of(&order.id)?;
    if let Some(visit) =
        visit.filter(|visit| !matches!(visit.part, BookingPart::Rest | BookingPart::Fee))
    {
        give_back(&visit.booking, repos, ask)?;
    }
    for line in repos.orders().lines(&order.id)? {
        if let Some(pass) = &line.pass {
            end(pass, repos, ask)?;
        }
    }
    if let Some(books) = keeper(repos, &order.merchant)? {
        call_off(repos, ask, &sale_of(&order, &books, ask), EntryKind::Sale)?;
    }
    Ok(())
}

/// The pass of a bill that is let go is worth nothing, so nothing of it is lost either.
fn end(pass: &Id<Pass>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let row = repos.passes().get(pass)?;
    let left = row.map_or(Cents::ZERO, |row| row.facts.value_left);
    repos.passes().lower_value(pass, left)?;
    repos.passes().set_state(pass, PassState::Void)?;
    bring_up_to_date(pass, repos, ask)
}

/// The visit came back to this pass. If that was from a bill nobody paid, nothing is owed any more.
/// A deposit goes back.
pub fn came_back(
    pass: &Id<Pass>,
    booking: &Id<Booking>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if let Some(order) = repos.orders().open_bill_of(pass)? {
        let_go(order, repos, ask)?;
    }
    come_back(booking, repos, ask)
}

/// Whether it is a bill that nobody paid yet.
pub fn is_open_bill(order: &OrderRow) -> bool {
    order.through == SoldThrough::Billing && order.state == OrderState::AwaitingPayment
}

/// The open bill of a private session, a class or a fee.
fn open_bill(id: &Id<Order>, repos: &dyn Repos) -> Result<OrderRow, Stop> {
    let order = repos.orders().get(id)?;
    let order = order.filter(|order| order.through == SoldThrough::Billing);
    let order = order.ok_or(ProblemCode::NotFound)?;
    if repos.orders().visit_of(&order.id)?.is_none() {
        return Err(ProblemCode::NotFound.into());
    }
    if order.state != OrderState::AwaitingPayment {
        return Err(ProblemCode::NotOpen.into());
    }
    Ok(order)
}

impl Command for LetBillGo {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "let_bill_go",
        path: "/api/v1/desk/bill/let-go",
        title: "Let go of a bill",
        description: "Nobody has to pay for this private session, this class or this fee any more. It is no income. A bill of a membership is let go with `waive_period`.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PassesAdjust)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_order(&self.order_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let order = open_bill(&self.order_id, repos)?;
        let there = Scope::Studio(order.studio.clone());
        require(ask.actor, &Need::Can(Permission::PassesAdjust, there))?;
        let_go(order, repos, ask)?;
        Ok(Done {})
    }
}

impl Query for ListMyBills {
    type Answer = Bills;
    const FACTS: Facts = Facts {
        name: "list_my_bills",
        path: "/api/v1/me/bills",
        title: "My open bills",
        description: "What the caller still has to pay for private sessions, classes and fees, their own or of someone they pay for, the oldest first. Pay one with `pay_my_bill`. What is owed for a membership is with the membership.",
        from: CalledFrom::StudioSites,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Bills, Stop> {
        let mut items = Vec::new();
        for order in repos.orders().open_bills(ask.person()?, MOST_BILLS)? {
            let by_card = takes_cards(&order, repos)?;
            let told = all(vec![order], repos, ask.now)?.items;
            items.extend(told.into_iter().map(|order| Bill { by_card, order }));
        }
        Ok(Bills { items })
    }
}
