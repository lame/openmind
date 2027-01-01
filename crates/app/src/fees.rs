//! Fees for a late cancel or a missed visit. One waits until the visit is settled, so that the desk
//! can let it pass. Then it is a bill, and is charged to the card of who agreed to that.

use std::collections::BTreeMap;
use std::iter;

use openmind_contract::bookings::{
    AgreedFees, FeeTerms, GetFeeTerms, GetLateCost, LateCost, LateCostNow, LateFee, LateLoss,
    WaitingFee,
};
use openmind_contract::problem::ProblemCode;
use openmind_contract::products::ProductCopy;
use openmind_core::access::{Actor, ApiScope, Need};
use openmind_core::booking::policy::{BookingPolicy, FeeFor, FeeReason};
use openmind_core::booking::{BookingEvent, BookingState, CancelledBy, Ended, TO_SET_RIGHT, Uses};
use openmind_core::books::SoldAs;
use openmind_core::id::{Booking, Id, Merchant, Person, Product};
use openmind_core::merchant::LiveMerchant;
use openmind_core::money::Cents;
use openmind_core::order::{Fulfilment, LineAsk, OrderAsk, TaxRate, price_order};
use openmind_core::pass::UsesLeft;
use openmind_core::product::{Digital, ProductTerms};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::fees::{AgreementRow, DueFeeRow};
use openmind_ports::repos::orders::{BookingPart, OrderRow};
use openmind_ports::repos::products::ProductRow;
use openmind_ports::repos::saved_cards::{Payer, SavedCardRow};
use openmind_ports::repos::{DomainEvent, Repos};

use crate::about;
use crate::action::{Ask, CalledFrom, Facts, Query, RuledBy, Stop};
use crate::bills::{is_open_bill, let_go, merchant_of, note_sale, payer, seller_of};
use crate::booking::cancel::{cancel, found};
use crate::booking::{Over, Place, end, works_the_desk};
use crate::card_accounts::takes_cards;
use crate::checkout::{With, begin};
use crate::deposits::{deposit_of, has_money, own_order_of};
use crate::family::on_behalf_of;
use crate::lines::of_session;
use crate::plan::setting;
use crate::sales::billing::{Owed, order_of, tax_today};
use crate::sales::refund::all_back;
use crate::sales::shelf::is_here;
use crate::saved_cards::{in_use, shown};
use crate::telling::bills::plan;

/// Why the money goes back.
const NO_FEE: &str = "The fee was let go";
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
    if repos.passes().is_split_of_unlimited(&held.pass)? {
        return Ok(true);
    }
    let pass = repos.passes().get(&held.pass)?;
    Ok(pass.is_some_and(|pass| pass.facts.left == UsesLeft::Unlimited))
}

fn pays_a_fee(
    booking: &Id<Booking>,
    policy: &BookingPolicy,
    repos: &dyn Repos,
) -> Result<bool, DbFault> {
    let is_for_them = policy.fee_for == FeeFor::Everyone || has_no_limit(booking, repos)?;
    Ok(is_for_them && deposit_of(booking, repos)?.is_none())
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
    Ok(pays_a_fee(&row.id, policy, repos)?.then_some(fee))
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

/// What the desk can still let pass.
pub fn waiting(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
) -> Result<Option<WaitingFee>, Stop> {
    if !matches!(
        row.state,
        BookingState::LateCancelled | BookingState::NoShow
    ) {
        return Ok(None);
    }
    let Some(due) = repos.fees().waits(&row.id)? else {
        return Ok(None);
    };
    let seller = merchant_of(&place.rules.merchant, repos)?;
    Ok(Some(WaitingFee {
        amount: due.amount,
        currency: seller.currency.to_string(),
        due_at: due.due_at,
    }))
}

/// What a cancel costs now, by the rules of the studio. Nothing while it is free. It does cancel, so
/// only a question may ask, which keeps nothing of it. That way it can't say one thing and do another.
pub fn cancel_costs(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<LateCost>, Stop> {
    let over = cancel(row.clone(), place, CancelledBy::Staff, repos, ask)?;
    if over.state != BookingState::LateCancelled {
        return Ok(None);
    }
    let seller = merchant_of(&place.rules.merchant, repos)?;
    late_did_cost(&row.id, &seller, repos, ask).map(Some)
}

/// What a booking that was cancelled late did cost.
pub fn late_did_cost(
    booking: &Id<Booking>,
    seller: &MerchantRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<LateCost, Stop> {
    let costs_fee = |amount, due_at| LateCost {
        loss: LateLoss::Fee,
        fee: Some(LateFee {
            amount,
            currency: seller.currency.to_string(),
            due_at,
        }),
    };
    if let Some(due) = repos.fees().waits(booking)? {
        let amount = with_tax(due.amount, due.reason, seller, repos, ask)?;
        return Ok(costs_fee(amount, Some(due.due_at)));
    }
    let mut fees = orders(booking, repos)?.into_iter();
    if let Some(order) = fees.find(|order| is_open_bill(order) || has_money(order)) {
        return Ok(costs_fee(order.total, None));
    }
    let loss = what_is_held(booking, repos)?;
    Ok(LateCost { loss, fee: None })
}

/// What a booking has taken, and keeps if nothing gives it back.
fn what_is_held(booking: &Id<Booking>, repos: &dyn Repos) -> Result<LateLoss, DbFault> {
    Ok(match own_order_of(booking, repos)? {
        Some((BookingPart::Deposit, _)) => LateLoss::Deposit,
        Some(_) => LateLoss::Price,
        None if repos.passes().used_by(booking)?.is_some() => LateLoss::Visit,
        None => LateLoss::Nothing,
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
            all_back(&order, NO_FEE, repos, ask)?;
        }
    }
    Ok(())
}

fn is_here_themselves(ask: &Ask<'_>) -> bool {
    matches!(ask.actor, Actor::Person { .. }) && !ask.is_from_elsewhere()
}

/// Keeps what the caller agreed to beside the button. One without amounts is a no, and takes an
/// earlier yes back. A page of a website or an assistant could say
/// yes without them, so from there it does not count, and a fee is a bill.
pub fn agree(
    booking: &Id<Booking>,
    agreed: Option<&AgreedFees>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Some(agreed) = agreed.filter(|_| is_here_themselves(ask)) else {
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
        (
            language.to_owned(),
            ProductCopy {
                name: name.into(),
                summary: summary.into(),
            },
        )
    };
    names.into_iter().map(copy).collect()
}

/// What the fee is on a bill.
pub fn product_of(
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
        if waits_longer(one, repos, ask)? {
            continue;
        }
        repos.fees().forget(&one.booking)?;
        if orders(&one.booking, repos)?.is_empty() {
            make(one, repos, ask)?;
        }
    }
    Ok(due.len() >= usize::try_from(most).unwrap_or(usize::MAX))
}

/// The session has moved since, so there is still time to let it pass.
fn waits_longer(due: &DueFeeRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let row = repos.bookings().get(&due.booking)?;
    let session = row.map(|row| repos.schedule().session(&row.session));
    let session = session.transpose()?.flatten();
    let settled_at = session.map(|session| after(session.slot.ends_at, TO_SET_RIGHT));
    let Some(due_at) = settled_at.filter(|at| *at > ask.now) else {
        return Ok(false);
    };
    let later = DueFeeRow {
        due_at,
        ..due.clone()
    };
    repos.fees().owe(&later)?;
    Ok(true)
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
        pay_by: None,
    };
    let (mut order, line) = order_of(&owed, &seller, repos, ask)?;
    let card = card_for(&order, due, &place, repos)?;
    let tell_at = match card {
        Some(_) => after(ask.now, FOR_THE_BANK),
        None => ask.now,
    };
    order.pay_by = Some(place.studio.time_zone.day(tell_at));
    repos.orders().add(&order, std::slice::from_ref(&line))?;
    repos.orders().tie(&order.id, &row.id, BookingPart::Fee)?;
    note_sale(&order, &books, repos, ask)?;
    if let Some(card) = card {
        // Tried once: if the bank says no, the bill waits like any other.
        begin((&order, Cents::ZERO), 1, With::Saved(card.id), repos, ask)?;
    }
    Ok(plan(&order, tell_at, &place, repos, ask)?)
}

fn card_of(
    person: &Id<Person>,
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

/// The saved card that pays it by itself: of who agreed, to as much, and is still a client.
fn card_for(
    order: &OrderRow,
    due: &DueFeeRow,
    place: &Place,
    repos: &dyn Repos,
) -> Result<Option<SavedCardRow>, DbFault> {
    let agreed = repos.fees().agreement(&due.booking)?;
    let agreed = agreed.filter(|yes| Some(&yes.person) == order.buyer.as_ref());
    let Some(agreed) = agreed else {
        return Ok(None);
    };
    let most = match due.reason {
        FeeReason::LateCancel => agreed.late_cancel,
        FeeReason::NoShow => agreed.no_show,
    };
    if most.is_none_or(|most| most < order.total) || !is_here(&agreed.person, repos)? {
        return Ok(None);
    }
    card_of(
        &agreed.person,
        (&order.merchant, place.live.as_ref()),
        repos,
    )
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
        Some(product) => tax_today(&product, seller, repos, ask.now)?,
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

/// Whether a fee of this studio would count for this booking.
fn can_cost(
    booking: &Id<Booking>,
    person: &Id<Person>,
    (policy, seller): (&BookingPolicy, &MerchantRow),
    repos: &dyn Repos,
) -> Result<bool, Stop> {
    let row = repos.bookings().get(booking)?;
    let row = row.filter(|row| row.person == *person);
    let row = row.ok_or(ProblemCode::NotFound)?;
    let session = repos.schedule().session(&row.session)?;
    let session = session.ok_or(ProblemCode::NotFound)?;
    // What the old system still runs is settled there.
    let is_ours = !seller.lines.follows(of_session(&session, repos)?);
    Ok(is_ours && pays_a_fee(&row.id, policy, repos)?)
}

/// What a late cancel of a booking costs, if it is too late to cancel it for free.
fn late_of(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<LateCost>, Stop> {
    let is_late = row.state == BookingState::Booked && ask.now > place.cancel_until();
    if !is_late || place.check_ours().is_err() {
        return Ok(None);
    }
    cancel_costs(row, place, repos, ask)
}

impl Query for GetLateCost {
    type Answer = LateCostNow;
    const FACTS: Facts = Facts {
        name: "get_late_cost",
        path: "/api/v1/desk/late-cost",
        title: "What it costs a client to cancel now",
        description: "What a client loses or pays if this booking is cancelled, or changed to another class, now and by the studio's rules.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            booking_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        works_the_desk(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<LateCostNow, Stop> {
        let row = found(&self.booking_id, repos)?;
        let place = Place::in_studio(&row.session, &self.studio_id, repos)?;
        Ok(LateCostNow {
            late: late_of(&row, &place, repos, ask)?,
        })
    }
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

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: None,
            booking_id: None,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    /// The person, and the booking of theirs that would end.
    fn about_each(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Vec<About>, Stop> {
        let person = about::of_person(self.person_id.as_ref(), repos, ask)?;
        let booking = self.booking_id.as_ref();
        let booking = booking.map(|booking| about::of_booking(booking, repos));
        Ok(iter::once(person).chain(booking.transpose()?).collect())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FeeTerms, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        setting(&self.studio_id, repos, ask)?;
        let rules = repos.places().rules(&self.studio_id)?;
        let rules = rules.ok_or(ProblemCode::NotFound)?;
        let seller = merchant_of(&rules.merchant, repos)?;
        let is_free = match &self.booking_id {
            Some(booking) => !can_cost(booking, &person, (&rules.booking, &seller), repos)?,
            None => false,
        };
        let told = |reason| {
            if is_free {
                return Ok(None);
            }
            let fee = rules.booking.fee(reason);
            fee.map(|fee| with_tax(fee, reason, &seller, repos, ask))
                .transpose()
        };
        let live = LiveMerchant::check(seller.id.clone(), seller.zone.clone(), seller.state);
        let is_yours = payer(&person, repos)? == *ask.person()?;
        let card = if is_yours && is_here_themselves(ask) {
            card_of(ask.person()?, (&seller.id, live.as_ref()), repos)?
        } else {
            None
        };
        let late_cancel = told(FeeReason::LateCancel)?;
        let no_show = told(FeeReason::NoShow)?;
        // Last, because nothing is as it was after it.
        let late = match &self.booking_id {
            Some(booking) => {
                let row = found(booking, repos)?;
                let place = Place::read(&row.session, repos)?;
                late_of(&row, &place, repos, ask)?
            }
            None => None,
        };
        Ok(FeeTerms {
            late_cancel,
            no_show,
            fee_for: rules.booking.fee_for,
            currency: seller.currency.to_string(),
            card: card.map(shown),
            is_yours,
            late,
        })
    }
}
