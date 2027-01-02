//! What people have a right to: taking a visit from a pass, and giving it back.

pub mod office;
pub mod worth;

use std::num::NonZeroU16;

use jiff::civil::Date;
use openmind_contract::bookings::{ListClientPasses, ListMyPasses, PassInfo, Passes};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Booking, Id, Person};
use openmind_core::money::Cents;
use openmind_core::pass::{PassSource, PassUse, UsesLeft, Window, end_after_cancelled_class};
use openmind_core::product::{ProductTerms, Validity};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::passes::{HeldUse, NamedPass, UseReason, UseRow};
use openmind_ports::repos::{DomainEvent, Repos};

use crate::about;
use crate::action::{Ask, CalledFrom, Facts, Query, RuledBy, Stop};
use crate::bills::came_back;
use crate::booking::Place;
use crate::family::on_behalf_of;
use crate::jobs::fault;
use worth::{bring_up_to_date, earliest_today, state_shown, visit_is_not_worth, visit_is_worth};

fn note(event: &DomainEvent, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    repos.events().add(event, ask.actor, ask.now)
}

/// How many visits a pass has and how long it is good for. `None`: it is sold in another way than
/// a visit or a pack.
pub fn right_of(terms: &ProductTerms) -> Option<(u32, Validity)> {
    match terms {
        ProductTerms::DropIn { valid } => Some((1, *valid)),
        ProductTerms::Pack { uses, valid } => Some((u32::from(uses.get()), *valid)),
        ProductTerms::Membership(_)
        | ProductTerms::Course { .. }
        | ProductTerms::GiftCard(_)
        | ProductTerms::Retail
        | ProductTerms::Fee
        | ProductTerms::Rental { .. } => None,
    }
}

/// A booking uses a pass.
pub fn take(
    used: &PassUse,
    booking: &Id<Booking>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let row = UseRow {
        id: ask.new_id()?,
        pass: used.pass.clone(),
        booking: Some(booking.clone()),
        uses: i64::from(used.uses.get()),
        value: used.value,
        reason: UseReason::Booking,
        by: ask.person().ok().cloned(),
    };
    repos.passes().add_use(&row, ask.now)?;
    let (pass, booking) = (row.pass, booking.clone());
    note(&DomainEvent::PassUsed { pass, booking }, repos, ask)?;
    // What was lost with a pass that is over is not lost if a visit of it is used after all.
    bring_up_to_date(&used.pass, repos, ask)
}

/// Gives back what a booking still has of a pass, also when it was earned already. `None` if it has nothing.
pub fn give_back(
    booking: &Id<Booking>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<HeldUse>, DbFault> {
    let Some(held) = repos.passes().used_by(booking)? else {
        return Ok(None);
    };
    not_earned(&held, booking, repos, ask)?;
    let row = UseRow {
        id: ask.new_id()?,
        pass: held.pass.clone(),
        booking: Some(booking.clone()),
        uses: i64::from(held.uses.get()).saturating_neg(),
        value: Cents::ZERO
            .minus(held.value)
            .map_err(|_| DbFault::TooLarge)?,
        reason: UseReason::Returned,
        by: ask.person().ok().cloned(),
    };
    repos.passes().add_use(&row, ask.now)?;
    let booking_of = booking.clone();
    let (pass, booking) = (row.pass, booking.clone());
    note(&DomainEvent::PassUseReturned { pass, booking }, repos, ask)?;
    // The pass may be over by now, and then the visit is lost with it.
    bring_up_to_date(&held.pass, repos, ask)?;
    came_back(&held.pass, &booking_of, repos, ask).map_err(fault)?;
    Ok(Some(held))
}

/// The visit took place, or is lost: what was paid for it is earned, once. Nothing from before the
/// studio went live is, because its books were kept elsewhere.
pub fn earned(
    booking: &Id<Booking>,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let Some(held) = repos.passes().used_by(booking)? else {
        return Ok(());
    };
    if !place.is_in_our_books() || !repos.passes().note_earned(&held.id, ask.now)? {
        return Ok(());
    }
    visit_is_worth(&held, place, repos, ask)?;
    let (pass, booking) = (held.pass, booking.clone());
    note(&DomainEvent::PassUseFinal { pass, booking }, repos, ask)
}

/// Takes that back, if it was earned.
fn not_earned(
    held: &HeldUse,
    booking: &Id<Booking>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    if !repos.passes().undo_earned(&held.id)? {
        return Ok(());
    }
    visit_is_not_worth(held, repos, ask)?;
    let (pass, booking) = (held.pass.clone(), booking.clone());
    note(&DomainEvent::PassUseUndone { pass, booking }, repos, ask)
}

/// The studio cancelled a session, so a pass that would end soon lasts a little longer.
pub fn extend(
    given_back: &HeldUse,
    window: Window,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let Some(extra_days) = NonZeroU16::new(place.rules.booking.extra_days) else {
        return Ok(());
    };
    let today = place.studio.time_zone.day(ask.now);
    let from = match window {
        Window::Fixed { from, .. } => Some(from),
        // Its first visit may still be to come, and an earlier one can be booked.
        Window::FromFirstUse { used, .. } => used.map(|used| used.first.min(today)),
    };
    let until = end_after_cancelled_class(window.until(), today, extra_days);
    let Some((from, until)) = from.zip(until) else {
        return Ok(());
    };
    let pass = given_back.pass.clone();
    repos.passes().set_days(&pass, from, until)?;
    bring_up_to_date(&pass, repos, ask)?;
    note(&DomainEvent::PassExtended { pass, until }, repos, ask)
}

pub fn told(pass: NamedPass, today: Date) -> PassInfo {
    PassInfo {
        state: state_shown(&pass.facts, today),
        of_membership: pass.facts.source == PassSource::Membership,
        followed: pass.followed,
        stopped: pass.facts.stopped,
        pass_id: pass.facts.id,
        name: pass.name,
        left: match pass.facts.left {
            UsesLeft::Unlimited => None,
            UsesLeft::Count(left) => Some(left),
        },
        granted: pass.granted,
        from: match pass.facts.window {
            Window::Fixed { from, .. } => Some(from).filter(|from| *from > today),
            Window::FromFirstUse { .. } => None,
        },
        until: pass.facts.window.until(),
    }
}

pub(crate) fn held_by(
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Passes, Stop> {
    let today = earliest_today(repos, ask.now)?;
    let passes = repos.passes().of(person)?;
    Ok(Passes {
        items: passes.into_iter().map(|pass| told(pass, today)).collect(),
    })
}

impl Query for ListMyPasses {
    type Answer = Passes;
    const FACTS: Facts = Facts {
        name: "list_my_passes",
        path: "/api/v1/me/passes",
        title: "My passes",
        description: "The passes of the person who asks, or of someone they look after, with the visits that are left.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::MySchedule),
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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Passes, Stop> {
        held_by(
            &on_behalf_of(self.person_id.as_ref(), repos, ask)?,
            repos,
            ask,
        )
    }
}

impl Query for ListClientPasses {
    type Answer = Passes;
    const FACTS: Facts = Facts {
        name: "list_client_passes",
        path: "/api/v1/people/passes",
        title: "The passes of a client",
        description: "The passes of one person, with the visits that are left.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleView)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Passes, Stop> {
        held_by(&self.person_id, repos, ask)
    }
}
