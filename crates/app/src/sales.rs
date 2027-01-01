//! Selling at the desk. A sale is worked out first and paid then, so what the client hears is what
//! they pay.

pub mod at_reader;
pub mod billing;
pub mod days;
pub mod disputes;
pub mod lists;
pub mod refund;
pub mod rules;
pub(crate) mod shelf;

use jiff::SignedDuration;
use openmind_contract::me::Done;
use openmind_contract::problem::{Param, ProblemCode};
use openmind_contract::sales::{
    DeskPayment, DeskTender, DropSale, OrderInfo, PaySale, SaleDiscount, SaleLine, StartSale,
};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::books::{Sale, SoldAs, SourceKind, Tender, payment, sale};
use openmind_core::business::Business;
use openmind_core::credit::CreditReason;
use openmind_core::id::{Discount as DiscountKind, Id, Merchant, Order, Person, Studio};
use openmind_core::measure::ORDER_PAID;
use openmind_core::merchant::{KeepsBooks, LiveMerchant};
use openmind_core::money::Cents;
use openmind_core::order::{
    Discount, Fulfilment, OrderAsk, OrderEvent, OrderRefusal, OrderState, PricedLine, PricedOrder,
    price_order, sold_at_desk,
};
use openmind_core::pass::{PassSource, first_days};
use openmind_core::split::Bps;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::books::{MerchantRow, Source};
use openmind_ports::repos::orders::{OrderLineRow, OrderRow, PaymentRow, SoldLine, SoldThrough};
use openmind_ports::repos::passes::NewPass;
use openmind_ports::repos::{DomainEvent, Repos, Saved};

use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, RuledBy, Stop};
use crate::booking::paying;
use crate::books::{Happened, sums, write};
use crate::courses::joining::join;
use crate::credit::moves_with;
use crate::discounts;
use crate::due::{book_it, is_for_a_booking};
use crate::flags::counting::happened;
use crate::form::Form;
use crate::gift_cards;
use crate::marketing::referrals::{self, Friend};
use crate::memberships::period::{self, Joined};
use crate::passes::right_of;
use crate::passes::worth::earliest_today;
use crate::run::require;
use crate::telling::receipts;
use lists::info;
use shelf::{Picked, pick_all, price_later};
pub use shelf::{Shelf, is_here};

/// How long the prices hold while someone looks for their purse.
pub const HOLDS: SignedDuration = SignedDuration::from_mins(30);
pub const MOST_LINES: usize = 50;
const MOST_PAYMENTS: usize = 5;

pub fn sells_at(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::SalesCreate, Scope::Studio(studio.clone()))
}

/// Who takes the money of a studio. Only a live one does.
pub fn till_of(
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<(MerchantRow, LiveMerchant), Stop> {
    let rules = repos.places().rules(studio)?;
    let rules = rules.ok_or(ProblemCode::NotFound)?;
    seller(&rules.merchant, repos)
}

pub fn seller(id: &Id<Merchant>, repos: &dyn Repos) -> Result<(MerchantRow, LiveMerchant), Stop> {
    let mut merchants = repos.books().merchants()?.into_iter();
    let row = merchants.find(|one| one.id == *id);
    let row = row.ok_or(ProblemCode::NotFound)?;
    let live = row.live(None);
    Ok((row, live.ok_or(ProblemCode::NotLive)?))
}

/// The same for something of one line of business, which must run here too.
pub fn seller_in(
    line: Business,
    id: &Id<Merchant>,
    repos: &dyn Repos,
) -> Result<(MerchantRow, LiveMerchant), Stop> {
    let (row, _) = seller(id, repos)?;
    let of_line = row.live(Some(line)).ok_or(ProblemCode::NotLive)?;
    Ok((row, of_line))
}

/// What a sale gets off, and what says so.
struct TakenOff {
    discount: Discount,
    by: By,
}

enum By {
    Hand,
    Code(Id<DiscountKind>),
    /// The code of the client who brought the buyer.
    Friend(Friend),
}

fn off_with_code(
    code: &str,
    wanted: &StartSale,
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<TakenOff, Stop> {
    let buyer = wanted.buyer_id.as_ref();
    let others = wanted.lines.iter();
    let others: Vec<_> = others
        .filter_map(|one| one.for_person_id.as_ref())
        .collect();
    if let Some(friend) = referrals::find(code, merchant, buyer, &others, repos)? {
        return Ok(TakenOff {
            discount: friend.off,
            by: By::Friend(friend),
        });
    }
    let row = discounts::find(code, merchant, buyer, repos, ask)?;
    Ok(TakenOff {
        discount: row.off,
        by: By::Code(row.id),
    })
}

/// Keeps what made the order cheaper.
fn keep(by: By, order: &OrderRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    match by {
        By::Hand => Ok(()),
        By::Code(_) if order.discount == Cents::ZERO => Ok(()),
        By::Code(code) => {
            let (buyer, amount) = (order.buyer.as_ref(), order.discount);
            Ok(repos.discounts().add_use(&code, &order.id, buyer, amount)?)
        }
        By::Friend(friend) => referrals::note(friend, order, repos, ask),
    }
}

fn discount_of(
    wanted: &StartSale,
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<TakenOff>, Stop> {
    let wrong = || Refusal::wrong("discount");
    let by_hand = |discount| TakenOff {
        discount,
        by: By::Hand,
    };
    match &wanted.discount {
        None => Ok(None),
        Some(SaleDiscount::Percent { bps }) => {
            let bps = Bps::new(bps.get()).map_err(|_| wrong())?;
            Ok(Some(by_hand(Discount::Percent(bps))))
        }
        Some(SaleDiscount::Amount { amount }) if *amount > Cents::ZERO => {
            Ok(Some(by_hand(Discount::Amount(*amount))))
        }
        Some(SaleDiscount::Code { code }) => Ok(Some(off_with_code(
            code.as_typed(),
            wanted,
            merchant,
            repos,
            ask,
        )?)),
        Some(SaleDiscount::Amount { .. }) => Err(wrong().into()),
    }
}

/// The desk takes only so much off by itself. More is for who may give passes away.
fn check_discount(
    wanted: &StartSale,
    priced: &PricedOrder,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let rules = repos.places().rules(&wanted.studio_id)?;
    let desk = rules.ok_or(ProblemCode::NotFound)?.desk;
    let there = Scope::Studio(wanted.studio_id.clone());
    if desk.allows(priced).map_err(|_| DbFault::TooLarge)?
        || require(ask.actor, &Need::Can(Permission::PassesAdjust, there)).is_ok()
    {
        return Ok(());
    }
    let mut refusal = Refusal::wrong("discount");
    let most = Param::Number(desk.discount_most.into());
    refusal.params.insert("most_bps".to_owned(), most);
    Err(refusal.into())
}

/// A whole discount on a pass or a membership gives it away, and that takes the right to give passes.
/// Whoever made a code has said so already.
fn check_gift(
    wanted: &StartSale,
    picked: &[Picked],
    priced: &[PricedLine],
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let is_gift = picked.iter().zip(priced).any(|(picked, priced)| {
        matches!(
            picked.gives,
            Fulfilment::Pass | Fulfilment::Membership | Fulfilment::Course
        ) && picked.ask.unit > Cents::ZERO
            && priced.total == Cents::ZERO
    });
    if !is_gift {
        return Ok(());
    }
    let there = Scope::Studio(wanted.studio_id.clone());
    require(ask.actor, &Need::Can(Permission::PassesAdjust, there))
}

fn line_row(picked: Picked, priced: &PricedLine, ask: &Ask<'_>) -> Result<OrderLineRow, DbFault> {
    Ok(OrderLineRow {
        id: ask.new_id()?,
        product: picked.product.id,
        price: picked.price,
        for_person: picked.for_person,
        quantity: picked.ask.quantity.get(),
        unit: picked.ask.unit,
        discount: priced.discount,
        tax: priced.tax,
        total: priced.total,
        gives: picked.gives,
    })
}

fn seller_of(through: SoldThrough, ask: &Ask<'_>) -> Option<Id<Person>> {
    let is_desk = through == SoldThrough::Desk;
    ask.person().ok().filter(|_| is_desk).cloned()
}

/// Adds an order at today's prices, which hold for a while.
pub fn work_out(
    wanted: &StartSale,
    seller: MerchantRow,
    through: SoldThrough,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<OrderRow, Stop> {
    repos.orders().drop_old(ask.now)?;
    let (merchant, currency, mode) = (seller.id.clone(), seller.currency, seller.tax_mode);
    let goods = Shelf::open(seller, repos, ask.now)?;
    let picked = pick_all(wanted, &goods, repos, ask)?;
    let is_shown = |one: &Picked| one.product.on_sale;
    if through == SoldThrough::Web && !picked.iter().all(is_shown) {
        return Err(Refusal::wrong("lines.product_id").into());
    }
    let off = discount_of(wanted, &merchant, repos, ask)?;
    let asked = OrderAsk {
        lines: picked.iter().map(|one| one.ask).collect(),
        discount: off.as_ref().map(|off| off.discount),
        tax: mode,
        tip: wanted.tip,
    };
    let priced = price_order(&asked).map_err(|refusal| match refusal {
        OrderRefusal::Empty | OrderRefusal::Amount(_) => Refusal::wrong("lines"),
        OrderRefusal::BelowZero => Refusal::wrong("tip"),
    })?;
    let by = off.map_or(By::Hand, |off| off.by);
    if matches!(by, By::Hand) {
        check_gift(wanted, &picked, &priced.lines, ask)?;
        check_discount(wanted, &priced, repos, ask)?;
    }
    let order = OrderRow {
        id: ask.new_id()?,
        number: repos.orders().next_number()?,
        merchant,
        studio: wanted.studio_id.clone(),
        buyer: wanted.buyer_id.clone(),
        sold_by: seller_of(through, ask),
        through,
        state: OrderState::Open,
        currency,
        subtotal: priced.subtotal,
        discount: priced.discount,
        tax: priced.tax,
        tip: priced.tip,
        total: priced.total,
        expires_at: ask.now.checked_add(HOLDS).ok(),
        pay_by: None,
        created_at: ask.now,
        paid_at: None,
        version: 1,
    };
    let lines = picked.into_iter().zip(&priced.lines);
    let lines = lines
        .map(|(picked, priced)| line_row(picked, priced, ask))
        .collect::<Result<Vec<_>, _>>()?;
    repos.orders().add(&order, &lines)?;
    keep(by, &order, repos, ask)?;
    Ok(order)
}

impl Command for StartSale {
    type Done = OrderInfo;
    const FACTS: Facts = Facts {
        name: "start_sale",
        path: "/api/v1/desk/sale/start",
        title: "Start a sale",
        description: "Works out what someone pays for visits, packs, memberships, courses, things, fees and gift cards, with today's prices, a discount and tax. It holds for half an hour. Nothing is paid or given yet.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            buyer_id: Some(Id::example(1)),
            lines: vec![SaleLine {
                product_id: Id::example(1),
                quantity: 1,
                for_person_id: None,
                amount: None,
            }],
            discount: None,
            tip: Cents::ZERO,
        }
    }

    fn needs(&self) -> Need {
        sells_at(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderInfo, Stop> {
        let (seller, _) = till_of(&self.studio_id, repos)?;
        let order = work_out(self, seller, SoldThrough::Desk, repos, ask)?;
        info(order, repos, ask.now)
    }
}

/// The order, for someone who may sell in its studio.
pub fn own(id: &Id<Order>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderRow, Stop> {
    let order = repos.orders().get(id)?.ok_or(ProblemCode::NotFound)?;
    require(ask.actor, &sells_at(&order.studio))?;
    Ok(order)
}

pub fn moves(order: &mut OrderRow, event: OrderEvent, repos: &dyn Repos) -> Result<(), Stop> {
    let next = order.state.next(event);
    order.state = next.map_err(|_| ProblemCode::NotOpen)?;
    match repos.orders().change(order)? {
        Saved::Yes => Ok(()),
        Saved::SomeoneElseChangedIt => Err(ProblemCode::ChangedMeanwhile.into()),
    }
}

pub fn source(kind: SourceKind, id: &str) -> Source {
    let id = id.to_owned();
    Source { kind, id }
}

/// What was sold, by kind, without tax.
pub fn goods(lines: &[SoldLine], repos: &dyn Repos) -> Result<Vec<(SoldAs, Cents)>, DbFault> {
    let products = repos.products();
    let mut goods = Vec::with_capacity(lines.len());
    for SoldLine { line, .. } in lines {
        let terms = products.terms(&line.product)?;
        let sold = terms.and_then(|terms| sold_at_desk(terms.kind()));
        let (sold, _) = sold.ok_or(DbFault::Corrupt { column: "kind" })?;
        let sold = match line.gives {
            Fulfilment::SignUpFee => SoldAs::Fee,
            // A visit that gives no pass was had already.
            Fulfilment::Nothing if sold == SoldAs::Classes => SoldAs::Session,
            Fulfilment::Pass
            | Fulfilment::Membership
            | Fulfilment::Course
            | Fulfilment::GiftCard
            | Fulfilment::Nothing => sold,
        };
        let amount = line.total.minus(line.tax);
        goods.push((sold, amount.map_err(|_| DbFault::TooLarge)?));
    }
    Ok(goods)
}

/// Gives the pass of a line that is paid.
fn give(
    line: &OrderLineRow,
    value: Cents,
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let corrupt = DbFault::Corrupt {
        column: "fulfil_json",
    };
    let terms = repos.products().terms(&line.product)?;
    let given = terms.as_ref().and_then(right_of);
    let ((uses, valid), person) = given.zip(line.for_person.clone()).ok_or(corrupt)?;
    let (from, until) = first_days(valid, earliest_today(repos, ask.now)?);
    let pass = NewPass {
        id: ask.new_id()?,
        person,
        product: line.product.clone(),
        merchant: order.merchant.clone(),
        source: PassSource::Order,
        source_id: Some(line.id.as_str().to_owned()),
        uses: Some(uses),
        value,
        from,
        until,
    };
    repos.passes().add(&pass, ask.now)?;
    Ok(())
}

/// Begins the membership, or notes that a later period of it is paid.
fn give_membership(
    (line, value): (&OrderLineRow, Cents),
    order: &OrderRow,
    books: &KeepsBooks,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if order.through == SoldThrough::Billing {
        let billed = repos.memberships().period_of(&line.id)?;
        return period::paid(billed.ok_or(ProblemCode::NotFound)?, books, repos, ask);
    }
    // What it costs later was right when the sale was started, as the prices of the sale were.
    let price = price_later(line, repos, order.created_at)?;
    let joined = Joined { line, value, price };
    period::join(&joined, order, books, repos, ask)
}

/// Whether they are the whole total, and no more.
fn check_whole(paid: &PaySale, order: &OrderRow) -> Result<(), Stop> {
    let sum = Cents::sum(paid.payments.iter().map(|one| one.amount));
    let mut form = Form::default();
    form.check("payments", paid.payments.len() <= MOST_PAYMENTS);
    let real = paid.payments.iter().all(|one| one.amount > Cents::ZERO);
    form.check("payments.amount", real && sum == Ok(order.total));
    Ok(form.finish()?)
}

/// Between the start and the payment someone can leave, or stop being new. Then the sale starts
/// again, with the prices that are right now.
pub fn check_people(order: &OrderRow, lines: &[SoldLine], repos: &dyn Repos) -> Result<(), Stop> {
    // A bill stays what it is, whatever became of the client.
    if order.through == SoldThrough::Billing {
        return Ok(());
    }
    let changed = || Stop::from(ProblemCode::ChangedMeanwhile);
    for SoldLine { line, .. } in lines {
        let person = line.for_person.as_ref();
        let person = person.filter(|_| line.gives == Fulfilment::Membership);
        if let Some(person) = person
            && repos.memberships().has(person, &line.product)?
        {
            return Err(changed());
        }
    }
    let people = lines.iter().filter_map(|one| one.line.for_person.as_ref());
    for person in people.chain(&order.buyer) {
        if !is_here(person, repos)? {
            return Err(changed());
        }
    }
    for person in repos.orders().welcomed(&order.id)? {
        if repos.orders().is_known(&person)? {
            return Err(changed());
        }
    }
    Ok(())
}

/// Whether someone decided to buy it just now, unlike the next period of a membership.
fn is_bought(order: &OrderRow) -> bool {
    match order.through {
        SoldThrough::Web | SoldThrough::Ios | SoldThrough::Android | SoldThrough::Desk => true,
        SoldThrough::Billing | SoldThrough::Import => false,
    }
}

/// Gives what was bought, once the whole order is paid. How it was paid is written elsewhere.
pub fn complete(
    order: &mut OrderRow,
    lines: &[SoldLine],
    books: &KeepsBooks,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    order.paid_at = Some(ask.now);
    moves(order, OrderEvent::Paid, repos)?;
    let goods = goods(lines, repos)?;
    for (SoldLine { line, .. }, (_, value)) in lines.iter().zip(&goods) {
        match line.gives {
            // A bill gave it when it was made.
            Fulfilment::Pass if order.through == SoldThrough::Billing => {}
            Fulfilment::Pass if is_for_a_booking(order, line) => {
                book_it((line, *value), order, repos, ask)?;
            }
            Fulfilment::Pass => give(line, *value, order, repos, ask)?,
            Fulfilment::Membership => {
                give_membership((line, *value), order, books, repos, ask)?;
            }
            Fulfilment::Course => join((line, *value), order, repos, ask)?,
            Fulfilment::GiftCard => gift_cards::make(line, order, repos, ask)?,
            Fulfilment::SignUpFee | Fulfilment::Nothing => {}
        }
    }
    repos.orders().note_given(&order.id, ask.now)?;
    let sold = Sale {
        goods,
        tax: order.tax,
        tips: order.tip,
    };
    let what = Happened {
        merchant: books,
        studio: Some(&order.studio),
        at: ask.now,
        source: source(SourceKind::Order, order.id.as_str()),
    };
    write(repos, ask, &what, sums(sale(&sold))?)?;
    receipts::plan(order, None, repos, ask)?;
    if let Some(buyer) = order.buyer.as_ref().filter(|_| is_bought(order)) {
        // In some countries the price has the tax in it, so what was paid is the place to start.
        let amount = order.total.minus(order.tip);
        let amount = amount.and_then(|amount| amount.minus(order.tax));
        let amount = amount.map_err(|_| DbFault::TooLarge)?;
        happened(buyer, ORDER_PAID, Some(amount), repos, ask)?;
    }
    let paid = DomainEvent::OrderPaid {
        order: order.id.clone(),
    };
    repos.events().add(&paid, ask.actor, ask.now)?;
    paying::paid(&order.id, lines, repos, ask)
}

/// A card that is still being asked may take the money.
fn check_no_card(order: &OrderRow, repos: &dyn Repos) -> Result<(), Stop> {
    let by_card = repos.card_payments().last_of(&order.id)?;
    let is_open = by_card.is_some_and(|payment| payment.state.is_open());
    if is_open {
        return Err(ProblemCode::WrongMoment.into());
    }
    Ok(())
}

fn take_money(
    paid: &PaySale,
    order: &OrderRow,
    books: &KeepsBooks,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    for one in &paid.payments {
        take_one((one.with.into(), one.amount), order, books, repos, ask)?;
    }
    Ok(())
}

/// A payment that is there at once, such as cash or credit.
pub fn take_one(
    (tender, amount): (Tender, Cents),
    order: &OrderRow,
    books: &KeepsBooks,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let row = PaymentRow {
        id: ask.new_id()?,
        tender,
        amount,
        refunded: Cents::ZERO,
        taken_back: Cents::ZERO,
        paid_back_there: Cents::ZERO,
        stopped: false,
    };
    repos.orders().add_payment(order, &row, ask.now)?;
    if tender == Tender::Credit {
        let spent = (amount.negated(), CreditReason::Spent);
        moves_with(order, &row.id, spent, repos, ask)?;
    }
    let what = Happened {
        merchant: books,
        studio: Some(&order.studio),
        at: ask.now,
        source: source(SourceKind::Payment, row.id.as_str()),
    };
    Ok(write(repos, ask, &what, sums(payment(tender, amount))?)?)
}

impl Command for PaySale {
    type Done = OrderInfo;
    const FACTS: Facts = Facts {
        name: "pay_sale",
        path: "/api/v1/desk/sale/pay",
        title: "Take the money for a sale",
        description: "Notes how a sale was paid: in cash, by check, with the buyer's credit, or elsewhere, such as with the studio's card machine. The amounts must add up to the total. Then the client has what they bought.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
            payments: vec![DeskPayment {
                with: DeskTender::Cash,
                amount: Cents::ZERO,
            }],
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::SalesCreate)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_order(&self.order_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderInfo, Stop> {
        let mut order = own(&self.order_id, repos, ask)?;
        let (_, live) = seller(&order.merchant, repos)?;
        if order.expires_at.is_some_and(|until| until <= ask.now) {
            return Err(ProblemCode::NotOpen.into());
        }
        check_whole(self, &order)?;
        check_no_card(&order, repos)?;
        let lines = repos.orders().lines(&order.id)?;
        check_people(&order, &lines, repos)?;
        let books = KeepsBooks::from(&live);
        complete(&mut order, &lines, &books, repos, ask)?;
        take_money(self, &order, &books, repos, ask)?;
        info(order, repos, ask.now)
    }
}

impl Command for DropSale {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "drop_sale",
        path: "/api/v1/desk/sale/drop",
        title: "Give up a sale",
        description: "Drops a sale that was started and not paid.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::SalesCreate)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_order(&self.order_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut order = own(&self.order_id, repos, ask)?;
        // A bill of a membership is let go with `waive_period`, by who may give passes.
        let is_bill = order.through != SoldThrough::Desk;
        if is_bill && order.state == OrderState::AwaitingPayment {
            return Err(ProblemCode::NotAllowed.into());
        }
        check_no_card(&order, repos)?;
        if order.state != OrderState::Void {
            moves(&mut order, OrderEvent::GivenUp, repos)?;
        }
        Ok(Done {})
    }
}
