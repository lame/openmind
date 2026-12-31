//! Practice: from the second reading on, our rules answer what the old system answered since the
//! one before. Both answers are kept, and a person sees where they differ. Nobody is told anything,
//! and nothing else is kept of it.

use jiff::{SignedDuration, Timestamp};
use openmind_core::booking::{
    AskedBy, Attendance, BookingAsk, BookingState, CancelledBy, IfFull, PayWish, Places,
    decide_booking, decide_cancel,
};
use openmind_core::business::Business;
use openmind_core::id::{Booking, Id, Pass, Person};
use openmind_core::import::columns::Field;
use openmind_core::import::notice::{GivenUp, given_up};
use openmind_core::import::plan::{ImportState, Step};
use openmind_core::import::record::{OutsideBooking, OutsideMembership, Record};
use openmind_core::import::{ImportPart, Verdict};
use openmind_core::pass::{Window, Wish};
use openmind_core::practice::{
    PaidWith, PracticeAnswer, PracticeQuestion, differs, next_bill, of_booking, of_cancel,
};
use openmind_ports::database::DbFault;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::imports::{Outside, StagedRow};
use openmind_ports::repos::old_notices::OldBooking;
use openmind_ports::repos::passes::NamedPass;
use openmind_ports::repos::practice::{Answers, PracticeKey, PracticeRow};

use super::check;
use super::round::{Not, Round, not_there, ours};
use super::settle::{may_have_paid, named_pass};
use crate::booking::{Place, facts_there};
use crate::jobs::fault;
use crate::lines;

const ANSWERED_AT_ONCE: u32 = 20;

fn answers(theirs: PracticeAnswer, ours: PracticeAnswer) -> Answers {
    let differs = differs(&theirs, &ours);
    Answers {
        theirs,
        ours,
        differs,
    }
}

fn is_booking(part: ImportPart) -> bool {
    matches!(part, ImportPart::Bookings | ImportPart::Appointments)
}

/// What a row asks before it is brought over, while what it changes is still as it was.
pub(super) fn before(row: &StagedRow, round: &Round<'_>) -> Result<(), DbFault> {
    if round.import.state != ImportState::Applied || row.our_id.is_none() || !row.made {
        return Ok(());
    }
    if is_booking(row.part) && is_called_off(row, round)? {
        return Ok(());
    }
    let asked = match (row.part, row.verdict) {
        (part, Verdict::Gone) if is_booking(part) => cancelled(row, round)?,
        (ImportPart::Memberships, Verdict::Update) => billed(row, round)?,
        _ => None,
    };
    match asked {
        Some(asked) => round.repos.practice().put(&round.import.id, &asked),
        None => Ok(()),
    }
}

/// Whether the studio called the class off, so that it was not the client who cancelled. Once a class
/// is over, only its own row can say so.
fn is_called_off(row: &StagedRow, round: &Round<'_>) -> Result<bool, DbFault> {
    if row.part != ImportPart::Bookings {
        return Ok(false);
    }
    let class = match round.class_row(&row.record) {
        Ok(class) => class,
        Err(Not::Because(_) | Not::Now(_)) => return Ok(false),
        Err(Not::Db(fault)) => return Err(fault),
    };
    let is_said = class.record.booking_state() == Some(OutsideBooking::Cancelled);
    let is_to_come = class
        .record
        .day(Field::Day)
        .is_some_and(|day| day >= round.today);
    Ok(class.verdict == Verdict::Gone && (is_said || is_to_come))
}

/// When the reading before this one ended. A quick reading has no `note_reading`, so it compares
/// with the last daily reading instead.
fn last_reading(part: ImportPart, round: &Round<'_>) -> Result<Option<Timestamp>, DbFault> {
    let practice = round.repos.practice();
    if round.soon().is_some() {
        practice.last_read(&round.import.id, part)
    } else {
        practice.read_before(&round.import.id, part)
    }
}

/// Whether a booking was made after the last reading of such rows. One that was made before says
/// nothing new, and how full its class was then is not known. A day is left for how old a file was.
fn is_since_last(part: ImportPart, at: Timestamp, round: &Round<'_>) -> Result<bool, DbFault> {
    let last = last_reading(part, round)?;
    let day = SignedDuration::from_hours(24);
    Ok(last.is_some_and(|last| last.saturating_sub(day).is_ok_and(|from| at >= from)))
}

/// What a row asks once it is here. It is answered when all others are, and the passes are paid.
pub(super) fn after(
    was: &StagedRow,
    now: Option<&StagedRow>,
    round: &Round<'_>,
) -> Result<(), DbFault> {
    let is_new = round.import.state == ImportState::Applied
        && was.verdict == Verdict::Create
        && is_booking(was.part);
    let Some(now) = now.filter(|now| is_new && now.verdict == Verdict::Same) else {
        return Ok(());
    };
    let Some(at) = now.record.moment(Field::BookedAt) else {
        return Ok(());
    };
    if !is_since_last(now.part, at, round)? {
        return Ok(());
    }
    let (booking, place) = booked(now, round)?;
    let asked = PracticeRow {
        key: key(PracticeQuestion::Booking, now),
        line: lines::of_session(&place.session, round.repos)?,
        person: booking.person,
        service: Some(place.session.service.clone()),
        starts_at: Some(place.session.slot.starts_at),
        at,
        answers: None,
        note: None,
        noted_by: None,
    };
    round.repos.practice().put(&round.import.id, &asked)
}

fn key(question: PracticeQuestion, row: &StagedRow) -> PracticeKey {
    PracticeKey {
        question,
        part: row.part,
        outside_id: row.outside_id.clone(),
    }
}

fn booked(row: &StagedRow, round: &Round<'_>) -> Result<(BookingRow, Place), DbFault> {
    let id: Id<Booking> = ours(row.our_id.as_deref())?;
    let booking = round.repos.bookings().get(&id)?.ok_or_else(not_there)?;
    let place = Place::read(&booking.session, round.repos).map_err(fault)?;
    Ok((booking, place))
}

/// Someone gave up a place since the last reading, and the old system said when.
fn cancelled(row: &StagedRow, round: &Round<'_>) -> Result<Option<PracticeRow>, DbFault> {
    let theirs = match row.record.booking_state() {
        Some(OutsideBooking::Cancelled) => PracticeAnswer::CancelledInTime,
        Some(OutsideBooking::LateCancelled) => PracticeAnswer::CancelledLate,
        Some(OutsideBooking::Booked | OutsideBooking::Waiting)
            if row.part == ImportPart::Bookings =>
        {
            return gone_cancelled(row, round);
        }
        Some(
            OutsideBooking::Booked
            | OutsideBooking::Waiting
            | OutsideBooking::Attended
            | OutsideBooking::NoShow,
        )
        | None => return Ok(None),
    };
    let at = row.record.moment(Field::CancelledAt);
    let at = match at {
        Some(at) => Some(at),
        None if row.part == ImportPart::Bookings => {
            notice_given_up(row, round)?.map(|given| given.at)
        }
        None => None,
    };
    let Some(at) = at else {
        return Ok(None);
    };
    asked_cancel(row, round, (theirs, at))
}

/// A row that is not there any more: both the time and whether it was late come from the notice.
fn gone_cancelled(row: &StagedRow, round: &Round<'_>) -> Result<Option<PracticeRow>, DbFault> {
    let Some(given) = notice_given_up(row, round)? else {
        return Ok(None);
    };
    let Some(late) = given.late else {
        return Ok(None);
    };
    let theirs = if late {
        PracticeAnswer::CancelledLate
    } else {
        PracticeAnswer::CancelledInTime
    };
    asked_cancel(row, round, (theirs, given.at))
}

fn notice_given_up(row: &StagedRow, round: &Round<'_>) -> Result<Option<GivenUp>, DbFault> {
    if row.part != ImportPart::Bookings {
        return Ok(None);
    }
    let Some(after) = booked_or_read(row, round)? else {
        return Ok(None);
    };
    let booking = OldBooking {
        id: &row.outside_id,
        class: row.record.text(Field::SessionId),
        person: row.record.text(Field::PersonId),
    };
    let notices = round.repos.old_notices().of(&round.import.id, &booking)?;
    Ok(given_up(&notices, (after, until_cancel(round))))
}

/// Since when to look for the cancel: when they booked, or when the reading before found them, and
/// no earlier than both.
fn booked_or_read(row: &StagedRow, round: &Round<'_>) -> Result<Option<Timestamp>, DbFault> {
    let booked = row.record.moment(Field::BookedAt);
    let read = last_reading(row.part, round)?;
    Ok(match (booked, read) {
        (Some(booked), Some(read)) => Some(booked.max(read)),
        (booked, read) => booked.or(read),
    })
}

fn until_cancel(round: &Round<'_>) -> Timestamp {
    if let Some(soon) = round.soon() {
        return soon.at;
    }
    let fetched = round.import.fetched.as_ref();
    let this_round = fetched.filter(|one| one.round == round.import.round);
    this_round.map_or(round.ask.now, |one| one.at)
}

fn asked_cancel(
    row: &StagedRow,
    round: &Round<'_>,
    (theirs, at): (PracticeAnswer, Timestamp),
) -> Result<Option<PracticeRow>, DbFault> {
    let (booking, place) = booked(row, round)?;
    // Whoever only waited gives up nothing.
    if booking.state == BookingState::Waitlisted {
        return Ok(None);
    }
    let starts_at = place.session.slot.starts_at;
    let rules = (starts_at, &place.rules.booking);
    let ended = decide_cancel(booking.state, rules, CancelledBy::Client, at);
    Ok(Some(PracticeRow {
        key: key(PracticeQuestion::Cancel, row),
        line: lines::of_session(&place.session, round.repos)?,
        person: booking.person,
        service: Some(place.session.service.clone()),
        starts_at: Some(starts_at),
        at,
        answers: Some(answers(theirs, of_cancel(ended))),
        note: None,
        noted_by: None,
    }))
}

/// The old system billed a membership, so its next bill is later than it was.
fn billed(row: &StagedRow, round: &Round<'_>) -> Result<Option<PracticeRow>, DbFault> {
    let (said, was) = (&row.record, row.applied.as_ref());
    let days = was.and_then(|was| was.day(Field::NextBillOn));
    let days = days.zip(said.day(Field::NextBillOn));
    let amounts = was.and_then(|was| was.cents(Field::Price));
    let amounts = amounts.zip(said.cents(Field::Price));
    let (Some((billed, next)), Some((ours, theirs))) = (days, amounts) else {
        return Ok(None);
    };
    // After a break the day is another one, and so it is when someone moves it. That is no bill.
    let is_running = |record: &Record| {
        let state = record
            .membership_state()
            .unwrap_or(OutsideMembership::Active);
        state == OutsideMembership::Active
    };
    let is_plain = is_running(said) && was.is_some_and(is_running);
    let is_due = billed <= round.today.tomorrow().unwrap_or(round.today);
    if next <= billed || !is_plain || !is_due {
        return Ok(None);
    }
    let person: Id<Person> = match round.person(row) {
        Ok(person) => person,
        Err(Not::Db(fault)) => return Err(fault),
        Err(Not::Because(_) | Not::Now(_)) => return Ok(None),
    };
    let every = match check::terms(said, round) {
        Ok(terms) => terms.every,
        Err(Not::Db(fault)) => return Err(fault),
        Err(Not::Because(_) | Not::Now(_)) => return Ok(None),
    };
    let theirs = PracticeAnswer::NextBill {
        on: next,
        amount: theirs,
    };
    let ours = PracticeAnswer::NextBill {
        on: next_bill(every, billed, next),
        amount: ours,
    };
    let mut key = key(PracticeQuestion::Bill, row);
    key.outside_id = format!("{}/{billed}", key.outside_id);
    Ok(Some(PracticeRow {
        key,
        line: Business::Classes,
        person,
        service: None,
        starts_at: None,
        at: round.ask.now,
        answers: Some(answers(theirs, ours)),
        note: None,
        noted_by: None,
    }))
}

/// Answers the next bookings, and says whether there are more.
pub(super) fn practise(round: &Round<'_>) -> Result<Option<Step>, DbFault> {
    let practice = round.repos.practice();
    let rows = practice.to_answer(&round.import.id, ANSWERED_AT_ONCE)?;
    let is_over = rows.is_empty();
    for row in rows {
        match answer(&row, round)? {
            Some(answers) => practice.answer(&round.import.id, &row.key, &answers)?,
            None => practice.withdraw(&round.import.id, &row.key)?,
        }
    }
    Ok((!is_over).then_some(Step::Practise))
}

/// `None`: the booking went away again.
fn answer(asked: &PracticeRow, round: &Round<'_>) -> Result<Option<Answers>, DbFault> {
    let import = &round.import.id;
    let (name, part) = (asked.key.outside_id.as_str(), asked.key.part);
    let found = round
        .repos
        .imports()
        .find(import, part, Outside::Id(name))?;
    let Some(row) = found.into_iter().find(|row| row.our_id.is_some()) else {
        return Ok(None);
    };
    let (booking, place) = booked(&row, round)?;
    let passes = may_have_paid(&booking.person, round)?;
    let named = |id: &Id<Pass>| passes.iter().find(|pass| pass.facts.id == *id).map(paid);
    let theirs = if booking.state == BookingState::Waitlisted {
        PracticeAnswer::Waits
    } else {
        let said = named_pass(&row, round)?;
        PracticeAnswer::Booked {
            paid_with: said.as_ref().and_then(named),
        }
    };
    let mut ours = None;
    round.repos.aside(&mut |repos| {
        repos
            .practice()
            .step_back(import, asked, &booking.session)?;
        let round = Round::new(round.import, repos, round.ask)?;
        let mut facts = facts_there(&place, &booking.person, repos, asked.at)?;
        let later = repos.practice().given_up_later(import, asked)?;
        facts.taken = plus(facts.taken, booking.mode, later);
        let open = may_have_paid(&booking.person, &round)?;
        facts.passes = open.into_iter().map(|pass| pass.facts).collect();
        let ask = BookingAsk {
            by: AskedBy::Client,
            mode: booking.mode,
            pay: PayWish::Pass(Wish::Best),
            if_full: IfFull::Wait,
        };
        ours = Some(decide_booking(&facts, &ask, asked.at));
        Ok(())
    })?;
    let ours = of_booking(ours.ok_or_else(not_there)?, named);
    Ok(Some(answers(theirs, ours)))
}

fn plus(taken: Places, mode: Attendance, count: u32) -> Places {
    match mode {
        Attendance::InPerson => Places {
            in_person: taken.in_person.saturating_add(count),
            ..taken
        },
        Attendance::Online => Places {
            online: taken.online.saturating_add(count),
            ..taken
        },
    }
}

fn paid(pass: &NamedPass) -> PaidWith {
    PaidWith {
        name: pass.name.clone(),
        last_day: match pass.facts.window {
            Window::Fixed { until, .. } => until,
            Window::FromFirstUse { .. } => None,
        },
    }
}
