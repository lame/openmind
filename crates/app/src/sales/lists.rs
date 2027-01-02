//! What was sold, for the desk, for the books and for the client.

use jiff::Timestamp;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sales::{
    BroughtBy, GetOrder, ListClientOrders, ListMyOrders, ListSales, OrderInfo, OrderLineInfo,
    OrderSite, Orders, PaymentInfo, RefundInfo,
};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Order, Person, Studio};
use openmind_core::order::Fulfilment;
use openmind_core::search::starts;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::orders::{
    GivenBack, OrderRow, PaymentRow, SoldLine, SoldThrough, Wanted,
};

use super::days::span;
use crate::about;
use crate::action::{Ask, CalledFrom, Facts, Query, Refusal, RuledBy, Stop};
use crate::family::on_behalf_of;
use crate::form::Form;
use crate::gift_cards;
use crate::run::require;

/// Of a page, or of a person.
const MOST: u32 = 50;

pub fn sees_sales(studio: &Id<Studio>) -> Need {
    let there = |permission| Need::Can(permission, Scope::Studio(studio.clone()));
    Need::AnyOf(vec![
        there(Permission::SalesCreate),
        there(Permission::MoneyView),
        there(Permission::MoneyRefund),
    ])
}

pub fn sees_some_sales() -> Need {
    Need::AnyOf(vec![
        Need::CanSomewhere(Permission::SalesCreate),
        Need::CanSomewhere(Permission::MoneyView),
        Need::CanSomewhere(Permission::MoneyRefund),
    ])
}

fn line(sold: SoldLine, repos: &dyn Repos, now: Timestamp) -> Result<OrderLineInfo, Stop> {
    let gift_card = if sold.line.gives == Fulfilment::GiftCard {
        gift_cards::info(&sold.line.id, repos, now)?
    } else {
        None
    };
    Ok(OrderLineInfo {
        gift_card,
        order_line_id: sold.line.id,
        product_id: sold.line.product,
        name: sold.name,
        gives: sold.line.gives,
        for_person_id: sold.line.for_person,
        quantity: sold.line.quantity,
        unit: sold.line.unit,
        discount: sold.line.discount,
        tax: sold.line.tax,
        total: sold.line.total,
        refunded: sold.refunded,
        pass_id: sold.pass,
    })
}

fn payment(row: PaymentRow) -> PaymentInfo {
    PaymentInfo {
        payment_id: row.id,
        with: row.tender,
        amount: row.amount,
        refunded: row.refunded,
        taken_back: row.taken_back,
        paid_back_there: row.paid_back_there,
        stopped: row.stopped,
    }
}

fn refund(row: GivenBack) -> RefundInfo {
    RefundInfo {
        refund_id: row.id,
        payment_id: row.payment,
        order_line_id: row.line,
        amount: row.amount,
        back_to: row.back_to,
        state: row.state,
        at: row.at,
    }
}

fn name_of(person: &Id<Person>, repos: &dyn Repos) -> Result<Option<String>, DbFault> {
    let person = repos.directory().get(person)?;
    Ok(person.map(|person| {
        let name = person.details.name;
        format!("{} {}", name.given, name.family).trim().to_owned()
    }))
}

/// For staff alone: a client never reads who else comes here.
fn brought_by(order: &Id<Order>, repos: &dyn Repos) -> Result<Option<BroughtBy>, DbFault> {
    let Some(row) = repos.referrals().of_order(order)? else {
        return Ok(None);
    };
    Ok(Some(BroughtBy {
        name: name_of(&row.referrer, repos)?.unwrap_or_default(),
        person_id: row.referrer,
        reward: row.reward,
        state: row.state,
    }))
}

pub fn info(order: OrderRow, repos: &dyn Repos, now: Timestamp) -> Result<OrderInfo, Stop> {
    let lines = repos.orders().lines(&order.id)?.into_iter();
    let lines = lines.map(|one| line(one, repos, now));
    let payments = repos.orders().payments(&order.id)?;
    let still_booked = if payments.iter().any(|one| one.stopped) {
        repos.orders().still_booked(&order.id, now)?
    } else {
        0
    };
    let refunds = repos.orders().refunds(&order.id)?;
    let name = match &order.buyer {
        Some(buyer) => name_of(buyer, repos)?,
        None => None,
    };
    let mut studios = repos.places().studios()?.into_iter();
    let studio = studios.find(|one| one.id == order.studio);
    let studio = studio.ok_or(ProblemCode::NotFound)?;
    let from = repos.sites().order_from(&order.id)?;
    let visit = repos.orders().visit_of(&order.id)?;
    Ok(OrderInfo {
        site: from.map(|from| OrderSite {
            site_id: from.site,
            data: from.data,
        }),
        pay_by: order.pay_by,
        session_at: visit.map(|visit| visit.starts_at),
        at_desk: order.through == SoldThrough::Desk,
        time_zone: studio.time_zone.name().to_owned(),
        tip_refunded: repos.orders().tip_refunded(&order.id)?,
        order_id: order.id,
        number: order.number,
        studio_id: order.studio,
        state: order.state,
        buyer_id: order.buyer,
        buyer_name: name,
        currency: order.currency.to_string(),
        subtotal: order.subtotal,
        discount: order.discount,
        tax: order.tax,
        tip: order.tip,
        total: order.total,
        created_at: order.created_at,
        paid_at: order.paid_at,
        brought_by: None,
        lines: lines.collect::<Result<_, _>>()?,
        payments: payments.into_iter().map(payment).collect(),
        still_booked,
        refunds: refunds.into_iter().map(refund).collect(),
    })
}

pub fn all(rows: Vec<OrderRow>, repos: &dyn Repos, now: Timestamp) -> Result<Orders, Stop> {
    let items = rows.into_iter().map(|order| info(order, repos, now));
    Ok(Orders {
        items: items.collect::<Result<_, _>>()?,
    })
}

/// So many digits are a phone number, without its area.
const PHONE: usize = 7;

/// A short number is that of a sale, and a long one a phone number. With `#` it is always that of a sale.
fn wanted(typed: &str) -> Wanted {
    let typed = typed.trim();
    let after_sign = typed.strip_prefix('#').map(str::trim_start);
    let number = after_sign.unwrap_or(typed);
    let is_number = !number.is_empty() && number.chars().all(|one| one.is_ascii_digit());
    if is_number && (after_sign.is_some() || number.len() < PHONE) {
        // No sale has a number that is too long to be read.
        Wanted::Number(number.parse().unwrap_or(i64::MAX))
    } else {
        Wanted::Buyer(starts(typed))
    }
}

impl Query for ListSales {
    type Answer = Orders;
    const FACTS: Facts = Facts {
        name: "list_sales",
        path: "/api/v1/desk/sales",
        title: "The sales of a studio",
        description: "What a studio sold, the newest first, 50 at a time: all of it, what was paid on one day, or what fits a search for a number or a buyer. Give the number of the last one of a page as `below` to see the next page.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            below: None,
            on: None,
            search: None,
        }
    }

    fn needs(&self) -> Need {
        sees_sales(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Orders, Stop> {
        let (studio, below, orders) = (&self.studio_id, self.below, repos.orders());
        let rows = match (&self.search, &self.on) {
            (Some(_), Some(_)) => return Err(Refusal::wrong("on").into()),
            (Some(typed), None) => orders.found(studio, &wanted(typed), below, MOST)?,
            (None, Some(day)) => {
                let mut form = Form::default();
                let day = form.take("on", day);
                form.finish()?;
                let day = day?;
                let within = span(studio, (day, day), repos)?;
                orders.paid_within(studio, within, below, MOST)?
            }
            (None, None) => orders.of_studio(studio, below, MOST)?,
        };
        all(rows, repos, ask.now)
    }
}

impl Query for GetOrder {
    type Answer = OrderInfo;
    const FACTS: Facts = Facts {
        name: "get_order",
        path: "/api/v1/desk/sale",
        title: "One sale",
        description: "What was sold, how it was paid and what went back.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_some_sales()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_order(&self.order_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderInfo, Stop> {
        let order = repos.orders().get(&self.order_id)?;
        let order = order.ok_or(ProblemCode::NotFound)?;
        require(ask.actor, &sees_sales(&order.studio))?;
        let brought_by = brought_by(&order.id, repos)?;
        Ok(OrderInfo {
            brought_by,
            ..info(order, repos, ask.now)?
        })
    }
}

impl Query for ListClientOrders {
    type Answer = Orders;
    const FACTS: Facts = Facts {
        name: "list_client_orders",
        path: "/api/v1/people/orders",
        title: "What a client bought",
        description: "The last 50 orders that a person paid for, or got something from, or the bills for them that nobody has paid yet.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            unpaid: false,
        }
    }

    fn needs(&self) -> Need {
        sees_some_sales()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Orders, Stop> {
        // In another studio they may be none of the caller's business.
        let studios = repos.places().studios()?.into_iter().map(|one| one.id);
        let studios = studios.filter(|id| require(ask.actor, &sees_sales(id)).is_ok());
        let studios: Vec<_> = studios.collect();
        let rows = if self.unpaid {
            let mut bills = repos.orders().owed_for(&self.person_id, MOST)?;
            bills.retain(|bill| studios.contains(&bill.studio));
            bills
        } else {
            repos.orders().of_person(&self.person_id, &studios, MOST)?
        };
        all(rows, repos, ask.now)
    }
}

impl Query for ListMyOrders {
    type Answer = Orders;
    const FACTS: Facts = Facts {
        name: "list_my_orders",
        path: "/api/v1/me/orders",
        title: "What I bought",
        description: "The last 50 orders of the person who asks, or of someone they look after.",
        from: CalledFrom::StudioSites,
        // No consent text of a program names what someone paid.
        scope: None,
    };

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self::default()
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Orders, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        let rows = repos.orders().bought_by(&person, MOST)?;
        all(rows, repos, ask.now)
    }
}

/// The payment with this id.
pub fn paid_with(
    order: &OrderRow,
    id: &Id<openmind_core::id::Payment>,
    repos: &dyn Repos,
) -> Result<Option<PaymentRow>, DbFault> {
    let mut payments = repos.orders().payments(&order.id)?.into_iter();
    Ok(payments.find(|one| one.id == *id))
}
