//! Paying at the card reader on the counter. Staff send it the amount, so nobody types it twice, and
//! the sale is paid only when Stripe says so.

use openmind_contract::card_readers::{
    AtReader, CheckReader, DeskReader, DeskReaders, ListDeskReaders, PayAtReader, ReaderPayment,
    StopReader,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Permission};
use openmind_core::id::{CardReader, Id, Order};
use openmind_core::money::Cents;
use openmind_core::order::{OrderEvent, OrderState};
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::card_readers::CardReaderRow;
use openmind_ports::repos::orders::OrderRow;

use super::{check_no_card, check_people, moves, own, seller, sells_at, till_of};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, RuledBy, Said, Stop};
use crate::card_accounts::takes_cards;
use crate::checkout::{With, begin, call_off, settle};
use crate::courses::joining::check_order;
use crate::sales::lists::info;

impl Query for ListDeskReaders {
    type Answer = DeskReaders;
    const FACTS: Facts = Facts {
        name: "list_desk_readers",
        path: "/api/v1/desk/readers",
        title: "Card readers of a studio",
        description: "The card readers that stand in a studio, for who sells there.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sells_at(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<DeskReaders, Stop> {
        let (seller, _) = till_of(&self.studio_id, repos)?;
        let readers = if takes_cards(&seller.id, repos)? {
            repos.card_readers().of_merchant(&seller.id)?
        } else {
            Vec::new()
        };
        let here = readers
            .into_iter()
            .filter(|one| one.studio == self.studio_id);
        let items = here.map(|one| DeskReader {
            reader_id: one.id,
            name: one.name,
        });
        Ok(DeskReaders {
            items: items.collect(),
        })
    }
}

fn last_at_reader(id: &Id<Order>, repos: &dyn Repos) -> Result<Option<CardPaymentRow>, Stop> {
    let last = repos.card_payments().last_of(id)?;
    Ok(last.filter(|row| row.reader.is_some()))
}

fn shown(id: &Id<Order>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AtReader, Stop> {
    let order = repos.orders().get(id)?.ok_or(ProblemCode::NotFound)?;
    let payment = match last_at_reader(id, repos)? {
        Some(row) => Some(try_of(row, repos)?),
        None => None,
    };
    Ok(AtReader {
        order: info(order, repos, ask.now)?,
        payment,
    })
}

fn try_of(row: CardPaymentRow, repos: &dyn Repos) -> Result<ReaderPayment, Stop> {
    let reader = match &row.reader {
        Some(reader) => repos.card_readers().get(reader)?,
        None => None,
    };
    Ok(ReaderPayment {
        reader_name: reader.map(|reader| reader.name).unwrap_or_default(),
        is_open: row.state.is_open(),
        payment_id: row.id,
        state: row.state,
        failure: row.failure,
    })
}

/// The reader, if it stands where the sale is and is free.
fn free_reader(
    id: &Id<CardReader>,
    order: &OrderRow,
    repos: &dyn Repos,
) -> Result<CardReaderRow, Stop> {
    let reader = repos.card_readers().get(id)?.filter(|reader| {
        reader.removed_at.is_none()
            && reader.studio == order.studio
            && reader.merchant == order.merchant
    });
    let reader = reader.ok_or(ProblemCode::NotFound)?;
    if repos.card_readers().is_at_work(id)? {
        return Err(ProblemCode::ReaderAtWork.into());
    }
    Ok(reader)
}

/// Whether it can be paid now, and by a card.
fn check_can_be_paid(order: &OrderRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    seller(&order.merchant, repos)?;
    let is_open = matches!(order.state, OrderState::Open | OrderState::AwaitingPayment);
    let is_over = order.expires_at.is_some_and(|until| until <= ask.now);
    if !is_open || is_over || order.total == Cents::ZERO {
        return Err(ProblemCode::NotOpen.into());
    }
    check_no_card(order, repos)?;
    if !takes_cards(&order.merchant, repos)? {
        return Err(ProblemCode::NoCards.into());
    }
    let lines = repos.orders().lines(&order.id)?;
    check_people(order, &lines, repos)?;
    check_order(order, &lines, repos, ask)
}

impl Command for PayAtReader {
    type Done = AtReader;
    const FACTS: Facts = Facts {
        name: "pay_at_reader",
        path: "/api/v1/desk/reader/pay",
        title: "Take a card at the reader",
        description: "Sends the total of a sale or a bill to a card reader in its studio, and the client holds their card to it. The sale is paid once Stripe says so: ask with `check_reader`. If the reader is off or at work, or the card is refused, another try or another way to pay can follow.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
            reader_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::SalesCreate)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_order(&self.order_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AtReader, Stop> {
        let mut order = own(&self.order_id, repos, ask)?;
        check_can_be_paid(&order, repos, ask)?;
        let reader = free_reader(&self.reader_id, &order, repos)?;
        if order.state == OrderState::Open {
            moves(&mut order, OrderEvent::PaymentStarted, repos)?;
        }
        let last = repos.card_payments().last_of(&order.id)?;
        let attempt = last.map_or(1, |last| last.attempt.saturating_add(1));
        let with = With::Reader(reader.id);
        begin((&order, Cents::ZERO), attempt, with, repos, ask)?;
        shown(&order.id, repos, ask)
    }
}

impl Command for CheckReader {
    type Done = AtReader;
    const FACTS: Facts = Facts {
        name: "check_reader",
        path: "/api/v1/desk/reader/check",
        title: "Ask what became of a card at the reader",
        description: "Asks Stripe about the last try to pay a sale at a card reader. If it was paid, the client has what they bought.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AtReader, Stop> {
        let order = own(&self.order_id, repos, ask)?;
        let row = last_at_reader(&order.id, repos)?;
        if let (Some(row), Some(Said::Payment(seen))) = (row, ask.outside) {
            settle::hear(row, seen, repos, ask)?;
        }
        shown(&order.id, repos, ask)
    }
}

impl Command for StopReader {
    type Done = AtReader;
    const FACTS: Facts = Facts {
        name: "stop_reader",
        path: "/api/v1/desk/reader/stop",
        title: "Call off a card at the reader",
        description: "The reader stops asking for a card for this sale. If the card was taken just before, the sale is paid. Otherwise it can be paid in another way.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AtReader, Stop> {
        let order = own(&self.order_id, repos, ask)?;
        let row = last_at_reader(&order.id, repos)?;
        if let Some(row) = row.filter(|row| row.state.is_open())
            && !call_off(row, repos, ask)?
        {
            // The bank is at work on the card, or an answer was lost.
            return Err(ProblemCode::WrongMoment.into());
        }
        shown(&order.id, repos, ask)
    }
}
