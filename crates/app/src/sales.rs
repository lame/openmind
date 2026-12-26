//! Selling at the desk. A sale is worked out first and paid then, so what the client hears is what
//! they pay.

pub mod lists;
pub mod refund;

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sales::{
    DeskPayment, DeskTender, DropSale, OrderInfo, PaySale, SaleDiscount, SaleLine, StartSale,
};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::books::{Sale, SoldAs, SourceKind, payment, sale};
use openmind_core::id::{Id, Merchant, Order, Person, Price as PriceKind, Studio};
use openmind_core::merchant::{KeepsBooks, LiveMerchant};
use openmind_core::money::Cents;
use openmind_core::order::{
    Discount, Fulfilment, LineAsk, OrderAsk, OrderEvent, OrderRefusal, OrderState, PricedLine,
    TaxRate, price_order, sold_at_desk,
};
use openmind_core::pass::{PassSource, first_days};
use openmind_core::product::{Buyer, History, price_now};
use openmind_core::split::Bps;
use openmind_core::tax::rate_on;
use openmind_ports::database::DbFault;
use openmind_ports::repos::books::{MerchantRow, Source};
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::orders::{OrderLineRow, OrderRow, PaymentRow, SoldLine, SoldThrough};
use openmind_ports::repos::passes::NewPass;
use openmind_ports::repos::products::{PriceRow, ProductRow, TaxRateRow};
use openmind_ports::repos::{DomainEvent, Repos, Saved};

use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, Stop};
use crate::books::{Happened, sums, write};
use crate::form::Form;
use crate::passes::right_of;
use crate::passes::worth::earliest_today;
use crate::prices::versions;
use crate::run::require;
use lists::info;

/// How long the prices hold while someone looks for their purse.
const HOLDS: SignedDuration = SignedDuration::from_mins(30);
const MOST_LINES: usize = 50;
const MOST_PAYMENTS: usize = 5;

fn sells_at(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::SalesCreate, Scope::Studio(studio.clone()))
}

/// Who takes the money of a studio. Only a live one does.
fn till_of(studio: &Id<Studio>, repos: &dyn Repos) -> Result<(MerchantRow, LiveMerchant), Stop> {
    let rules = repos.places().rules(studio)?;
    let rules = rules.ok_or(ProblemCode::NotFound)?;
    seller(&rules.merchant, repos)
}

fn seller(id: &Id<Merchant>, repos: &dyn Repos) -> Result<(MerchantRow, LiveMerchant), Stop> {
    let mut merchants = repos.books().merchants()?.into_iter();
    let row = merchants.find(|one| one.id == *id);
    let row = row.ok_or(ProblemCode::NotFound)?;
    let live = LiveMerchant::check(row.id.clone(), row.zone.clone(), row.state);
    Ok((row, live.ok_or(ProblemCode::NotLive)?))
}

/// All that is needed to know what something costs.
struct Shelf {
    seller: MerchantRow,
    products: Vec<ProductRow>,
    prices: Vec<PriceRow>,
    rates: Vec<TaxRateRow>,
    now: Timestamp,
}

/// One thing with its price, before discount and tax.
struct Picked {
    product: ProductRow,
    price: Id<PriceKind>,
    gives: Fulfilment,
    for_person: Option<Id<Person>>,
    ask: LineAsk,
}

fn buyer(person: Option<&Id<Person>>, repos: &dyn Repos) -> Result<Buyer, DbFault> {
    let Some(person) = person else {
        // Nobody knows whether they are new, so they pay what everyone pays.
        return Ok(Buyer {
            history: History::Known,
            tags: BTreeSet::new(),
        });
    };
    Ok(Buyer {
        history: if repos.orders().is_known(person)? {
            History::Known
        } else {
            History::New
        },
        tags: repos.tags().of(person)?.into_iter().collect(),
    })
}

impl Shelf {
    fn open(seller: MerchantRow, repos: &dyn Repos, now: Timestamp) -> Result<Self, DbFault> {
        Ok(Self {
            seller,
            products: repos.products().all()?,
            prices: repos.products().prices(now)?,
            rates: repos.products().tax_rates()?,
            now,
        })
    }

    /// `None`: this merchant does not sell it at the desk, or not to this person.
    fn pick(
        &self,
        line: &SaleLine,
        for_person: Option<&Id<Person>>,
        quantity: NonZeroU32,
        repos: &dyn Repos,
    ) -> Result<Option<Picked>, DbFault> {
        let mut products = self.products.iter();
        let product =
            products.find(|one| one.id == line.product_id && one.merchant == self.seller.id);
        let way = product.and_then(|one| Some((one, sold_at_desk(one.terms.kind())?)));
        let Some((product, (sold, gives))) = way else {
            return Ok(None);
        };
        let own = self.prices.iter().filter(|row| row.product == product.id);
        let own: Vec<_> = own.collect();
        let prices: Vec<_> = own.iter().map(|row| row.price.clone()).collect();
        let Some(price) = price_now(&prices, &buyer(for_person, repos)?, self.now) else {
            return Ok(None);
        };
        let row = own.iter().find(|row| row.price == *price);
        let day = self.seller.zone.day(self.now);
        let rate = product.tax_rate.as_ref();
        let tax = rate.map_or(TaxRate::NONE, |id| rate_on(&versions(&self.rates, id), day));
        Ok(row.map(|row| Picked {
            product: product.clone(),
            price: row.id.clone(),
            gives,
            for_person: for_person.cloned(),
            ask: LineAsk {
                sold,
                unit: price.amount,
                quantity,
                tax,
            },
        }))
    }
}

/// A pass is one line each, so that each can be refunded by itself.
fn split(picked: Picked, into: &mut Vec<Picked>) {
    if picked.gives == Fulfilment::Nothing {
        into.push(picked);
        return;
    }
    for _ in 0..picked.ask.quantity.get() {
        into.push(Picked {
            product: picked.product.clone(),
            price: picked.price.clone(),
            gives: picked.gives,
            for_person: picked.for_person.clone(),
            ask: LineAsk {
                quantity: NonZeroU32::MIN,
                ..picked.ask
            },
        });
    }
}

fn is_here(person: &Id<Person>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let person = repos.directory().get(person)?;
    Ok(person.is_some_and(|one| one.presence == Presence::Active))
}

/// The lines, each with its price. Every line that cannot be sold is a wrong field.
fn pick_all(wanted: &StartSale, shelf: &Shelf, repos: &dyn Repos) -> Result<Vec<Picked>, Stop> {
    let mut form = Form::default();
    form.check("lines", (1..=MOST_LINES).contains(&wanted.lines.len()));
    let mut all = Vec::new();
    for line in wanted.lines.iter().take(MOST_LINES) {
        let person = line.for_person_id.as_ref().or(wanted.buyer_id.as_ref());
        let quantity = NonZeroU32::new(line.quantity).filter(|it| it.get() <= 50);
        form.check("lines.quantity", quantity.is_some());
        let quantity = quantity.unwrap_or(NonZeroU32::MIN);
        let Some(picked) = shelf.pick(line, person, quantity, repos)? else {
            form.check("lines.product_id", false);
            continue;
        };
        let fits = match (picked.gives, person) {
            (Fulfilment::Nothing, None) => true,
            (Fulfilment::Pass, None) => false,
            (_, Some(person)) => is_here(person, repos)?,
        };
        form.check("lines.for_person_id", fits);
        split(picked, &mut all);
    }
    form.check("lines", all.len() <= MOST_LINES);
    if let Some(buyer) = &wanted.buyer_id {
        form.check("buyer_id", is_here(buyer, repos)?);
    }
    form.finish()?;
    Ok(all)
}

fn discount_of(wanted: &StartSale) -> Result<Option<Discount>, Stop> {
    let wrong = || Refusal::wrong("discount");
    match wanted.discount {
        None => Ok(None),
        Some(SaleDiscount::Percent { bps }) if bps > 0 => {
            let bps = Bps::new(bps).map_err(|_| wrong())?;
            Ok(Some(Discount::Percent(bps)))
        }
        Some(SaleDiscount::Amount { amount }) if amount > Cents::ZERO => {
            Ok(Some(Discount::Amount(amount)))
        }
        Some(_) => Err(wrong().into()),
    }
}

fn line_row(picked: Picked, priced: &PricedLine, ask: &Ask<'_>) -> Result<OrderLineRow, DbFault> {
    Ok(OrderLineRow {
        id: ask.new_id()?,
        product: picked.product.id,
        price: Some(picked.price),
        for_person: picked.for_person,
        quantity: picked.ask.quantity.get(),
        unit: picked.ask.unit,
        discount: priced.discount,
        tax: priced.tax,
        total: priced.total,
        gives: picked.gives,
    })
}

impl Command for StartSale {
    type Done = OrderInfo;
    const FACTS: Facts = Facts {
        name: "start_sale",
        path: "/api/v1/desk/sale/start",
        title: "Start a sale",
        description: "Works out what someone pays for visits, packs, things and fees, with today's prices, a discount and tax. It holds for half an hour. Nothing is paid or given yet.",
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
            }],
            discount: None,
            tip: Cents::ZERO,
        }
    }

    fn needs(&self) -> Need {
        sells_at(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderInfo, Stop> {
        let (row, _) = till_of(&self.studio_id, repos)?;
        repos.orders().drop_old(ask.now)?;
        let (merchant, currency, mode) = (row.id.clone(), row.currency, row.tax_mode);
        let goods = Shelf::open(row, repos, ask.now)?;
        let picked = pick_all(self, &goods, repos)?;
        let wanted = OrderAsk {
            lines: picked.iter().map(|one| one.ask).collect(),
            discount: discount_of(self)?,
            tax: mode,
            tip: self.tip,
        };
        let priced = price_order(&wanted).map_err(|refusal| match refusal {
            OrderRefusal::Empty | OrderRefusal::Amount(_) => Refusal::wrong("lines"),
            OrderRefusal::BelowZero => Refusal::wrong("tip"),
        })?;
        let order = OrderRow {
            id: ask.new_id()?,
            number: repos.orders().next_number()?,
            merchant,
            studio: self.studio_id.clone(),
            buyer: self.buyer_id.clone(),
            sold_by: ask.person().ok().cloned(),
            through: SoldThrough::Desk,
            state: OrderState::Open,
            currency,
            subtotal: priced.subtotal,
            discount: priced.discount,
            tax: priced.tax,
            tip: priced.tip,
            total: priced.total,
            expires_at: ask.now.checked_add(HOLDS).ok(),
            created_at: ask.now,
            paid_at: None,
            version: 1,
        };
        let lines = picked.into_iter().zip(&priced.lines);
        let lines = lines
            .map(|(picked, priced)| line_row(picked, priced, ask))
            .collect::<Result<Vec<_>, _>>()?;
        repos.orders().add(&order, &lines)?;
        info(order, repos)
    }
}

/// The order, for someone who may sell in its studio.
fn own(id: &Id<Order>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderRow, Stop> {
    let order = repos.orders().get(id)?.ok_or(ProblemCode::NotFound)?;
    require(ask.actor, &sells_at(&order.studio))?;
    Ok(order)
}

fn moves(order: &mut OrderRow, event: OrderEvent, repos: &dyn Repos) -> Result<(), Stop> {
    let next = order.state.next(event);
    order.state = next.map_err(|_| ProblemCode::NotOpen)?;
    match repos.orders().change(order)? {
        Saved::Yes => Ok(()),
        Saved::SomeoneElseChangedIt => Err(ProblemCode::ChangedMeanwhile.into()),
    }
}

fn source(kind: SourceKind, id: &str) -> Source {
    let id = id.to_owned();
    Source { kind, id }
}

/// What was sold, by kind, without tax.
fn goods(lines: &[SoldLine], repos: &dyn Repos) -> Result<Vec<(SoldAs, Cents)>, DbFault> {
    let products = repos.products();
    let mut goods = Vec::with_capacity(lines.len());
    for SoldLine { line, .. } in lines {
        let terms = products.terms(&line.product)?;
        let sold = terms.and_then(|terms| sold_at_desk(terms.kind()));
        let (sold, _) = sold.ok_or(DbFault::Corrupt { column: "kind" })?;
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

/// Whether they are the whole total, and no more.
fn check_whole(paid: &PaySale, order: &OrderRow) -> Result<(), Stop> {
    let sum = Cents::sum(paid.payments.iter().map(|one| one.amount));
    let mut form = Form::default();
    form.check("payments", paid.payments.len() <= MOST_PAYMENTS);
    let real = paid.payments.iter().all(|one| one.amount > Cents::ZERO);
    form.check("payments.amount", real && sum == Ok(order.total));
    Ok(form.finish()?)
}

fn take_money(
    paid: &PaySale,
    order: &OrderRow,
    books: &KeepsBooks,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    for one in &paid.payments {
        let row = PaymentRow {
            id: ask.new_id()?,
            tender: one.with.into(),
            amount: one.amount,
            refunded: Cents::ZERO,
        };
        repos.orders().add_payment(order, &row, ask.now)?;
        let what = Happened {
            merchant: books,
            studio: Some(&order.studio),
            at: ask.now,
            source: source(SourceKind::Payment, row.id.as_str()),
        };
        write(repos, ask, &what, sums(payment(row.tender, row.amount))?)?;
    }
    Ok(())
}

impl Command for PaySale {
    type Done = OrderInfo;
    const FACTS: Facts = Facts {
        name: "pay_sale",
        path: "/api/v1/desk/sale/pay",
        title: "Take the money for a sale",
        description: "Notes how a sale was paid: in cash, by check or elsewhere, such as with the studio's card machine. The amounts must add up to the total. Then the client has what they bought.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderInfo, Stop> {
        let mut order = own(&self.order_id, repos, ask)?;
        let (_, live) = seller(&order.merchant, repos)?;
        if order.expires_at.is_some_and(|until| until <= ask.now) {
            return Err(ProblemCode::NotOpen.into());
        }
        check_whole(self, &order)?;
        order.paid_at = Some(ask.now);
        moves(&mut order, OrderEvent::Paid, repos)?;
        let books = KeepsBooks::from(&live);
        let lines = repos.orders().lines(&order.id)?;
        let goods = goods(&lines, repos)?;
        for (SoldLine { line, .. }, (_, value)) in lines.iter().zip(&goods) {
            if line.gives == Fulfilment::Pass {
                give(line, *value, &order, repos, ask)?;
            }
        }
        repos.orders().note_given(&order.id, ask.now)?;
        let sold = Sale {
            goods,
            tax: order.tax,
            tips: order.tip,
        };
        let what = Happened {
            merchant: &books,
            studio: Some(&order.studio),
            at: ask.now,
            source: source(SourceKind::Order, order.id.as_str()),
        };
        write(repos, ask, &what, sums(sale(&sold))?)?;
        take_money(self, &order, &books, repos, ask)?;
        let paid = DomainEvent::OrderPaid {
            order: order.id.clone(),
        };
        repos.events().add(&paid, ask.actor, ask.now)?;
        info(order, repos)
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

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::SalesCreate)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut order = own(&self.order_id, repos, ask)?;
        if order.state != OrderState::Void {
            moves(&mut order, OrderEvent::GivenUp, repos)?;
        }
        Ok(Done {})
    }
}
