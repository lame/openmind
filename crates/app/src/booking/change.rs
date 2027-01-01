//! Takes a booked class to another one. It is a cancel and a booking in one transaction, by the
//! rules of both: if the new class can't be booked, nothing is cancelled.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use openmind_contract::bookings::{
    ChangeClass, ChangeClassForClient, ClassChanged, ClassToChangeTo, ClassesToChangeTo,
    ListClassesToChangeTo,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::booking::{
    AskedBy, Attendance, BookingAsk, BookingFacts, BookingPlan, BookingState, CancelledBy, IfFull,
    PayWish, PayWith, Places, decide_booking,
};
use openmind_core::id::{Booking, Id, Pass, Person, Service, Session};
use openmind_core::pass::{Wish, choose};
use openmind_core::schedule::SessionState;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::{BookingRow, BookingSource, Filled};
use openmind_ports::repos::schedule::SessionRow;

use super::cancel::{cancel, found};
use super::desk::is_paid;
use super::lists::MOST_COMING;
use super::{
    Booker, Guest, Place, Sellers, book, current, facts, facts_for, is_over, waitlist,
    works_the_desk,
};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, RuledBy, Stop};
use crate::family::on_behalf_of;
use crate::fees::{agree, cancel_costs};
use crate::instructors::shown_instructors;
use crate::plan::when;
use crate::schedule::days;

/// Each class is looked at by itself.
const MOST_DAYS: i32 = 14;

/// They have a place there, or had one. Whoever waits, or has one kept until they pay, has none yet.
pub(super) fn has_place(state: BookingState) -> bool {
    matches!(
        state,
        BookingState::Booked | BookingState::Attended | BookingState::NoShow
    )
}

/// A class that someone has a place in, and the pass that paid for it. Without one, they pay at the
/// desk.
struct Before {
    row: BookingRow,
    place: Place,
    pass: Option<Id<Pass>>,
}

impl Before {
    fn read(row: BookingRow, repos: &dyn Repos) -> Result<Self, Stop> {
        let place = Place::read(&row.session, repos)?;
        place.check_ours()?;
        if row.state != BookingState::Booked || place.option.is_some() {
            return Err(ProblemCode::NotOpen.into());
        }
        let pass = repos.passes().used_by(&row.id)?.map(|held| held.pass);
        if pass.is_none() && is_paid(&row, repos)? {
            // Something else paid for this class alone.
            return Err(ProblemCode::NotOpen.into());
        }
        Ok(Self { row, place, pass })
    }

    /// It came with an import and nothing here paid for it, so it may have been paid in the old system.
    fn is_from_before(&self) -> bool {
        self.row.source == BookingSource::Import && self.pass.is_none()
    }

    /// How the other class is booked once this one is given up: paid in the same way. The same pass
    /// comes first. If it is of no use there, as that of last month is, another of theirs pays.
    fn wish(
        &self,
        facts: &BookingFacts,
        (by, mode): (AskedBy, Attendance),
    ) -> Result<BookingAsk, ProblemCode> {
        let session = &facts.session;
        let pay = match &self.pass {
            None if self.is_from_before() => PayWish::AtDesk,
            None => PayWish::PassOrDesk,
            Some(pass) => {
                let paid_by =
                    |wish: &Wish| choose(&facts.passes, &session.cover, session.uses, wish).ok();
                let used = paid_by(&Wish::This(pass.clone())).or_else(|| paid_by(&Wish::Best));
                let used = used.ok_or(ProblemCode::NoUsablePass)?;
                PayWish::Pass(Wish::This(used.pass))
            }
        };
        Ok(BookingAsk {
            by,
            mode,
            pay,
            if_full: IfFull::Refuse,
        })
    }
}

/// Gives the one up and takes the other. A refusal undoes both.
fn change(
    before: &Before,
    to: &Place,
    (by, source, mode): (CancelledBy, BookingSource, Attendance),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<ClassChanged, Stop> {
    let Before { row, place, .. } = before;
    if to.session.id == row.session || to.option.is_some() {
        return Err(ProblemCode::DoesNotFit.into());
    }
    // First, so that the visit and the time are theirs again.
    let cancelled = cancel(row.clone(), place, by, repos, ask)?;
    let asked_by = match by {
        CancelledBy::Client => AskedBy::Client,
        CancelledBy::Staff | CancelledBy::StaffForgiving => AskedBy::Staff,
    };
    let now = current(to, &row.person, repos, ask.now)?;
    if now.as_ref().is_some_and(|row| has_place(row.state)) {
        return Err(ProblemCode::BookedElsewhere.into());
    }
    let facts = facts(to, &row.person, now.as_ref(), repos, ask.now)?;
    let wish = before.wish(&facts, (asked_by, mode))?;
    let guest = Guest {
        person: &row.person,
        source: if before.is_from_before() {
            BookingSource::Import
        } else {
            source
        },
        by: None,
    };
    let booked = book(to, &guest, &wish, repos, ask)?;
    if booked.state != BookingState::Booked {
        // A place that is only kept is not one to give another up for.
        return Err(ProblemCode::NoUsablePass.into());
    }
    Ok(ClassChanged {
        booking_id: booked.id,
        before: cancelled,
    })
}

/// The booking of the caller, or of someone they look after, in a studio that is live. Whoever joined
/// a course has a place in each of its classes, and gives up none for another class.
fn own(booking: &Id<Booking>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Before, Stop> {
    let row = found(booking, repos)?;
    on_behalf_of(Some(&row.person), repos, ask)?;
    let before = Before::read(row, repos)?;
    if before.place.live.is_none() {
        return Err(ProblemCode::NotLive.into());
    }
    if let Some(run) = &before.place.course
        && repos.courses().is_enrolled(&run.id, &before.row.person)?
    {
        return Err(ProblemCode::NotOpen.into());
    }
    Ok(before)
}

impl Command for ChangeClass {
    type Done = ClassChanged;
    const FACTS: Facts = Facts {
        name: "change_class",
        path: "/api/v1/bookings/change",
        title: "Change to another class",
        description: "Changes a booked class of the person who asks, or of someone they look after, to another class of the same studio. Either both happen or neither. It costs nothing until the last moment to cancel for free, and then what a late cancel costs. `list_classes_to_change_to` says which classes fit, and what it costs.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::BookForMe),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            booking_id: Id::example(1),
            session_id: Id::example(2),
            attendance: None,
            agrees_to_fees: None,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_booking(&self.booking_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ClassChanged, Stop> {
        let before = own(&self.booking_id, repos, ask)?;
        let to = Place::for_clients(&self.session_id, repos)?;
        if to.studio.id != before.place.studio.id {
            // Its rules are others, such as whether anyone can pay at the desk.
            return Err(ProblemCode::DoesNotFit.into());
        }
        if to.live.is_none() {
            // A studio can move one line of its business after the other.
            return Err(ProblemCode::NotLive.into());
        }
        to.check_single(&before.row.person, repos)?;
        let mode = self.attendance.unwrap_or(before.row.mode);
        let how = (CancelledBy::Client, BookingSource::Client, mode);
        let changed = change(&before, &to, how, repos, ask)?;
        let agreed = self.agrees_to_fees.as_ref();
        agree(&changed.booking_id, agreed, repos, ask)?;
        Ok(changed)
    }
}

impl Command for ChangeClassForClient {
    type Done = ClassChanged;
    const FACTS: Facts = Facts {
        name: "change_class_for_client",
        path: "/api/v1/desk/change",
        title: "Change the class of a client",
        description: "Changes a booked class of a client to another class of this studio, by the studio's rules or without any cost to them. Either both happen or neither.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            booking_id: Id::example(1),
            session_id: Id::example(2),
            attendance: None,
            forgive: false,
        }
    }

    fn needs(&self) -> Need {
        works_the_desk(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ClassChanged, Stop> {
        let row = found(&self.booking_id, repos)?;
        Place::in_studio(&row.session, &self.studio_id, repos)?;
        let before = Before::read(row, repos)?;
        let to = Place::in_studio(&self.session_id, &self.studio_id, repos)?;
        to.check_ours()?;
        let by = if self.forgive {
            CancelledBy::StaffForgiving
        } else {
            CancelledBy::Staff
        };
        let usual = || {
            let places = to.facts().places;
            let is_held_so = match before.row.mode {
                Attendance::InPerson => places.in_person > 0,
                Attendance::Online => places.online > 0,
            };
            if is_held_so {
                before.row.mode
            } else {
                to.usual_mode()
            }
        };
        let mode = self.attendance.unwrap_or_else(usual);
        let how = (by, BookingSource::Staff, mode);
        change(&before, &to, how, repos, ask)
    }
}

/// As `current` finds it.
fn is_live(row: &BookingRow, now: Timestamp) -> bool {
    let is_ended = matches!(
        row.state,
        BookingState::Cancelled | BookingState::LateCancelled
    );
    !is_ended && !is_over(row, now)
}

/// What the list of classes is made with.
struct Look<'a> {
    before: &'a Before,
    planned: BTreeSet<Id<Service>>,
    shown: BTreeSet<Id<Person>>,
    sellers: Sellers,
    /// With what the class before gave back.
    booker: Booker,
    filled: BTreeMap<Id<Session>, Filled>,
    /// Their other bookings that are live, by the session.
    own: BTreeMap<Id<Session>, BookingRow>,
    repos: &'a dyn Repos,
    ask: &'a Ask<'a>,
}

impl Look<'_> {
    /// Without reading more than the class itself.
    fn may_fit(&self, session: &SessionRow) -> bool {
        session.id != self.before.row.session
            && session.private.is_none()
            && session.state == SessionState::Open
            && session.slot.starts_at > self.ask.now
            && self.planned.contains(&session.service)
            && !self.is_taken(session)
    }

    /// They have a place there, or nobody can have one.
    fn is_taken(&self, session: &SessionRow) -> bool {
        if let Some(own) = self.own.get(&session.id) {
            return has_place(own.state);
        }
        let places = Places {
            in_person: session.staging.capacity,
            online: session.staging.online_capacity,
        };
        let left = places.minus(self.filled_of(&session.id).taken);
        left.in_person == 0 && left.online == 0
    }

    fn filled_of(&self, session: &Id<Session>) -> Filled {
        self.filled.get(session).copied().unwrap_or_default()
    }

    /// Asked as the change itself does, once the class before is given up.
    fn tell(&self, session: SessionRow) -> Result<Option<ClassToChangeTo>, Stop> {
        let (repos, ask) = (self.repos, self.ask);
        let to = self.before.place.beside(session, &self.sellers, repos)?;
        if to.live.is_none() {
            return Ok(None);
        }
        if let Err(why) = to.check_single(&self.booker.id, repos) {
            return none_if_refused(why);
        }
        if self.filled_of(&to.session.id).waiting > 0 {
            waitlist::fill(&to, repos, ask)?;
        }
        let own = self.own.get(&to.session.id);
        let facts = facts_for(&to, &self.booker, own, repos, ask.now)?;
        let usual = self.before.row.mode;
        let other = match usual {
            Attendance::InPerson => Attendance::Online,
            Attendance::Online => Attendance::InPerson,
        };
        let found = [usual, other].into_iter().find_map(|mode| {
            let wish = self.before.wish(&facts, (AskedBy::Client, mode)).ok()?;
            match decide_booking(&facts, &wish, ask.now) {
                Ok(BookingPlan::Confirm { pay }) => Some((mode, pay)),
                Ok(_) | Err(_) => None,
            }
        });
        let Some((attendance, pay)) = found else {
            return Ok(None);
        };
        let cancel_until = to.cancel_until();
        let session = to.session;
        let instructor = session.staging.instructor;
        Ok(Some(ClassToChangeTo {
            session_id: session.id,
            service_id: session.service,
            when: when(&session.slot),
            instructor_id: instructor.filter(|person| self.shown.contains(person)),
            attendance,
            pass_id: match pay {
                PayWith::Pass(used) => Some(used.pass),
                PayWith::AtDesk => None,
            },
            cancel_until,
        }))
    }
}

fn none_if_refused(why: Stop) -> Result<Option<ClassToChangeTo>, Stop> {
    match why {
        Stop::Refused(_) | Stop::RefusedAndNoted(_) => Ok(None),
        Stop::Db(fault) => Err(fault.into()),
    }
}

impl Query for ListClassesToChangeTo {
    type Answer = ClassesToChangeTo;
    const FACTS: Facts = Facts {
        name: "list_classes_to_change_to",
        path: "/api/v1/bookings/change-to",
        title: "Classes to change to",
        description: "The classes between two days to which a booked class can be changed now, and what the change costs. Each has a place, and is paid as the one before. At most 14 days at once.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::MySchedule),
    };

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            booking_id: Id::example(1),
            from: "2027-01-04".into(),
            to: "2027-01-10".into(),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_booking(&self.booking_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ClassesToChangeTo, Stop> {
        let (from, to) = days(&self.from, &self.to, MOST_DAYS)?;
        let before = own(&self.booking_id, repos, ask)?;
        let Before { row, place, .. } = &before;
        let free_until = place.cancel_until();
        if ask.now >= place.session.slot.starts_at {
            return Err(ProblemCode::BookingClosed.into());
        }
        // A question keeps nothing of it, and what comes next is as if that place were given up.
        let late = cancel_costs(row, place, repos, ask)?;
        let services = repos.services().all()?.into_iter();
        let look = Look {
            before: &before,
            planned: services
                .filter(|service| service.kind.is_planned())
                .map(|service| service.id)
                .collect(),
            shown: shown_instructors(repos)?,
            sellers: Sellers::read(repos)?,
            booker: Booker::read(&row.person, repos)?,
            filled: repos
                .bookings()
                .filled_between(&place.studio.id, (from, to), ask.now)?,
            own: repos
                .bookings()
                .coming(&row.person, ask.now, MOST_COMING)?
                .into_iter()
                .map(|visit| visit.booking)
                .filter(|own| is_live(own, ask.now))
                .map(|own| (own.session.clone(), own))
                .collect(),
            repos,
            ask,
        };
        let studio = &place.studio;
        let rows = repos.schedule().sessions(&studio.id, from, to)?.into_iter();
        let items = rows
            .filter(|row| look.may_fit(row))
            .filter_map(|row| look.tell(row).transpose());
        Ok(ClassesToChangeTo {
            time_zone: studio.time_zone.name().to_owned(),
            free_until,
            late,
            items: items.collect::<Result<_, Stop>>()?,
        })
    }
}
