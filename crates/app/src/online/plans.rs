//! What happens by itself, and when. Each effect looks again whether it is still wanted, so nothing
//! that was planned is ever taken back.

use jiff::{SignedDuration, Timestamp, ToSpan};
use openmind_core::id::{Id, LiveEvent, Person};
use openmind_core::online::{LiveLetter, reminders};
use openmind_core::sign_in::after;
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, LiveMail, RoomWork};
use openmind_ports::repos::Repos;
use openmind_ports::repos::online::{LiveEventRow, LiveGuestRow, RoomRef};

use crate::action::Ask;
use crate::checkout::follow::plan;

/// The record of a room is complete a while after everyone left.
pub(super) const RECORD_TAKES: SignedDuration = SignedDuration::from_mins(5);
/// Before it starts, for whoever runs it.
const NOTE_BEFORE: SignedDuration = SignedDuration::from_mins(75);

fn lane(event: &Id<LiveEvent>) -> String {
    format!("live:{event}")
}

fn work(event: &Id<LiveEvent>, work: RoomWork) -> Effect {
    Effect::TendLiveRoom {
        event: event.clone(),
        work,
    }
}

/// Before it starts, for a room that could not be made at once.
const MAKE_BEFORE: [SignedDuration; 2] =
    [SignedDuration::from_mins(90), SignedDuration::from_mins(15)];
/// Someone who waits at the door has it tried again so often.
const TRY_EACH_SECONDS: i64 = 10 * 60;

/// `nth` tells one try from another. A new one is needed when the language is another.
pub(super) fn room(
    event: &LiveEventRow,
    nth: u32,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    if event.elsewhere.is_some() || event.room.is_some() {
        return Ok(());
    }
    let starts_at = event.times.starts_at;
    make_at(event, &nth.to_string(), ask.now, (repos, ask))?;
    for before in MAKE_BEFORE {
        let at = after(starts_at, before.checked_neg().unwrap_or_default());
        if at > ask.now {
            make_at(event, &format!("at:{}", at.as_second()), at, (repos, ask))?;
        }
    }
    Ok(())
}

fn make_at(
    event: &LiveEventRow,
    nth: &str,
    at: Timestamp,
    all: (&dyn Repos, &Ask<'_>),
) -> Result<(), DbFault> {
    let id = &event.id;
    // Each try has a lane of its own, so none waits until an earlier one that failed is tried again.
    // A room that comes too late is left again.
    let once = format!("make_live_room:{id}:{nth}");
    plan(work(id, RoomWork::Make), (once.clone(), once), at, all)
}

/// Someone is at the door, and there is no room.
pub(super) fn room_for_who_waits(
    event: &LiveEventRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let nth = ask.now.as_second().div_euclid(TRY_EACH_SECONDS);
    make_at(event, &format!("door:{nth}"), ask.now, (repos, ask))
}

/// A room that is not wanted any more, before anyone but the host was in it.
pub(super) fn leave(
    event: &Id<LiveEvent>,
    RoomRef { place, room }: RoomRef,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let once = format!("leave_live_room:{room}");
    let keys = (once.clone(), once);
    let effect = work(event, RoomWork::Leave { place, room });
    plan(effect, keys, ask.now, (repos, ask))
}

/// Everyone is sent home, then it is known who came, and one day the guests are forgotten.
pub(super) fn end(event: &LiveEventRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let id = &event.id;
    let closes_at = event
        .stopped_at
        .map_or_else(|| event.times.closes_at(), |_| ask.now);
    let nth = closes_at.as_second();
    let close = (format!("close_live_room:{id}:{nth}"), lane(id));
    plan(work(id, RoomWork::Close), close, closes_at, (repos, ask))?;
    let count = format!("count_live_guests:{id}:{nth}");
    count_at(id, (0, count), after(closes_at, RECORD_TAKES), (repos, ask))?;
    let until = event.times.guests_until();
    forget_at(id, (0, until.as_second()), until, (repos, ask))
}

/// Once more in an hour, for a room that could not be closed because a person has to act first.
pub(super) fn close_later(
    event: &Id<LiveEvent>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let at = after(ask.now, SignedDuration::from_hours(1));
    let once = format!("close_live_room:{event}:again:{}", at.as_second());
    plan(
        work(event, RoomWork::Close),
        (once, lane(event)),
        at,
        (repos, ask),
    )
}

pub(super) fn count_at(
    event: &Id<LiveEvent>,
    (asked, once): (u32, String),
    at: Timestamp,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(), DbFault> {
    let effect = work(event, RoomWork::Count { asked });
    plan(effect, (once, lane(event)), at, (repos, ask))
}

pub(super) fn forget_at(
    event: &Id<LiveEvent>,
    (asked, nth): (u32, i64),
    at: Timestamp,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(), DbFault> {
    let effect = work(event, RoomWork::Forget { asked });
    let once = format!("forget_live_guests:{event}:{nth}:{asked}");
    plan(effect, (once, lane(event)), at, (repos, ask))
}

/// One email to a guest. The same words go again only where `nth` is another.
pub(super) fn letter(
    (event, guest): (&LiveEventRow, &LiveGuestRow),
    (letter, nth): (LiveLetter, i64),
    at: Timestamp,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(), DbFault> {
    let guest = &guest.id;
    let effect = Effect::SendLive(LiveMail::Letter {
        guest: guest.clone(),
        letter,
        starts_at: event.times.starts_at,
    });
    let once = format!("send_live_letter:{guest}:{letter:?}:{nth}");
    let lane = format!("live_guest:{guest}");
    plan(effect, (once, lane), at, (repos, ask))
}

/// What a guest hears before it starts, but for the first email.
pub(super) fn remind(
    event: &LiveEventRow,
    guest: &LiveGuestRow,
    zone: &Zone,
    all: (&dyn Repos, &Ask<'_>),
) -> Result<(), DbFault> {
    let starts_at = event.times.starts_at;
    let midnight = zone.start_of(zone.day(starts_at));
    // After a new time, the email about it is the first one.
    let heard_at = guest.link_sent_at.max(event.created_at);
    for (kind, at) in reminders(heard_at, starts_at, midnight) {
        letter((event, guest), (kind, starts_at.as_second()), at, all)?;
    }
    Ok(())
}

/// Whoever runs it, or planned it, hears how many come, or came.
pub(super) fn notes(
    event: &LiveEventRow,
    is_over: bool,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    if event.times.is_at_once {
        return Ok(());
    }
    let starts_at = event.times.starts_at;
    let before = after(starts_at, NOTE_BEFORE.checked_neg().unwrap_or_default());
    let at = if is_over {
        ask.now
    } else {
        before.max(ask.now)
    };
    let nth = format!("{}:{is_over}", starts_at.as_second());
    note_to_staff(event, is_over, (&nth, at), (repos, ask))
}

/// Once who came is known: someone may still wait for what was promised, because nothing here can tell
/// whether it is theirs.
pub(super) fn note_who_waits(
    event: &LiveEventRow,
    guest: &LiveGuestRow,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(), DbFault> {
    if guest.claim.is_none_or(|(state, _)| state.is_settled()) {
        return Ok(());
    }
    let nth = format!("asked:{}", guest.id);
    note_to_staff(event, true, (&nth, ask.now), (repos, ask))
}

fn note_to_staff(
    event: &LiveEventRow,
    is_over: bool,
    (nth, at): (&str, Timestamp),
    all: (&dyn Repos, &Ask<'_>),
) -> Result<(), DbFault> {
    let mut people: Vec<&Id<Person>> = vec![&event.made_by];
    people.extend(event.host.as_ref().filter(|host| **host != event.made_by));
    for person in people {
        let effect = Effect::SendLive(LiveMail::Note {
            event: event.id.clone(),
            person: person.clone(),
            starts_at: event.times.starts_at,
            is_over,
        });
        let once = format!("send_live_note:{}:{person}:{nth}", event.id);
        let lane = format!("live_note:{person}");
        plan(effect, (once, lane), at, all)?;
    }
    Ok(())
}

/// Nine in the morning after it, or now if that is over. `None` when it is too late for a word.
pub(super) fn morning_after(
    event: &LiveEventRow,
    zone: &Zone,
    now: Timestamp,
) -> Option<Timestamp> {
    let ends_at = event.times.ends_at;
    if now > after(ends_at, SignedDuration::from_hours(36)) {
        return None;
    }
    let next = zone.day(ends_at).checked_add(1.day()).ok()?;
    let nine = zone.end_at(next, jiff::civil::time(9, 0, 0, 0))?;
    Some(nine.max(now))
}
