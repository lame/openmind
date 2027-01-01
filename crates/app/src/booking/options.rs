//! Whether someone can book, and with what. It asks the same rule as the booking itself, so a
//! screen never promises what is then refused.

use jiff::civil::Date;
use openmind_contract::bookings::{BookingOptions, GetBookingOptions, Outlook, PassChoice};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::booking::policy::WaitlistRule;
use openmind_core::booking::{
    AskedBy, BookingAsk, BookingFacts, BookingPlan, BookingRefusal, BookingState, CanWait, IfFull,
    PayWish, PayWith, decide_booking,
};
use openmind_core::id::{Id, Pass, Person};
use openmind_core::pass::{UsesLeft, Wish};
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;

use super::paying::offers;
use super::{Place, current, facts, refused, waitlist, wish_of};
use crate::about;
use crate::action::{Ask, CalledFrom, Facts, Query, RuledBy, Stop};
use crate::family::on_behalf_of;
use crate::passes::told;
use crate::passes::worth::earliest_today;

struct Found {
    outlook: Outlook,
    pass: Option<Id<Pass>>,
    problem: Option<BookingRefusal>,
}

fn outlook(decided: Result<BookingPlan, BookingRefusal>, current: Option<BookingState>) -> Found {
    let only = |outlook| Found {
        outlook,
        pass: None,
        problem: None,
    };
    match decided {
        Ok(BookingPlan::Confirm {
            pay: PayWith::Pass(used),
        }) => Found {
            pass: Some(used.pass),
            ..only(Outlook::UsesPass)
        },
        Ok(BookingPlan::Confirm {
            pay: PayWith::AtDesk,
        }) => only(Outlook::PayAtDesk),
        Ok(BookingPlan::HoldForPayment { .. }) => only(Outlook::PayNow),
        Ok(BookingPlan::Already(_)) => only(Outlook::Booked),
        // Whoever waits already does not have to hear that it is full.
        Err(_) if current.is_some() => only(Outlook::Booked),
        Ok(BookingPlan::JoinWaitlist)
        | Err(BookingRefusal::Full {
            can_wait: CanWait::Yes,
        }) => only(Outlook::CanWait),
        Err(problem) => Found {
            problem: Some(problem),
            ..only(Outlook::NotPossible)
        },
    }
}

/// By the same facts as the booking, which know of a visit that a late cancel used up.
fn choices(
    facts: &BookingFacts,
    person: &Id<Person>,
    repos: &dyn Repos,
    today: Date,
) -> Result<Vec<PassChoice>, Stop> {
    let session = &facts.session;
    let problem = |id: &Id<Pass>| {
        let pass = facts.passes.iter().find(|pass| pass.id == *id)?;
        pass.use_for(&session.cover, session.uses).err()
    };
    let passes = repos.passes().of(person)?.into_iter();
    let passes = passes.filter(|pass| !pass.followed);
    let choices = passes.map(|pass| PassChoice {
        problem: problem(&pass.facts.id),
        pass: told(pass, today),
    });
    Ok(choices.collect())
}

fn is_without_limit(pass: Option<&Id<Pass>>, facts: &BookingFacts) -> bool {
    let mut passes = facts.passes.iter();
    passes.any(|one| Some(&one.id) == pass && one.left == UsesLeft::Unlimited)
}

/// Whether it helps to see what they can buy: to pay for the place, or to get a pass first.
fn needs_to_pay(
    (outlook, state, problem): (Outlook, Option<BookingState>, Option<ProblemCode>),
    place: &Place,
    repos: &dyn Repos,
) -> Result<bool, Stop> {
    if outlook == Outlook::PayNow || state == Some(BookingState::Held) {
        return Ok(true);
    }
    Ok(problem == Some(ProblemCode::NoUsablePass) && place.takes_cards(repos)?)
}

impl Query for GetBookingOptions {
    type Answer = BookingOptions;
    const FACTS: Facts = Facts {
        name: "get_booking_options",
        path: "/api/v1/bookings/options",
        title: "Can I book this?",
        description: "Whether the person who asks, or someone they look after, can book a place now, which pass would be used, and until when it can be cancelled for free.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::MySchedule),
    };

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            session_id: Id::example(1),
            person_id: None,
            attendance: None,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BookingOptions, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        let place = Place::for_clients(&self.session_id, repos)?;
        // As the booking would. A question keeps nothing of it.
        waitlist::fill(&place, repos, ask)?;
        let current = current(&place, &person, repos, ask.now)?;
        let facts = facts(&place, &person, current.as_ref(), repos, ask.now)?;
        let wish = BookingAsk {
            by: AskedBy::Client,
            mode: self.attendance.unwrap_or(place.usual_mode()),
            pay: wish_of(current.as_ref(), &PayWish::Pass(Wish::Best), repos)?,
            if_full: IfFull::Refuse,
        };
        let state = current.as_ref().map(|row| row.state);
        let mut found = outlook(decide_booking(&facts, &wish, ask.now), state);
        let mut problem = found.problem.as_ref().map(|why| refused(why).code);
        if found.outlook == Outlook::PayNow && !place.takes_cards(repos)? {
            found.outlook = Outlook::NotPossible;
            problem = Some(ProblemCode::NoUsablePass);
        }
        if place.live.is_none() && state.is_none() {
            (found.outlook, found.pass) = (Outlook::NotPossible, None);
            problem = Some(ProblemCode::NotLive);
        }
        if let (None, Err(why)) = (state, place.check_single(&person, repos)) {
            let Stop::Refused(why) = why else {
                return Err(why);
            };
            (found.outlook, found.pass) = (Outlook::NotPossible, None);
            problem = Some(why.code);
        }
        let now = (found.outlook, state, problem);
        let pays = needs_to_pay(now, &place, repos)?;
        let policy = &place.rules.booking;
        let has_no_limit = is_without_limit(found.pass.as_ref(), &facts);
        Ok(BookingOptions {
            outlook: found.outlook,
            state,
            booking_id: current.map(|row| row.id),
            problem,
            opens_at: match found.problem {
                Some(BookingRefusal::NotOpenYet { opens_at }) => Some(opens_at),
                Some(_) | None => None,
            },
            pass_id: found.pass,
            passes: choices(&facts, &person, repos, earliest_today(repos, ask.now)?)?,
            cancel_until: policy.cancel_until(place.session.slot.starts_at),
            late_cancel_costs_visit: policy.late_cancel_costs_visit(has_no_limit),
            waitlist_books: policy.waitlist == WaitlistRule::BookThem,
            offers: if pays {
                offers(&place, &person, repos, ask)?
            } else {
                Vec::new()
            },
        })
    }
}
