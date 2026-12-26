//! Fees for a late cancel or a missed visit. One waits until the visit is settled, so that the desk
//! can let it pass. Then it is a bill, and is charged to the card of who agreed to that.

use std::collections::BTreeMap;

use openmind_contract::bookings::{AgreedFees, FeeTerms, GetFeeTerms};
use openmind_contract::problem::ProblemCode;
use openmind_contract::products::ProductCopy;
use openmind_core::access::{Actor, ApiScope, Need};
use openmind_core::booking::policy::{FeeFor, FeeReason};
use openmind_core::booking::{BookingEvent, Ended, TO_SET_RIGHT, Uses};
use openmind_core::books::SoldAs;
use openmind_core::id::{Booking, Id, Merchant, Product};
use openmind_core::merchant::LiveMerchant;
use openmind_core::money::Cents;
use openmind_core::order::{Fulfilment, LineAsk, OrderAsk, TaxRate, price_order};
use openmind_core::pass::UsesLeft;
use openmind_core::product::{Digital, ProductTerms};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::fees::{AgreementRow, DueFeeRow};
use openmind_ports::repos::orders::{BookingPart, OrderRow};
use openmind_ports::repos::products::ProductRow;
use openmind_ports::repos::saved_cards::{Payer, SavedCardRow};
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::bills::{is_open_bill, let_go, merchant_of, note_sale, payer, seller_of};
use crate::booking::{Over, Place, end};
use crate::card_accounts::takes_cards;
use crate::checkout::{With, begin};
use crate::deposits::{deposit_of, has_money};
use crate::family::on_behalf_of;
use crate::plan::setting;
use crate::sales::billing::{Owed, order_of, tax_today};
use crate::sales::refund::all_back;
use crate::saved_cards::{in_use, shown};
use crate::telling::bills::plan;

/// The bank gets this long to answer before they hear of a bill.
const FOR_THE_BANK: jiff::SignedDuration = jiff::SignedDuration::from_hours(24);

fn reason_of(event: BookingEvent) -> Option<FeeReason> {
    match event {
        BookingEvent::CancelledLate => Some(FeeReason::LateCancel),
        BookingEvent::NotSeen => Some(FeeReason::NoShow),
        BookingEvent::PaidFor
        | BookingEvent::PlaceGiven
        | BookingEvent::PlaceOffered
        | BookingEvent::Accepted
        | BookingEvent::AcceptedToPay
        | BookingEvent::GivenUp
        | BookingEvent::RanOut
        | BookingEvent::CancelledInTime
        | BookingEvent::CheckedIn
        | BookingEvent::CheckInUndone
        | BookingEvent::Forgiven
        | BookingEvent::SessionCancelled => None,
    }
}

/// Whether a visit less costs them nothing.
fn has_no_limit(booking: &Id<Booking>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let Some(held) = repos.passes().used_by(booking)? else {
        return Ok(false);
    };
    let pass = repos.passes().get(&held.pass)?;
    Ok(pass.is_some_and(|pass| pass.facts.left == UsesLeft::Unlimited))
}

/// What this end of the booking costs besides the visit. For who owes or paid a deposit, that is all
/// they lose.
fn fee_for(
    ended: Ended,
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
) -> Result<Option<(FeeReason, Cents)>, DbFault> {
    let policy = &place.rules.booking;
    let fee = reason_of(ended.event).and_then(|reason| Some((reason, policy.fee(reason)?)));
    let Some(fee) = fee.filter(|_| place.is_in_our_books()) else {
        return Ok(None);
    };
    if deposit_of(&row.id, repos)?.is_some() {
        return Ok(None);
    }
    let pays = policy.fee_for == FeeFor::Everyone || has_no_limit(&row.id, repos)?;
    Ok(pays.then_some(fee))
}

/// What came of a booking that ended, whether the visit was lost with it, and the fee.
#[derive(Debug)]
pub struct Cost {
    pub over: Over,
    pub is_kept: bool,
    pub fee: Option<Cents>,
}

/// Ends a booking. Whoever has to pay a fee for that gets the visit back.
pub fn end_with_fee(
    row: BookingRow,
    ended: Ended,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Cost, Stop> {
    let fee = fee_for(ended, &row, place, repos)?;
    let uses = fee.map_or(ended.uses, |_| Uses::GiveBack);
    let booking = row.id.clone();
    let over = end(row, Ended { uses, ..ended }, repos, ask)?;
    if let Some((reason, amount)) = fee {
        let settled_at = after(place.session.slot.ends_at, TO_SET_RIGHT);
        repos.fees().owe(&DueFeeRow {
            booking,
            reason,
            amount,
            due_at: settled_at.max(ask.now),
        })?;
    }
    Ok(Cost {
        over,
        is_kept: uses == Uses::Keep,
        fee: fee.map(|(_, amount)| amount),
    })
}

fn orders(booking: &Id<Booking>, repos: &dyn Repos) -> Result<Vec<OrderRow>, DbFault> {
    let all = repos.orders().of_booking(booking)?.into_iter();
    let fees = all.filter(|(part, _)| *part == BookingPart::Fee);
    Ok(fees.map(|(_, order)| order).collect())
}

/// Whether they paid with a fee and not with the visit.
pub fn has_fee(booking: &Id<Booking>, repos: &dyn Repos) -> Result<bool, DbFault> {
    Ok(repos.fees().waits(booking)?.is_some() || !orders(booking, repos)?.is_empty())
}

/// The desk let it pass, they came after all, or they have the place again. What was paid goes back.
pub fn no_fee(booking: &Id<Booking>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    repos.fees().forget(booking)?;
    for order in orders(booking, repos)? {
        if is_open_bill(&order) {
            let_go(order, repos, ask)?;
        } else if has_money(&order) {
            all_back(&order, repos, ask)?;
        }
    }
    Ok(())
}

/// Keeps what the caller agreed to beside the button. A page of a website or an assistant could say
/// yes without them, so from there it does not count, and a fee is a bill.
pub fn agree(
    booking: &Id<Booking>,
    agreed: Option<&AgreedFees>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let is_theirs = matches!(ask.actor, Actor::Person { .. }) && !ask.is_from_elsewhere();
    let Some(agreed) = agreed.filter(|_| is_theirs) else {
        return Ok(());
    };
    let some = |fee: Option<Cents>| fee.filter(|fee| *fee > Cents::ZERO);
    Ok(repos.fees().agree(&AgreementRow {
        booking: booking.clone(),
        person: ask.person()?.clone(),
        late_cancel: some(agreed.late_cancel),
        no_show: some(agreed.no_show),
        at: ask.now,
    })?)
}

fn copy_of(reason: FeeReason) -> BTreeMap<String, ProductCopy> {
    let names = match reason {
        FeeReason::LateCancel => [
            ("en", "Fee for a late cancel"),
            ("es", "Cargo por cancelar tarde"),
        ],
        FeeReason::NoShow => [
            ("en", "Fee for a missed visit"),
            ("es", "Cargo por no venir"),
        ],
    };
    let copy = |(language, name): (&str, &str)| {
        let summary = String::new();
        let name = name.to_owned();
        (language.to_owned(), ProductCopy { name, summary })
    };
    names.into_iter().map(copy).collect()
}

/// What the fee is on a bill.
fn product_of(
    merchant: &Id<Merchant>,
    reason: FeeReason,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Product>, DbFault> {
    if let Some(product) = repos.fees().product(merchant, reason)? {
        return Ok(product);
    }
    let id: Id<Product> = ask.new_id()?;
    repos.products().add(&ProductRow {
        id: id.clone(),
        merchant: merchant.clone(),
        terms: ProductTerms::Fee,
        copy: copy_of(reason),
        digital: Digital::None,
        level: None,
        tax_rate: None,
        on_sale: false,
        coverage: Vec::new(),
        version: 1,
    })?;
    repos.fees().set_product(merchant, reason, &id)?;
    let product = id.clone();
    let event = DomainEvent::ProductChanged { product };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(id)
}

/// Makes the fees whose visits are settled. Whether there may be more.
pub fn make_due(most: u32, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, Stop> {
    let due = repos.fees().due(ask.now, most)?;
    for one in &due {
        repos.fees().forget(&one.booking)?;
        if orders(&one.booking, repos)?.is_empty() {
            make(one, repos, ask)?;
        }
    }
    Ok(due.len() >= usize::try_from(most).unwrap_or(usize::MAX))
}

fn make(due: &DueFeeRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let row = repos.bookings().get(&due.booking)?;
    let row = row.ok_or(ProblemCode::NotFound)?;
    let place = Place::read(&row.session, repos)?;
    let Some((seller, books)) = seller_of(&place, repos)? else {
        return Ok(());
    };
    let buyer = payer(&row.person, repos)?;
    let owed = Owed {
        studio: &place.studio.id,
        buyer: &buyer,
        for_person: &row.person,
        product: &product_of(&seller.id, due.reason, repos, ask)?,
        sold: SoldAs::Fee,
        gives: Fulfilment::Nothing,
        price: due.amount,
        pay_by: Some(place.studio.time_zone.day(ask.now)),
    };
    let (order, line) = order_of(&owed, &seller, repos, ask)?;
    repos.orders().add(&order, std::slice::from_ref(&line))?;
    repos.orders().tie(&order.id, &row.id, BookingPart::Fee)?;
    note_sale(&order, &books, repos, ask)?;
    let is_charged = charge(&order, due, &place, repos, ask)?;
    let tell_at = if is_charged {
        after(ask.now, FOR_THE_BANK)
    } else {
        ask.now
    };
    Ok(plan(&order, tell_at, &place, repos, ask)?)
}

fn card_of(
    person: &Id<openmind_core::id::Person>,
    place: (&Id<Merchant>, Option<&LiveMerchant>),
    repos: &dyn Repos,
) -> Result<Option<SavedCardRow>, DbFault> {
    let (merchant, live) = place;
    if live.is_none() || !takes_cards(merchant, repos)? {
        return Ok(None);
    }
    let payer = Payer {
        person: person.clone(),
        merchant: merchant.clone(),
    };
    in_use(&payer, repos)
}

/// Charges the saved card, if it is of who agreed, and to as much. It is tried once: if the bank
/// says no, the bill waits like any other.
fn charge(
    order: &OrderRow,
    due: &DueFeeRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, Stop> {
    let agreed = repos.fees().agreement(&due.booking)?;
    let agreed = agreed.filter(|yes| Some(&yes.person) == order.buyer.as_ref());
    let Some(agreed) = agreed else {
        return Ok(false);
    };
    let most = match due.reason {
        FeeReason::LateCancel => agreed.late_cancel,
        FeeReason::NoShow => agreed.no_show,
    };
    if most.is_none_or(|most| most < order.total) {
        return Ok(false);
    }
    let from = (&order.merchant, place.live.as_ref());
    let Some(card) = card_of(&agreed.person, from, repos)? else {
        return Ok(false);
    };
    begin((order, Cents::ZERO), 1, With::Saved(card.id), repos, ask)?;
    Ok(true)
}

/// The fee with its tax, as it will be on the bill.
fn with_tax(
    fee: Cents,
    reason: FeeReason,
    seller: &MerchantRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Cents, DbFault> {
    let tax = match repos.fees().product(&seller.id, reason)? {
        Some(product) => tax_today(&product, seller, repos, ask)?,
        None => TaxRate::NONE,
    };
    let priced = price_order(&OrderAsk {
        lines: vec![LineAsk {
            sold: SoldAs::Fee,
            unit: fee,
            quantity: std::num::NonZeroU32::MIN,
            tax,
        }],
        discount: None,
        tax: seller.tax_mode,
        tip: Cents::ZERO,
    });
    priced
        .map(|order| order.total)
        .map_err(|_| DbFault::TooLarge)
}

impl Query for GetFeeTerms {
    type Answer = FeeTerms;
    const FACTS: Facts = Facts {
        name: "get_fee_terms",
        path: "/api/v1/bookings/fees",
        title: "What a late cancel costs",
        description: "The fees of a studio for a late cancel and a missed visit, with their tax, and the card of the caller that they can be charged to if the caller agrees when booking.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::MySchedule),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: None,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FeeTerms, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        setting(&self.studio_id, repos, ask)?;
        let rules = repos.places().rules(&self.studio_id)?;
        let rules = rules.ok_or(ProblemCode::NotFound)?;
        let seller = merchant_of(&rules.merchant, repos)?;
        let told = |reason| {
            let fee = rules.booking.fee(reason);
            fee.map(|fee| with_tax(fee, reason, &seller, repos, ask))
                .transpose()
        };
        let live = LiveMerchant::check(seller.id.clone(), seller.zone.clone(), seller.state);
        let pays = !ask.is_from_elsewhere() && payer(&person, repos)? == *ask.person()?;
        let card = if pays {
            card_of(ask.person()?, (&seller.id, live.as_ref()), repos)?
        } else {
            None
        };
        Ok(FeeTerms {
            late_cancel: told(FeeReason::LateCancel)?,
            no_show: told(FeeReason::NoShow)?,
            fee_for: rules.booking.fee_for,
            currency: seller.currency.to_string(),
            card: card.map(shown),
        })
    }
}
