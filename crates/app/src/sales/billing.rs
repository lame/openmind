//! The order of a bill that we make by ourselves, for a membership, a private session or a class.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::books::SoldAs;
use openmind_core::id::{Id, Person, Product, Studio};
use openmind_core::money::Cents;
use openmind_core::order::{
    Fulfilment, LineAsk, OrderAsk, OrderState, PricedOrder, TaxRate, price_order,
};
use openmind_core::tax::rate_on;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::orders::{OrderLineRow, OrderRow, SoldThrough};

use crate::action::Ask;
use crate::prices::versions;

/// What someone owes, before tax that is added.
#[derive(Clone, Copy, Debug)]
pub struct Owed<'a> {
    pub studio: &'a Id<Studio>,
    pub buyer: &'a Id<Person>,
    pub for_person: &'a Id<Person>,
    pub product: &'a Id<Product>,
    pub sold: SoldAs,
    pub gives: Fulfilment,
    pub price: Cents,
    pub pay_by: Option<Date>,
}

/// The tax on something, today.
pub fn tax_today(
    product: &Id<Product>,
    seller: &MerchantRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<TaxRate, DbFault> {
    let rate = repos.products().tax_of(product)?;
    let rates = repos.products().tax_rates()?;
    let day = seller.zone.day(now);
    Ok(rate.map_or(TaxRate::NONE, |id| rate_on(&versions(&rates, &id), day)))
}

/// One product at this price, with the tax of today.
pub fn price_bill(
    (product, price, sold): (&Id<Product>, Cents, SoldAs),
    seller: &MerchantRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<PricedOrder, DbFault> {
    let tax = tax_today(product, seller, repos, now)?;
    let line = LineAsk {
        sold,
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

/// With the tax of today.
pub fn order_of(
    owed: &Owed<'_>,
    seller: &MerchantRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(OrderRow, OrderLineRow), DbFault> {
    let sold = (owed.product, owed.price, owed.sold);
    let priced = price_bill(sold, seller, repos, ask.now)?;
    let order = OrderRow {
        id: ask.new_id()?,
        number: repos.orders().next_number()?,
        merchant: seller.id.clone(),
        studio: owed.studio.clone(),
        buyer: Some(owed.buyer.clone()),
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
        pay_by: owed.pay_by,
        created_at: ask.now,
        paid_at: None,
        version: 1,
    };
    let line = OrderLineRow {
        id: ask.new_id()?,
        product: owed.product.clone(),
        price: None,
        for_person: Some(owed.for_person.clone()),
        quantity: 1,
        unit: owed.price,
        discount: Cents::ZERO,
        tax: priced.tax,
        total: priced.total,
        gives: owed.gives,
    };
    Ok((order, line))
}
