//! Buying on the web, with a card. The order and its payment are written first, and Stripe is asked
//! then. The person fills in the card in a form of Stripe, so we never see it.

pub mod balance;
pub mod follow;
pub mod give_back;
pub mod news;
pub mod settle;
pub mod unused;

use openmind_contract::checkout::{
    CardForm, CardPayment, CheckCheckout, Checkout, GetCardForm, LeaveCheckout, StartCheckout,
};
use openmind_contract::problem::ProblemCode;
use openmind_contract::sales::{SaleDiscount, SaleLine, StartSale};
use openmind_contract::sign_in::Token;
use openmind_core::access::Need;
use openmind_core::id::{Id, Order, PaymentMethod};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_core::order::{Fulfilment, OrderEvent};
use openmind_core::payment::{PaymentEvent, PaymentFailure, PaymentState, PaymentStep};
use openmind_ports::database::DbFault;
use openmind_ports::payments::PaymentAccounts;
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::orders::{OrderRow, SoldLine, SoldThrough};
use openmind_ports::repos::{Repos, Store};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Said, Stop};
use crate::card_accounts::{account_of, open};
use crate::family::on_behalf_of;
use crate::form::too_many;
use crate::sales::lists::info;
use crate::sales::{HOLDS, check_people, complete, moves, till_of, work_out};
use follow::{follow_from_now, look_once};

/// Orders that one person has begun to pay. More than that is not shopping.
const MOST_BEGUN: u32 = 5;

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

pub fn shown(id: &Id<Order>, repos: &dyn Repos) -> Result<Checkout, Stop> {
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
        order: info(order, repos)?,
        payment: payment.map(|row| CardPayment {
            payment_id: row.id,
            state: row.state,
            failure: row.failure,
            money_back,
        }),
    })
}

/// A new try to pay an order by card. It is followed until it is over.
pub fn begin(
    order: &OrderRow,
    attempt: u32,
    card: Option<Id<PaymentMethod>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<CardPaymentRow, Stop> {
    let extra = order.tax.plus(order.tip);
    let goods = extra.and_then(|extra| order.total.minus(extra));
    let row = CardPaymentRow {
        id: ask.new_id()?,
        order: order.id.clone(),
        merchant: order.merchant.clone(),
        amount: order.total,
        goods: goods.map_err(|_| DbFault::TooLarge)?,
        state: PaymentState::Starting,
        provider: None,
        attempt,
        card,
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
        discount: checkout
            .code
            .clone()
            .map(|code| SaleDiscount::Code { code }),
        tip: Cents::ZERO,
    })
}

/// A client alone gets one thing for nothing with a code, or it could empty the shop. A membership
/// needs a card for what comes later, and nobody is asked for one when there is nothing to pay.
fn check_free(lines: &[SoldLine]) -> Result<(), ProblemCode> {
    let is_one = matches!(lines, [one] if one.line.quantity == 1 && one.line.gives != Fulfilment::Membership);
    is_one.then_some(()).ok_or(ProblemCode::DiscountNotForThis)
}

impl Command for StartCheckout {
    type Done = Checkout;
    const FACTS: Facts = Facts {
        name: "start_checkout",
        path: "/api/v1/checkout/start",
        title: "Start to buy",
        description: "Works out what the caller pays for visits, packs, memberships, courses and things, less a discount code, and begins a payment by card. It holds for half an hour. A code that leaves nothing to pay works for one thing that is no membership, and that is bought at once. Ask for the card form next. When it buys a membership, the page must say that the card is kept, and that all memberships the caller pays for there are charged to it from then on, also a bill that failed before.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            lines: vec![SaleLine {
                product_id: Id::example(1),
                quantity: 1,
                for_person_id: None,
            }],
            code: None,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Checkout, Stop> {
        let (seller, live) = till_of(&self.studio_id, repos)?;
        let account = account_of(&seller.id, repos)?;
        if !account.is_some_and(|account| account.state.takes_cards()) {
            return Err(ProblemCode::NoCards.into());
        }
        if repos.card_payments().begun_by(ask.person()?)? >= MOST_BEGUN {
            return Err(too_many(HOLDS));
        }
        let wanted = wanted(self, repos, ask)?;
        let mut order = work_out(&wanted, seller, SoldThrough::Web, repos, ask)?;
        if order.total == Cents::ZERO {
            let lines = repos.orders().lines(&order.id)?;
            if self.code.is_some() {
                check_free(&lines)?;
            }
            check_people(&order, &lines, repos)?;
            let books = KeepsBooks::from(&live);
            complete(&mut order, &lines, &books, repos, ask)?;
        } else {
            moves(&mut order, OrderEvent::PaymentStarted, repos)?;
            begin(&order, 1, None, repos, ask)?;
        }
        shown(&order.id, repos)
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
    let mut found = Err(DbFault::Unavailable.into());
    store.look(&mut |repos| {
        found = mine(id, repos, ask).and_then(|order| Ok(to_ask(&order, repos)?));
        Ok(())
    })?;
    let Some((payment, account)) = found? else {
        return Ok(None);
    };
    let account = open(&account, &ask.secrets.root, accounts)?;
    let (Some(account), Some(known_as)) = (account, payment.provider) else {
        return Ok(None);
    };
    let seen = account.look(&known_as).await;
    Ok(seen.ok().map(|seen| Said::Payment(Box::new(seen))))
}

type InAccount = (
    CardPaymentRow,
    openmind_ports::repos::connections::AccountRow,
);

fn to_ask(order: &OrderRow, repos: &dyn Repos) -> Result<Option<InAccount>, DbFault> {
    let payment = repos.card_payments().last_of(&order.id)?;
    let payment = payment.filter(|row| row.state.is_open());
    Ok(payment.zip(account_of(&order.merchant, repos)?))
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

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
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
        Ok(CardForm {
            is_bill: order.through == SoldThrough::Billing,
            state,
            failure: payment.filter(|_| !is_paid).and_then(|row| row.failure),
            public_key: account.map(|account| account.public.as_str().to_owned()),
            client_secret: now.secret,
            declined: now.declined,
            keeps_card: now.keeps_card,
            order: info(order, repos)?,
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

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Checkout, Stop> {
        let order = mine(&self.order_id, repos, ask)?;
        let payment = repos.card_payments().last_of(&order.id)?;
        if let (Some(payment), Some(Said::Payment(seen))) = (payment, ask.outside) {
            settle::hear(payment, seen, repos, ask)?;
        }
        shown(&order.id, repos)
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

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Checkout, Stop> {
        let order = mine(&self.order_id, repos, ask)?;
        let payment = repos.card_payments().last_of(&order.id)?;
        // Nobody can stop the charge of a saved card by closing a form.
        if let Some(mut payment) = payment.filter(|payment| payment.card.is_none()) {
            // A bank that is at work cannot be stopped, and a lost answer is found out first. The
            // half hour is over later, and then the same happens.
            if let Ok(PaymentStep::To(state)) = payment.state.next(PaymentEvent::CancelAsked) {
                payment.state = state;
                repos.card_payments().change(&payment)?;
                look_once(&payment, repos, ask)?;
            }
        }
        shown(&order.id, repos)
    }
}
