//! A bill in the payment box of a website. It stays owed whatever happens there, so each time that
//! it is opened has an end of its own, and tries of its own.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::payment_box::Repeats;
use openmind_contract::problem::ProblemCode;
use openmind_core::books::SoldAs;
use openmind_core::box_ticket::ticket;
use openmind_core::id::{Id, Order};
use openmind_core::keys::same;
use openmind_core::membership::MembershipState;
use openmind_core::money::Cents;
use openmind_core::order::OrderState;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::orders::{OrderRow, SoldThrough};
use openmind_ports::repos::payment_box::BillBox;
use openmind_ports::repos::site_sessions::SitePlace;

use super::in_box::takes_another;
use super::{With, begin, call_off, is_at_work};
use crate::action::{Ask, Stop};
use crate::memberships::charge::{membership_of, number_after, waits_for_staff};
use crate::sales::HOLDS;
use crate::sales::billing::price_bill;

const SECOND: SignedDuration = SignedDuration::from_secs(1);

/// Until when the box takes a card, and how many payments there were before it was opened.
#[derive(Clone, Copy, Debug)]
pub struct Opening {
    pub ends_at: Timestamp,
    pub tries_before: u32,
}

impl Opening {
    /// Whether a payment was begun in this box since it was opened. A bill has others as well.
    pub fn has(self, row: &CardPaymentRow) -> bool {
        row.here.is_some() && row.attempt > self.tries_before
    }
}

/// Whether the box says what became of a payment. A bill is also charged to the saved card, or paid
/// on our own page. That is not for a website, and neither is what a browser could confirm of it.
pub fn is_told(row: &CardPaymentRow, opening: Option<Opening>) -> bool {
    row.here.is_some() && opening.is_none_or(|opening| opening.has(row))
}

/// An order that was begun on a website is over when its price no longer holds.
pub fn opening(order: &OrderRow, repos: &dyn Repos) -> Result<Option<Opening>, DbFault> {
    if order.through != SoldThrough::Billing {
        return Ok(order.expires_at.map(|ends_at| Opening {
            ends_at,
            tries_before: 0,
        }));
    }
    let bill = repos.payment_box().bill_box(&order.id)?;
    Ok(bill.map(|bill| Opening {
        ends_at: bill.ends_at,
        tries_before: bill.tries_before,
    }))
}

/// Whether no card can be tried in the box any more. An order of a website is given up with its last
/// payment. A bill is still owed then, so it is worked out here.
pub fn is_over(order: &OrderRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let opening = opening(order, repos)?.filter(|opening| opening.ends_at > ask.now);
    let Some(opening) = opening.filter(|_| order.state == OrderState::AwaitingPayment) else {
        return Ok(true);
    };
    if order.through != SoldThrough::Billing {
        return Ok(false);
    }
    // The saved card can be charged after the last try here, and that opens nothing again.
    let last = repos.card_payments().last_in_box(&order.id)?;
    let ended = last.filter(|row| opening.has(row) && !row.state.is_open());
    let has_ended = match ended {
        Some(row) => !takes_another(&row, order, repos, ask)?,
        None => false,
    };
    Ok(has_ended || repos.payment_box().was_left(&order.id)? || waits_for_staff(order, repos)?)
}

/// A bill can be opened again and again, and only the ticket of the last time is good.
pub fn check_ticket(
    order: &Id<Order>,
    text: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Some(bill) = repos.payment_box().bill_box(order)? else {
        return Ok(());
    };
    let newest = ticket(&ask.secrets.root, order, bill.ends_at);
    let is_it = same(newest.reveal().as_bytes(), text.as_bytes());
    Ok(is_it.then_some(()).ok_or(ProblemCode::NeedsSignIn)?)
}

/// Whether a card can be tried for this bill now.
pub fn check_open(order: &OrderRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    if order.through != SoldThrough::Billing {
        return Ok(());
    }
    if is_over(order, repos, ask)? {
        return Err(ProblemCode::WrongMoment.into());
    }
    Ok(())
}

/// The page of a website that asks, as the studio wrote it down.
pub fn place_that_asks(ask: &Ask<'_>) -> Option<SitePlace> {
    let page = ask.page?;
    let site = page.site.as_ref()?;
    let mut origins = site.origins.iter();
    let origin = origins.find(|own| own.as_str() == page.origin)?;
    Some(SitePlace {
        site: site.id.clone(),
        origin: origin.clone(),
    })
}

/// Opens the box on this page for a bill that is owed, or leaves it open as it is.
pub fn open(
    order: &OrderRow,
    (last, place): (Option<CardPaymentRow>, SitePlace),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let before = repos.payment_box().bill_box(&order.id)?;
    let is_here = before.as_ref().is_some_and(|before| before.place == place);
    if is_here && !is_over(order, repos, ask)? {
        return Ok(());
    }
    let tries_before = last.as_ref().map_or(0, |last| last.attempt);
    if let Some(open) = last.filter(|last| last.state.is_open()) {
        // A card is asked in a box that was left, or on another page. Two boxes could take the
        // money twice. The form on our own page has asked nobody yet, or it can't be called off.
        let is_late = before
            .as_ref()
            .is_some_and(|before| before.ends_at <= ask.now);
        if open.here.is_some() && is_late && !is_at_work(&open) {
            // The bank still waits for the person, in a box that no page is given any more. Once
            // that is called off, the next press opens a new one.
            call_off(open, repos, ask)?;
            return Err(Stop::RefusedAndNoted(ProblemCode::WrongMoment.into()));
        }
        if open.here.is_some() || !call_off(open, repos, ask)? {
            return Err(ProblemCode::WrongMoment.into());
        }
    }
    // A ticket is made of its last second, so another opening must not end in the same one.
    let ends_at = after(ask.now, HOLDS);
    let ends_at = before.map_or(ends_at, |before| ends_at.max(after(before.ends_at, SECOND)));
    let bill = BillBox {
        order: order.id.clone(),
        place,
        ends_at,
        tries_before,
    };
    Ok(repos.payment_box().open_bill(&bill, ask.now)?)
}

/// Pays it in the form on our own page. A box that was open for it on a website takes no more cards.
pub fn pay_on_our_page(
    order: &OrderRow,
    last: Option<CardPaymentRow>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    repos.payment_box().note_left(&order.id, ask.now)?;
    let next = number_after(last.as_ref());
    match last.filter(|last| last.state.is_open()) {
        Some(open) if open.here.is_some() => {
            if is_at_work(&open) {
                return Err(ProblemCode::WrongMoment.into());
            }
            // The bank still waits for the person in the box. Once that is called off, the next
            // press begins here.
            call_off(open, repos, ask)?;
            Err(Stop::RefusedAndNoted(ProblemCode::WrongMoment.into()))
        }
        Some(_) => Ok(()),
        None => {
            begin((order, Cents::ZERO), next, With::Form, repos, ask)?;
            Ok(())
        }
    }
}

/// What the membership of a bill costs again, and when. It is as they agreed to when they joined.
pub fn repeats(
    order: &OrderRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<Repeats>, DbFault> {
    let Some(row) = membership_of(order, repos)? else {
        return Ok(None);
    };
    let is_last = row.end_on.is_some_and(|end| end <= row.next_bill_on);
    let mut merchants = repos.books().merchants()?.into_iter();
    let merchant = merchants.find(|one| one.id == order.merchant);
    let Some(merchant) = merchant.filter(|_| !is_last && row.state != MembershipState::Ended)
    else {
        return Ok(None);
    };
    let sold = (&row.product, row.agreement.price, SoldAs::Memberships);
    Ok(Some(Repeats {
        price: price_bill(sold, &merchant, repos, now)?.total,
        every: row.agreement.terms.every,
        next_on: row.next_bill_on.max(merchant.zone.day(now)),
    }))
}
