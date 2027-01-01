//! Buying on the web, with a card. The order and its payment are written first, and Stripe is asked
//! then. The person fills in the card in a form of Stripe, so we never see it.

pub mod balance;
pub mod bill_box;
pub mod box_cards;
pub mod box_page;
pub mod follow;
pub mod give_back;
pub mod in_box;
pub mod news;
pub mod robots;
pub mod settle;
pub mod unused;

use crate::lines::follows;
use openmind_core::business::Business;
use std::collections::BTreeMap;

use openmind_contract::checkout::{
    CardForm, CardPayment, CheckCheckout, Checkout, GetCardForm, LeaveCheckout, PaysAt,
    StartCheckout,
};
use openmind_contract::problem::ProblemCode;
use openmind_contract::sales::{SaleDiscount, SaleLine, StartSale};
use openmind_contract::sign_in::Token;
use openmind_core::access::Need;
use openmind_core::books::Tender;
use openmind_core::credit::{goods_by_card, split_total};
use openmind_core::id::{Booking, CardReader, Id, Order, PaymentMethod};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_core::order::{Fulfilment, OrderEvent, OrderState};
use openmind_core::payment::{PaymentEvent, PaymentFailure, PaymentState, PaymentStep};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::payments::{PaymentAccounts, PaymentSeen, ProviderReader, WaitsFor};
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::connections::AccountRow;
use openmind_ports::repos::orders::{BookingPart, OrderRow, SoldLine, SoldThrough};
use openmind_ports::repos::payment_box::InBox;
use openmind_ports::repos::sites::OrderFrom;
use openmind_ports::repos::{Repos, Store};

use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Said, Stop};
use crate::booking::Place;
use crate::booking::paying::{check_fits, kept_place, place_of};
use crate::card_accounts::{account_of, open, takes_cards};
use crate::due::{is_for_a_booking, order_for};
use crate::family::on_behalf_of;
use crate::form::too_many;
use crate::sales::lists::info;
use crate::sales::{HOLDS, check_people, complete, moves, take_one, till_of, work_out};
use follow::{follow_from_now, look_once, reader_of};

/// Orders that one person has begun to pay. More than that is not shopping.
const MOST_BEGUN: u32 = 5;

/// Texts that a website writes with an order.
const MOST_DATA: usize = 10;

/// What the caller buys on the web, or a bill of theirs. Any other order is as if it were not there.
fn mine(id: &Id<Order>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderRow, Stop> {
    let caller = ask.person()?;
    let order = repos.orders().get(id)?;
    let order = order.filter(|order| {
        order.buyer.as_ref() == Some(caller)
            && matches!(order.through, SoldThrough::Web | SoldThrough::Billing)
    });
    Ok(order.ok_or(ProblemCode::NotFound)?)
}

/// The same order, for the rules of who may do what.
pub fn of_buyer(id: &Id<Order>, through: &[SoldThrough], repos: &dyn Repos) -> Result<About, Stop> {
    let order = repos.orders().get(id)?;
    let order = order.filter(|order| through.contains(&order.through));
    Ok(About {
        owner: order.and_then(|order| order.buyer),
        ..About::default()
    })
}

pub fn shown(id: &Id<Order>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Checkout, Stop> {
    let order = repos.orders().get(id)?.ok_or(ProblemCode::NotFound)?;
    let payment = repos.card_payments().last_of(id)?;
    let money_back = match &payment {
        Some(row) if row.failure == Some(PaymentFailure::SentBack) => {
            let mut tries = repos.card_refunds().of_payment(&row.id)?;
            tries.pop().map(|row| row.state)
        }
        Some(_) | None => None,
    };
    Ok(Checkout {
        payment_box: in_box::ticket_for(&order, repos, ask)?,
        place: place_of(id, repos)?,
        order: info(order, repos, ask.now)?,
        payment: payment.map(|row| CardPayment {
            payment_id: row.id,
            state: row.state,
            failure: row.failure,
            money_back,
        }),
    })
}

/// What an order is paid with.
#[derive(Clone, Debug)]
pub enum With {
    /// The form of Stripe on our own page.
    Form,
    Saved(Id<PaymentMethod>),
    /// Our payment box on a website.
    Box(InBox),
    /// A reader on the counter.
    Reader(Id<CardReader>),
}

/// A new try to pay an order by card, less what credit pays once the card has paid the rest. It is
/// followed until it is over.
pub fn begin(
    (order, credit): (&OrderRow, Cents),
    attempt: u32,
    with: With,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<CardPaymentRow, Stop> {
    let (card, here, reader) = match with {
        With::Form => (None, None, None),
        With::Saved(card) => (Some(card), None, None),
        With::Box(here) => (None, Some(here), None),
        With::Reader(reader) => (None, None, Some(reader)),
    };
    let extra = order.tax.plus(order.tip);
    let goods = extra.and_then(|extra| order.total.minus(extra));
    let goods = goods.and_then(|goods| goods_by_card(goods, credit));
    let amount = order.total.minus(credit);
    let row = CardPaymentRow {
        id: ask.new_id()?,
        order: order.id.clone(),
        merchant: order.merchant.clone(),
        amount: amount.map_err(|_| DbFault::TooLarge)?,
        goods: goods.map_err(|_| DbFault::TooLarge)?,
        state: PaymentState::Starting,
        provider: None,
        attempt,
        card,
        here,
        reader,
        failure: None,
        created_at: ask.now,
        settled_at: None,
    };
    repos.card_payments().add(&row)?;
    follow_from_now(&row, repos, ask)?;
    Ok(row)
}

/// What the caller wants, for people they may buy for.
fn wanted(checkout: &StartCheckout, repos: &dyn Repos, ask: &Ask<'_>) -> Result<StartSale, Stop> {
    let lines = checkout.lines.iter().take(crate::sales::MOST_LINES + 1);
    let lines = lines.map(|line| {
        Ok(SaleLine {
            for_person_id: Some(on_behalf_of(line.for_person_id.as_ref(), repos, ask)?),
            ..line.clone()
        })
    });
    Ok(StartSale {
        studio_id: checkout.studio_id.clone(),
        buyer_id: Some(ask.person()?.clone()),
        lines: lines.collect::<Result<_, Stop>>()?,
        discount: checkout.code.clone().map(|code| SaleDiscount::Code {
            code: code.into_typed(),
        }),
        tip: Cents::ZERO,
    })
}

/// A client alone gets one thing for nothing with a code, or it could empty the shop. A membership
/// needs a card for what comes later, and nobody is asked for one when there is nothing to pay.
fn check_free(lines: &[SoldLine]) -> Result<(), ProblemCode> {
    let is_one = matches!(lines, [one] if one.line.quantity == 1 && one.line.gives != Fulfilment::Membership);
    is_one.then_some(()).ok_or(ProblemCode::DiscountNotForThis)
}

/// What credit pays, and what is left for the card.
fn split(
    wanted: &StartCheckout,
    order: &OrderRow,
    lines: &[SoldLine],
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(Cents, Cents), Stop> {
    if wanted.code.is_some() && order.total == Cents::ZERO {
        check_free(lines)?;
    }
    let Some(buyer) = order.buyer.as_ref().filter(|_| wanted.use_credit) else {
        return Ok((Cents::ZERO, order.total));
    };
    let buys = |what| lines.iter().any(|one| one.line.gives == what);
    if buys(Fulfilment::Membership) {
        return Err(Refusal::wrong("use_credit").into());
    }
    // A bad script there could have it sent to itself.
    if ask.is_from_elsewhere() && buys(Fulfilment::GiftCard) {
        return Err(ask.on_our_pages("/prices"));
    }
    if follows(Business::Classes, &order.merchant, repos)? {
        // The old system still keeps the credit.
        return Ok((Cents::ZERO, order.total));
    }
    let left = repos.credit().left(buyer, &order.merchant)?;
    Ok(split_total(order.total, left).map_err(|_| DbFault::TooLarge)?)
}

/// The website where the order begins, with what it writes for itself.
fn began_on(wanted: &StartCheckout, ask: &Ask<'_>) -> Result<Option<OrderFrom>, Refusal> {
    let data = &wanted.site_data;
    let Some((page, site)) = ask.page.and_then(|page| Some((page, page.site.as_ref()?))) else {
        let is_ours = data.is_empty();
        return is_ours.then_some(None).ok_or(Refusal::wrong("site_data"));
    };
    let is_short =
        |(name, text): (&String, &String)| (1..=40).contains(&name.len()) && text.len() <= 200;
    if data.len() > MOST_DATA || !data.iter().all(is_short) {
        return Err(Refusal::wrong("site_data"));
    }
    Ok(Some(OrderFrom {
        site: site.id.clone(),
        origin: page.origin.clone(),
        data: data.clone(),
    }))
}

/// The order that was begun for this place before, if it is the same one. Any other is given up, so
/// that nobody pays for one place twice.
fn still_open(
    (asked, from): (&StartCheckout, Option<&OrderFrom>),
    booking: &Id<Booking>,
    wanted: &StartSale,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<Id<Order>>, Stop> {
    let Some(before) = repos.bookings().order_of(booking)? else {
        return Ok(None);
    };
    let before = repos.orders().get(&before)?.ok_or(ProblemCode::NotFound)?;
    if before.state != OrderState::AwaitingPayment {
        return Ok(None);
    }
    let payment = repos.card_payments().last_of(&before.id)?;
    // One that is being called off takes no more money soon, so nobody can go on with it.
    let is_ending = payment
        .as_ref()
        .is_some_and(|payment| payment.state == PaymentState::Cancelling);
    if !is_ending
        && let Some(by_card) = by_card(&before, payment.as_ref(), repos)?
        && began_here(&before.id, from, repos)?
        && is_same(asked, wanted, (&before, by_card), repos)?
    {
        return Ok(Some(before.id));
    }
    if !is_ending && payment.is_some_and(|payment| is_at_work(&payment)) {
        return Err(ProblemCode::WrongMoment.into());
    }
    leave(&before.id, repos, ask)?;
    Ok(None)
}

/// Whether it began on the page that asks now. The other page has another way to pay it.
fn began_here(
    order: &Id<Order>,
    from: Option<&OrderFrom>,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    let began = repos.sites().order_from(order)?.map(|one| one.origin);
    Ok(began.as_ref() == from.map(|from| &from.origin))
}

/// What a card pays of it, if it still can. In our payment box, no payment begins before a card is
/// typed.
fn by_card(
    order: &OrderRow,
    payment: Option<&CardPaymentRow>,
    repos: &dyn Repos,
) -> Result<Option<Cents>, DbFault> {
    let credit = repos.payment_box().credit_in_box(&order.id)?;
    Ok(match credit {
        Some(credit) => order.total.minus(credit).ok(),
        None => payment.map(|payment| payment.amount),
    })
}

fn is_same(
    asked: &StartCheckout,
    wanted: &StartSale,
    (before, by_card): (&OrderRow, Cents),
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    let is_plain = asked.code.is_none() && !asked.use_credit && before.discount == Cents::ZERO;
    Ok(is_plain
        && before.buyer == wanted.buyer_id
        && by_card == before.total
        && buys_the_same(&wanted.lines, before, &repos.orders().lines(&before.id)?))
}

fn buys_the_same(wanted: &[SaleLine], before: &OrderRow, lines: &[SoldLine]) -> bool {
    let is_what_is_due = lines.iter().any(|one| is_for_a_booking(before, &one.line));
    if wanted.is_empty() || is_what_is_due {
        return wanted.is_empty() && is_what_is_due;
    }
    let mut wanted: Vec<_> = wanted
        .iter()
        .map(|line| (&line.product_id, line.for_person_id.as_ref(), line.quantity))
        .collect();
    let goods = lines.iter().map(|one| &one.line);
    for line in goods.filter(|line| line.gives != Fulfilment::SignUpFee) {
        let is_it = |(product, person, left): &(_, _, u32)| {
            *product == &line.product && *person == line.for_person.as_ref() && *left > 0
        };
        let Some(place) = wanted.iter().position(is_it) else {
            return false;
        };
        if let Some((_, _, left)) = wanted.get_mut(place) {
            *left = left.saturating_sub(line.quantity);
        }
    }
    wanted.iter().all(|(_, _, left)| *left == 0)
}

/// Whether money may still come from it, so that nobody should begin to pay in another way.
pub fn is_at_work(payment: &CardPaymentRow) -> bool {
    // In the payment box, the card is asked for the money right after the start.
    let was_sent = payment.here.is_some() && payment.state == PaymentState::Starting;
    payment.state.is_open() && (was_sent || !gives_up(payment.state))
}

/// Whether no money comes any more once we ask for that. A bank that is at work cannot be stopped,
/// and a lost answer is found out first.
fn gives_up(state: PaymentState) -> bool {
    matches!(
        state.next(PaymentEvent::CancelAsked),
        Ok(PaymentStep::To(_))
    )
}

/// Gives up an order that waits for a card.
pub fn leave(order: &Id<Order>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let waits = |order: OrderRow| order.state == OrderState::AwaitingPayment;
    if repos.orders().get(order)?.is_some_and(waits) {
        repos.payment_box().note_left(order, ask.now)?;
    }
    let payment = repos.card_payments().last_of(order)?;
    if payment
        .as_ref()
        .is_none_or(|payment| !payment.state.is_open())
    {
        return in_box::leave(order, repos);
    }
    // Nobody can stop the charge of a saved card by closing a form, nor what the desk does.
    let is_own = |payment: &CardPaymentRow| payment.card.is_none() && payment.reader.is_none();
    if let Some(payment) = payment.filter(is_own) {
        call_off(payment, repos, ask)?;
    }
    Ok(())
}

/// Asks for the end of a payment. If it can't be stopped now, its time is over later, and then the
/// same happens. Whether it can.
pub fn call_off(
    mut payment: CardPaymentRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, Stop> {
    let next = payment.state.next(PaymentEvent::CancelAsked);
    if let Ok(PaymentStep::To(state)) = next {
        payment.state = state;
        repos.card_payments().change(&payment)?;
        look_once(&payment, repos, ask)?;
    }
    Ok(next.is_ok())
}

/// The order is over, so the reader on the counter must not ask for a card for it any more.
pub fn off_the_reader(order: &Id<Order>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let last = repos.card_payments().last_of(order)?;
    let at_reader = last.filter(|row| row.reader.is_some() && row.state.is_open());
    if let Some(row) = at_reader {
        look_once(&row, repos, ask)?;
        call_off(row, repos, ask)?;
    }
    Ok(())
}

/// The place it is for, once what they want pays for it. Without lines, we say what is due.
fn kept(
    asked: &StartCheckout,
    wanted: &StartSale,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<(BookingRow, Place)>, Stop> {
    let Some(booking) = &asked.booking_id else {
        return Ok(None);
    };
    let place = kept_place(booking, repos, ask)?;
    if !wanted.lines.is_empty() {
        check_fits(&place, &wanted.lines, repos, ask)?;
    } else if place.1.studio.id != asked.studio_id {
        return Err(ProblemCode::DoesNotFit.into());
    } else if asked.code.is_some() {
        return Err(ProblemCode::DiscountNotForThis.into());
    }
    Ok(Some(place))
}

/// Adds the order, and ties it to the place.
fn order_of(
    asked: &StartCheckout,
    wanted: &StartSale,
    (place, seller): (Option<(BookingRow, Place)>, MerchantRow),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<OrderRow, Stop> {
    let (order, part) = match &place {
        Some((row, place)) if asked.lines.is_empty() => order_for(row, place, &seller, repos, ask)?,
        Some(_) | None => {
            let order = work_out(wanted, seller, SoldThrough::Web, repos, ask)?;
            (order, BookingPart::Whole)
        }
    };
    if let Some((row, _)) = &place {
        repos.bookings().tie(&row.id, &order.id, part)?;
    }
    Ok(order)
}

impl Command for StartCheckout {
    type Done = Checkout;
    const FACTS: Facts = Facts {
        name: "start_checkout",
        path: "/api/v1/checkout/start",
        title: "Start to buy",
        description: "Works out what the caller pays for visits, packs, memberships, courses, things and gift cards, less a discount code, and begins a payment by card. It holds for half an hour. A code that leaves nothing to pay works for one thing that is no membership, and that is bought at once. With `use_credit`, credit pays first. If it pays all, that is done at once too. If not, it is taken when the card has paid the rest. For a private session whose time is kept, send its `booking_id` and no lines: what is due, all of it or the deposit, is worked out here. Ask for the card form next. When it buys a membership, the page must say that the card is kept, and that all memberships the caller pays for there are charged to it from then on, also a bill that failed before.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            lines: vec![SaleLine {
                product_id: Id::example(1),
                quantity: 1,
                for_person_id: None,
                amount: None,
            }],
            code: None,
            use_credit: false,
            booking_id: None,
            site_data: BTreeMap::new(),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about_each(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Vec<About>, Stop> {
        let people = self.lines.iter().map(|line| line.for_person_id.as_ref());
        let mut all = vec![about::of_all(people, repos, ask)?];
        if let Some(booking_id) = &self.booking_id {
            all.push(about::of_booking(booking_id, repos)?);
        }
        Ok(all)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Checkout, Stop> {
        ask.check_may_pay_here()?;
        let (seller, live) = till_of(&self.studio_id, repos)?;
        let takes_cards = takes_cards(&seller.id, repos)?;
        repos.orders().drop_old(ask.now)?;
        let from = began_on(self, ask)?;
        let wanted = wanted(self, repos, ask)?;
        let place = kept(self, &wanted, repos, ask)?;
        if let Some((row, _)) = &place
            && let Some(open) = still_open((self, from.as_ref()), &row.id, &wanted, repos, ask)?
        {
            return shown(&open, repos, ask);
        }
        if repos.card_payments().begun_by(ask.person()?)? >= MOST_BEGUN {
            return Err(too_many(HOLDS));
        }
        let is_on_site = from.is_some();
        let mut order = order_of(self, &wanted, (place, seller), repos, ask)?;
        if let Some(from) = from {
            repos.sites().note_order(&order.id, &from)?;
        }
        let lines = repos.orders().lines(&order.id)?;
        let (credit, rest) = split(self, &order, &lines, (repos, ask))?;
        if rest == Cents::ZERO {
            check_people(&order, &lines, repos)?;
            let books = KeepsBooks::from(&live);
            complete(&mut order, &lines, &books, repos, ask)?;
            if credit > Cents::ZERO {
                take_one((Tender::Credit, credit), &order, &books, repos, ask)?;
            }
        } else if !takes_cards {
            return Err(ProblemCode::NoCards.into());
        } else {
            moves(&mut order, OrderEvent::PaymentStarted, repos)?;
            if is_on_site {
                repos.payment_box().open_box(&order.id, credit)?;
            } else {
                begin((&order, credit), 1, With::Form, repos, ask)?;
            }
        }
        shown(&order.id, repos, ask)
    }
}

/// What Stripe says now about the payment of the caller's order. `None` when there is nothing to
/// ask, or no answer: then what we knew before still stands.
pub async fn glimpse(
    accounts: &dyn PaymentAccounts,
    store: &dyn Store,
    id: &Id<Order>,
    ask: &Ask<'_>,
) -> Result<Option<Said>, Stop> {
    glimpse_of(accounts, store, ask, &|repos| mine(id, repos, ask)).await
}

pub type FindsOrder<'a> = &'a dyn Fn(&dyn Repos) -> Result<OrderRow, Stop>;

/// The same for an order that is found in this way.
pub async fn glimpse_of(
    accounts: &dyn PaymentAccounts,
    store: &dyn Store,
    ask: &Ask<'_>,
    order: FindsOrder<'_>,
) -> Result<Option<Said>, Stop> {
    let mut found = Err(DbFault::Unavailable.into());
    store.look(&mut |repos| {
        found = order(repos).and_then(|order| Ok(to_ask(&order, repos)?));
        Ok(())
    })?;
    let Some((payment, account, reader)) = found? else {
        return Ok(None);
    };
    let account = open(&account, &ask.secrets.root, accounts)?;
    let (Some(account), Some(known_as)) = (account, &payment.provider) else {
        return Ok(None);
    };
    let seen = match reader {
        Some(reader) => account.look_at(&reader, known_as).await,
        None => account.look(known_as).await,
    };
    // It may have been put on the reader since we looked.
    let is_old = |seen: &PaymentSeen| {
        seen.waits_for == Some(WaitsFor::Reader) && payment.state != PaymentState::NeedsClient
    };
    let seen = seen.ok().filter(|seen| !is_old(seen));
    Ok(seen.map(|seen| Said::Payment(Box::new(seen))))
}

type InAccount = (CardPaymentRow, AccountRow, Option<ProviderReader>);

fn to_ask(order: &OrderRow, repos: &dyn Repos) -> Result<Option<InAccount>, DbFault> {
    let payment = repos.card_payments().last_of(&order.id)?;
    let payment = payment.filter(|row| row.state.is_open());
    let Some((payment, account)) = payment.zip(account_of(&order.merchant, repos)?) else {
        return Ok(None);
    };
    let reader = reader_of(&payment, repos)?;
    Ok(Some((payment, account, reader)))
}

impl Query for GetCardForm {
    type Answer = CardForm;
    const FACTS: Facts = Facts {
        name: "get_card_form",
        path: "/api/v1/checkout/card-form",
        title: "The form to pay in",
        description: "What a page needs to show the card form of Stripe for an order of the caller. It comes from Stripe each time and is stored nowhere. For a membership the form also keeps the card, as `start_checkout` says.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    const RULED_BY: RuledBy = RuledBy::Own;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        of_buyer(
            &self.order_id,
            &[SoldThrough::Web, SoldThrough::Billing],
            repos,
        )
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CardForm, Stop> {
        let order = mine(&self.order_id, repos, ask)?;
        let payment = repos.card_payments().last_of(&order.id)?;
        let is_paid = order.paid_at.is_some();
        let state = match &payment {
            _ if is_paid => PaymentState::Succeeded,
            Some(payment) => payment.state,
            None => return Err(ProblemCode::NotFound.into()),
        };
        let account = account_of(&order.merchant, repos)?;
        let now = match &payment {
            Some(payment) if !is_paid => fill_in(payment, &order, repos, ask)?,
            Some(_) | None => FillIn::default(),
        };
        let at_desk = payment
            .as_ref()
            .is_some_and(|row| row.reader.is_some() && row.state.is_open());
        let pays_at = if at_desk { PaysAt::Desk } else { PaysAt::Here };
        let by_card = payment.as_ref().map_or(Cents::ZERO, |row| row.amount);
        Ok(CardForm {
            by_card,
            pays_at,
            is_bill: order.through == SoldThrough::Billing,
            state,
            failure: payment.filter(|_| !is_paid).and_then(|row| row.failure),
            public_key: account.map(|account| account.public.as_str().to_owned()),
            client_secret: now.secret,
            declined: now.declined,
            keeps_card: now.keeps_card,
            place: place_of(&order.id, repos)?,
            order: info(order, repos, ask.now)?,
            is_try_out: repos.try_out().is_one()?,
        })
    }
}

/// What a person who is about to pay needs.
#[derive(Default)]
struct FillIn {
    secret: Option<Token>,
    declined: bool,
    keeps_card: bool,
}

fn fill_in(
    payment: &CardPaymentRow,
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<FillIn, Stop> {
    let seen = match ask.outside {
        Some(Said::Payment(seen)) if settle::is_of(seen, payment) => Some(seen),
        Some(_) | None => None,
    };
    // Once we have given it up, nobody should fill it in any more.
    let is_open = payment.card.is_none()
        && payment.reader.is_none()
        && payment.here.is_none()
        && payment.state != PaymentState::Cancelling
        && payment.state.is_open();
    let lines = repos.orders().lines(&order.id)?;
    let secret = seen.and_then(|seen| seen.client_secret.clone());
    Ok(FillIn {
        secret: secret.filter(|_| is_open).map(Token),
        declined: seen.is_some_and(|seen| seen.decline.is_some()),
        keeps_card: settle::kept_for(payment, order, &lines).is_some(),
    })
}

impl Command for CheckCheckout {
    type Done = Checkout;
    const FACTS: Facts = Facts {
        name: "check_checkout",
        path: "/api/v1/checkout/check",
        title: "Ask what became of a payment",
        description: "Asks Stripe about the payment of an order of the caller. If it was paid, the caller has what they bought.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Own;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        of_buyer(
            &self.order_id,
            &[SoldThrough::Web, SoldThrough::Billing],
            repos,
        )
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Checkout, Stop> {
        let order = mine(&self.order_id, repos, ask)?;
        let payment = repos.card_payments().last_of(&order.id)?;
        if let (Some(payment), Some(Said::Payment(seen))) = (payment, ask.outside) {
            settle::hear(payment, seen, repos, ask)?;
        }
        shown(&order.id, repos, ask)
    }
}

impl Command for LeaveCheckout {
    type Done = Checkout;
    const FACTS: Facts = Facts {
        name: "leave_checkout",
        path: "/api/v1/checkout/leave",
        title: "Give up buying",
        description: "Gives up an order of the caller that is not paid. Its form takes no money any more. If it was paid just before, it stays paid.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Own;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        of_buyer(
            &self.order_id,
            &[SoldThrough::Web, SoldThrough::Billing],
            repos,
        )
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Checkout, Stop> {
        let order = mine(&self.order_id, repos, ask)?;
        leave(&order.id, repos, ask)?;
        shown(&order.id, repos, ask)
    }
}
