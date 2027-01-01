//! Someone joins a course, has a place in each of its sessions, and may leave it again.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::courses::LeaveCourse;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::booking::{
    AskedBy, BookingAsk, BookingEvent, BookingState, CancelledBy, Ended, IfFull, PayWish, Uses,
};
use openmind_core::course::{CannotJoin, RunFacts, RunState, pass_until};
use openmind_core::id::{CourseRun, Id, Pass, Person};
use openmind_core::measure::CLASS_BOOKED;
use openmind_core::money::Cents;
use openmind_core::order::Fulfilment;
use openmind_core::pass::{PassSource, PassState, UsesLeft, Window, Wish};
use openmind_core::product::ProductTerms;
use openmind_ports::database::DbFault;
use openmind_ports::repos::bookings::{BookingRow, BookingSource};
use openmind_ports::repos::courses::{EnrolmentRow, JoinedRow, RunRow};
use openmind_ports::repos::orders::{OrderLineRow, OrderRow, SoldLine, SoldThrough};
use openmind_ports::repos::passes::{NamedPass, NewPass, UseReason, UseRow};
use openmind_ports::repos::schedule::SessionRow;
use openmind_ports::repos::{DomainEvent, PassChange, Repos};

use super::{coming, places_of, run_in};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Stop};
use crate::booking::cancel::cancel;
use crate::booking::desk::{is_paid, used_for};
use crate::booking::{Guest, Place, book, end as end_booking, is_over, step, works_the_desk};
use crate::flags::counting::happened;
use crate::passes;
use crate::passes::worth::{bring_up_to_date, earliest_today};
use crate::plan::on_day;
use crate::sales::is_here;

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

/// The booking they have in one session, whatever pays for it.
fn booking(
    session: &SessionRow,
    person: &Id<Person>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<BookingRow>, DbFault> {
    let row = repos.bookings().live(&session.id, person)?;
    Ok(row.filter(|row| !is_over(row, now)))
}

fn has_place(
    session: &SessionRow,
    person: &Id<Person>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<bool, DbFault> {
    let row = booking(session, person, repos, now)?;
    Ok(row.is_some_and(|row| matches!(row.state, BookingState::Booked | BookingState::Attended)))
}

/// They have a place, or there is one for them after those who come first, and they have nothing else then.
fn check_one(
    session: &SessionRow,
    (person, ahead): (&Id<Person>, &[&Id<Person>]),
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<(), Stop> {
    if has_place(session, person, repos, now)? {
        return Ok(());
    }
    let bookings = repos.bookings();
    let day = session.slot.day;
    let mut wanted = 0_u32;
    for one in ahead {
        if !has_place(session, one, repos, now)? {
            wanted = wanted.saturating_add(1);
        }
    }
    let taken = bookings.filled(&session.id, person, now)?.taken;
    let taken = if session.staging.capacity > 0 {
        taken.in_person
    } else {
        taken.online
    };
    if taken.saturating_add(wanted) >= places_of(&session.staging) {
        return Err(on_day(ProblemCode::SessionFull, day).into());
    }
    let clash = bookings.clash(person, &session.slot, &session.id, now)?;
    if clash.is_some() {
        return Err(on_day(ProblemCode::BookedElsewhere, day).into());
    }
    Ok(())
}

/// Someone who wants to join.
#[derive(Clone, Copy, Debug)]
pub struct Joiner<'a> {
    pub run: &'a Id<CourseRun>,
    pub person: &'a Id<Person>,
    /// When the sale began. Whoever was in time then still is while they pay.
    pub asked_at: Timestamp,
    /// Those who join the same course with the same sale, and come first.
    pub ahead: &'a [&'a Id<Person>],
}

/// Whether someone can join, and the sessions they get.
pub fn check_join(
    joiner: &Joiner<'_>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Vec<SessionRow>, Stop> {
    let (run, person) = (joiner.run, joiner.person);
    let run = repos.courses().run(run)?.ok_or(ProblemCode::NotFound)?;
    if repos.courses().is_enrolled(&run.id, person)? {
        return Err(ProblemCode::AlreadyJoined.into());
    }
    let sessions = coming(&run.id, repos, ask.now)?;
    let enrolled = repos.courses().enrolled(&run.id)?;
    let facts = RunFacts {
        state: run.state,
        join_until: run.join_until,
        capacity: run.capacity,
        enrolled: enrolled.saturating_add(count(joiner.ahead.len())),
        coming: count(sessions.len()),
    };
    facts.can_join(joiner.asked_at).map_err(|why| match why {
        CannotJoin::NotOpen | CannotJoin::NothingLeft => ProblemCode::NotOpen,
        CannotJoin::TooLate => ProblemCode::BookingClosed,
        CannotJoin::Full => ProblemCode::SessionFull,
    })?;
    for session in &sessions {
        Place::of(session.clone(), repos)?.check_ours()?;
        check_one(session, (person, joiner.ahead), repos, ask.now)?;
    }
    Ok(sessions)
}

/// Nobody is in two courses at the same time.
fn check_apart(sessions: &[SessionRow], others: &[SessionRow]) -> Result<(), Stop> {
    let meets = |one: &SessionRow, other: &SessionRow| {
        one.slot.starts_at < other.slot.ends_at && other.slot.starts_at < one.slot.ends_at
    };
    let both = |one: &&SessionRow| others.iter().any(|other| meets(one, other));
    match sessions.iter().find(both) {
        Some(one) => Err(on_day(ProblemCode::BookedElsewhere, one.slot.day).into()),
        None => Ok(()),
    }
}

/// A course, and someone who is to join it.
pub type Wanted = (Id<CourseRun>, Id<Person>);

/// Whether all of them can join with one sale, which began then.
pub fn check_all(
    wanted: &[Wanted],
    asked_at: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let mut before: Vec<(&Wanted, Vec<SessionRow>)> = Vec::new();
    for one in wanted {
        let (run, person) = one;
        let ahead = before.iter().filter(|((other, _), _)| other == run);
        let ahead: Vec<_> = ahead.map(|((_, person), _)| person).collect();
        let joiner = Joiner {
            run,
            person,
            asked_at,
            ahead: &ahead,
        };
        let sessions = check_join(&joiner, repos, ask)?;
        for ((other, _), theirs) in before.iter().filter(|((_, who), _)| who == person) {
            if other == run {
                return Err(ProblemCode::AlreadyJoined.into());
            }
            check_apart(&sessions, theirs)?;
        }
        before.push((one, sessions));
    }
    Ok(())
}

/// Whether everyone in a paid order can still join what it is for.
pub fn check_order(
    order: &OrderRow,
    lines: &[SoldLine],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let mut wanted = Vec::new();
    let courses = lines.iter().map(|one| &one.line);
    for line in courses.filter(|line| line.gives == Fulfilment::Course) {
        let terms = repos.products().terms(&line.product)?;
        let run = terms.as_ref().and_then(run_of).cloned();
        wanted.extend(run.zip(line.for_person.clone()));
    }
    check_all(&wanted, order.created_at, repos, ask)
}

/// The run that a product sells.
pub fn run_of(terms: &ProductTerms) -> Option<&Id<CourseRun>> {
    match terms {
        ProductTerms::Course { run } => Some(run),
        ProductTerms::DropIn { .. }
        | ProductTerms::Pack { .. }
        | ProductTerms::Membership(_)
        | ProductTerms::GiftCard(_)
        | ProductTerms::Retail
        | ProductTerms::Fee
        | ProductTerms::Rental { .. } => None,
    }
}

/// They were marked as missing, and then the session was moved to a later time.
fn forgive(row: BookingRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let ended = Ended {
        event: BookingEvent::Forgiven,
        uses: Uses::GiveBack,
    };
    end_booking(row, ended, repos, ask)?;
    Ok(())
}

fn seat(
    session: SessionRow,
    guest: &Guest<'_>,
    pass: &Id<Pass>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let was_missing = booking(&session, guest.person, repos, ask.now)?;
    let was_missing = was_missing.filter(|row| row.state == BookingState::NoShow);
    let place = Place::of(session, repos)?;
    if let Some(row) = was_missing {
        forgive(row, repos, ask)?;
    }
    let wish = BookingAsk {
        by: AskedBy::Staff,
        mode: place.usual_mode(),
        pay: PayWish::Pass(Wish::This(pass.clone())),
        if_full: IfFull::Refuse,
    };
    book(&place, guest, &wish, repos, ask)?;
    Ok(())
}

/// What someone who joins still needs for one session.
struct Lack {
    session: SessionRow,
    /// The desk booked them before, and they have yet to pay for it.
    unpaid: Option<BookingRow>,
}

/// Without those they have a place in already and paid for.
fn lacks(
    sessions: Vec<SessionRow>,
    person: &Id<Person>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Vec<Lack>, Stop> {
    let mut lacks = Vec::with_capacity(sessions.len());
    for session in sessions {
        let has = booking(&session, person, repos, now)?;
        let has =
            has.filter(|row| matches!(row.state, BookingState::Booked | BookingState::Attended));
        let is_settled = match &has {
            Some(row) => is_paid(row, repos)?,
            None => false,
        };
        if !is_settled {
            lacks.push(Lack {
                session,
                unpaid: has,
            });
        }
    }
    Ok(lacks)
}

fn supply(
    lack: Lack,
    guest: &Guest<'_>,
    pass: &Id<Pass>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Some(row) = lack.unpaid else {
        return seat(lack.session, guest, pass, repos, ask);
    };
    let place = Place::of(lack.session, repos)?;
    let used = used_for(&row, &place, &Wish::This(pass.clone()), repos)?;
    let used = used.ok_or(ProblemCode::NoUsablePass)?;
    Ok(passes::take(&used, &row.id, repos, ask)?)
}

/// Someone who joins with this sale. On the web the buyer books, whoever hears first of the money.
fn joins_through<'a>(person: &'a Id<Person>, order: &'a OrderRow) -> Guest<'a> {
    match order.through {
        SoldThrough::Web | SoldThrough::Ios | SoldThrough::Android => Guest {
            person,
            source: BookingSource::Client,
            by: order.buyer.as_ref(),
        },
        SoldThrough::Desk | SoldThrough::Billing | SoldThrough::Import => Guest {
            person,
            source: BookingSource::Staff,
            by: None,
        },
    }
}

/// Gives what a paid line of a sale is for: a visit to each session that is left, and a place in
/// all of them. Whoever joins late pays what the sale said, spread over the sessions they get.
pub fn join(
    (line, value): (&OrderLineRow, Cents),
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let corrupt = DbFault::Corrupt {
        column: "fulfil_json",
    };
    let terms = repos.products().terms(&line.product)?;
    let run = terms.as_ref().and_then(run_of);
    let (run, person) = run.zip(line.for_person.as_ref()).ok_or(corrupt)?;
    let joiner = Joiner {
        run,
        person,
        asked_at: order.created_at,
        ahead: &[],
    };
    let sessions = check_join(&joiner, repos, ask)?;
    let last = sessions.last().ok_or(ProblemCode::NotOpen)?.slot.day;
    let lacks = lacks(sessions, person, repos, ask.now)?;
    let new = EnrolmentRow {
        id: ask.new_id()?,
        run: run.clone(),
        person: person.clone(),
        line: line.id.clone(),
    };
    repos.courses().enrol(&new, ask.now)?;
    let pass = NewPass {
        id: ask.new_id()?,
        person: person.clone(),
        product: line.product.clone(),
        merchant: order.merchant.clone(),
        source: PassSource::Order,
        source_id: Some(line.id.as_str().to_owned()),
        // Even with a place in all of them, what they paid is theirs until the pass is over.
        uses: Some(count(lacks.len()).max(1)),
        value,
        from: Some(earliest_today(repos, ask.now)?),
        until: Some(pass_until(last)),
    };
    repos.passes().add(&pass, ask.now)?;
    let guest = joins_through(person, order);
    for lack in lacks {
        supply(lack, &guest, &pass.id, repos, ask)?;
    }
    if guest.source == BookingSource::Client {
        happened(person, CLASS_BOOKED, None, repos, ask)?;
    }
    let event = DomainEvent::CourseJoined {
        person: new.person,
        course: new.run,
    };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

/// Makes the pass of a course last long enough after a session on this day.
fn lengthen(pass: &NamedPass, day: Date, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let needed = pass_until(day);
    if let Window::Fixed { from, until } = pass.facts.window
        && until.is_some_and(|until| until < needed)
    {
        repos.passes().set_days(&pass.facts.id, from, needed)?;
        bring_up_to_date(&pass.facts.id, repos, ask)?;
    }
    Ok(())
}

/// The same for everyone in the course.
pub fn lengthen_all(
    run: &Id<CourseRun>,
    day: Date,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let joined = repos.courses().joined(run)?.into_iter();
    for pass in joined
        .filter(|one| !one.has_left)
        .filter_map(|one| one.pass)
    {
        if let Some(pass) = repos.passes().get(&pass)? {
            lengthen(&pass, day, repos, ask)?;
        }
    }
    Ok(())
}

/// Makes the pass of a course good for one more session. A visit that was given back is used
/// first. What they paid is then spread over all that is left.
fn stretch(
    pass: &NamedPass,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let id = &pass.facts.id;
    lengthen(pass, session.slot.day, repos, ask)?;
    if pass.facts.left == UsesLeft::Count(0) {
        let line = UseRow {
            id: ask.new_id()?,
            pass: id.clone(),
            booking: None,
            uses: -1,
            value: Cents::ZERO,
            reason: UseReason::Adjustment,
            by: ask.person().ok().cloned(),
        };
        repos.passes().add_use(&line, ask.now)?;
        let (pass, what) = (id.clone(), PassChange::Visits);
        let event = DomainEvent::PassChanged { pass, what };
        repos.events().add(&event, ask.actor, ask.now)?;
    }
    bring_up_to_date(id, repos, ask)
}

/// The pass they joined with, if they can come at that time and it is not stopped.
fn pass_for(
    one: &JoinedRow,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<NamedPass>, Stop> {
    let can_come = match check_one(session, (&one.person, &[]), repos, ask.now) {
        Ok(()) => is_here(&one.person, repos)?,
        Err(Stop::Refused(_)) => false,
        Err(stop) => return Err(stop),
    };
    let pass = match one.pass.as_ref().filter(|_| can_come) {
        Some(pass) => repos.passes().get(pass)?,
        None => None,
    };
    Ok(pass.filter(|pass| match pass.facts.state {
        PassState::Active | PassState::Expired => !pass.facts.stopped,
        PassState::Paused | PassState::Void => false,
    }))
}

/// Books a new session for everyone in the course. Says how many have a place, and who has not.
pub fn seat_all(
    run: &RunRow,
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(u32, Vec<Id<Person>>), Stop> {
    let (mut booked, mut not_booked) = (0_u32, Vec::new());
    if run.state != RunState::Open {
        return Ok((booked, not_booked));
    }
    let joined = repos.courses().joined(&run.id)?.into_iter();
    for one in joined.filter(|one| !one.has_left) {
        let Some(pass) = pass_for(&one, session, repos, ask)? else {
            not_booked.push(one.person);
            continue;
        };
        stretch(&pass, session, repos, ask)?;
        let guest = Guest {
            person: &one.person,
            source: BookingSource::Staff,
            by: None,
        };
        seat(session.clone(), &guest, &pass.facts.id, repos, ask)?;
        booked = booked.saturating_add(1);
    }
    Ok((booked, not_booked))
}

/// They are no longer in the course. `false` if they were not in it.
pub fn end(
    run: &Id<CourseRun>,
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, DbFault> {
    let was_in = repos.courses().end_enrolment(run, person)?;
    if was_in {
        let event = DomainEvent::CourseLeft {
            person: person.clone(),
            course: run.clone(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
    }
    Ok(was_in)
}

/// The pass of a course ended for good, and with it their place in the course.
pub fn end_with_pass(pass: &Id<Pass>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let Some(named) = repos.passes().get(pass)? else {
        return Ok(());
    };
    let Some(run) = &named.facts.course else {
        return Ok(());
    };
    // They may have joined again since, with another pass.
    let mut joined = repos.courses().joined(run)?.into_iter();
    if joined.any(|one| !one.has_left && one.pass.as_ref() == Some(pass)) {
        end(run, &named.person, repos, ask)?;
    }
    Ok(())
}

impl Command for LeaveCourse {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "leave_course",
        path: "/api/v1/courses/leave",
        title: "Take someone out of a course",
        description: "Cancels the bookings of a client in every session of a course that has yet to begin, so that someone else can join. The visits go back to their pass. A refund is noted by itself, with `refund_order`.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            course_run_id: Id::example(1),
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        works_the_desk(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let run = run_in(&self.course_run_id, &self.studio_id, repos)?;
        if !end(&run.id, &self.person_id, repos, ask)? {
            return Err(ProblemCode::NotFound.into());
        }
        for session in coming(&run.id, repos, ask.now)? {
            let Some(row) = booking(&session, &self.person_id, repos, ask.now)? else {
                continue;
            };
            let place = Place::of(session, repos)?;
            place.check_ours()?;
            let row = match row.state {
                // They were checked in early, and do not come after all.
                BookingState::Attended => step(row, BookingEvent::CheckInUndone, None, repos, ask)?,
                BookingState::NoShow => {
                    forgive(row, repos, ask)?;
                    continue;
                }
                BookingState::Held
                | BookingState::Waitlisted
                | BookingState::Offered
                | BookingState::Booked
                | BookingState::Cancelled
                | BookingState::LateCancelled => row,
            };
            cancel(row, &place, CancelledBy::StaffForgiving, repos, ask)?;
        }
        Ok(Done {})
    }
}
