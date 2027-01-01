//! Makes the room at the service, closes it, reads who was there, and has them forgotten.

use std::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::online::LiveTotals;
use openmind_core::access::{Actor, OwnWork};
use openmind_core::id::{Id, LiveEvent};
use openmind_core::online::{ClaimState, Door, LiveKind, LiveLetter, LiveRole, minutes_there};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::RoomWork;
use openmind_ports::repos::online::{LiveEventRow, LiveGuestRow, RoomRef};
use openmind_ports::repos::{Ending, Repos};
use openmind_ports::rooms::{NewRoom, RoomAt, RoomHost, Stays};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};

use super::entry::open;
use super::{changed, gifts, guests_changed, plans, studio_of};
use crate::action::{Ask, Stop};
use crate::checkout::follow::own_ask;
use crate::effects::Outside;
use crate::jobs::fault;
use crate::telling::visit::copy_in;

/// The record of a room that is just over still has people in it for a moment.
const MOST_LOOKS: u32 = 6;
const LOOK_AGAIN: SignedDuration = SignedDuration::from_mins(10);
/// So long after its end it is still tried to close a room, each hour.
const CLOSE_FOR: SignedDuration = SignedDuration::from_hours(24);
/// The service forgets some hundred people at a time.
const MOST_ROUNDS: u32 = 200;
const NEXT_ROUND: SignedDuration = SignedDuration::from_mins(1);

type Change<'a> = &'a mut dyn FnMut(LiveEventRow, &dyn Repos, &Ask<'_>) -> Result<(), Stop>;
type Went = Result<Option<Written<()>>, DbFault>;

/// Nothing can be asked without an account, so a person has to set it up.
fn not_set_up() -> Written<()> {
    Written::Not(ServiceFault {
        service: Service::RealtimeKit,
        step: Step("realtime.open"),
        kind: FaultKind::SignIn,
        status: None,
        code: None,
        retry_after: None,
    })
}

fn row(outside: Outside<'_>, id: &Id<LiveEvent>) -> Result<Option<LiveEventRow>, DbFault> {
    let mut row = None;
    outside.store.look(&mut |repos| {
        row = repos.live().event(id)?;
        Ok(())
    })?;
    Ok(row)
}

/// Changes what is stored, as our own work. The row is read again, because time has passed.
fn change(outside: Outside<'_>, id: &Id<LiveEvent>, act: Change<'_>) -> Result<(), DbFault> {
    outside.store.change(&mut |repos| {
        let ask = Ask {
            actor: &Actor::Job(OwnWork::TendOnline),
            ..own_ask(outside)
        };
        if let Some(event) = repos.live().event(id)? {
            act(event, repos, &ask).map_err(fault)?;
        }
        Ok(Ending::Keep)
    })
}

/// `None` when there is nothing to do any more.
pub(crate) async fn carry_out(outside: Outside<'_>, event: &Id<LiveEvent>, work: RoomWork) -> Went {
    match work {
        RoomWork::Make => make(outside, event).await,
        RoomWork::Close => close(outside, event).await,
        RoomWork::Count { asked } => count(outside, event, asked).await,
        RoomWork::Forget { asked } => forget(outside, event, asked).await,
        RoomWork::Leave { place, room } => leave(outside, &RoomRef { place, room }).await,
    }
}

/// What the captions should write down right.
fn new_room(event: &LiveEventRow, repos: &dyn Repos) -> Result<(NewRoom, String), DbFault> {
    let company = repos.company().get()?;
    let company = company.ok_or(DbFault::Corrupt { column: "company" })?;
    let copy = copy_in(&event.copy, &event.language, &company.default_locale);
    let title = copy.map(|copy| copy.title.clone()).unwrap_or_default();
    let mut words = vec![company.name, studio_of(event, repos)?.name];
    if let Some(host) = &event.host
        && let Some(name) = repos.people().name(host)?
    {
        words.push(format!("{} {}", name.given, name.family).trim().to_owned());
    }
    words.dedup();
    let room = NewRoom {
        title: title.into_typed(),
        language: event.language.clone(),
        words,
    };
    Ok((room, repos.company().id()?))
}

async fn make(outside: Outside<'_>, id: &Id<LiveEvent>) -> Went {
    let is_wanted = |event: &LiveEventRow| {
        let is_on = event.stopped_at.is_none() && outside.clock.now() < event.times.closes_at();
        is_on && event.room.is_none() && event.elsewhere.is_none()
    };
    let Some(event) = row(outside, id)?.filter(is_wanted) else {
        return Ok(None);
    };
    let Some(host) = open(outside.rooms, outside.secrets) else {
        return Ok(Some(not_set_up()));
    };
    let mut wanted = None;
    outside.store.look(&mut |repos| {
        wanted = Some(new_room(&event, repos)?);
        Ok(())
    })?;
    let Some((new, company)) = wanted else {
        return Ok(None);
    };
    let room = match made(&*host, &company, &new).await {
        Ok(room) => room,
        Err(written) => return Ok(Some(written)),
    };
    change(outside, id, &mut |mut event, repos, ask| {
        // It may be for another language by now, and then another room is on its way.
        if is_wanted(&event) && event.language == new.language {
            event.room = Some(room.clone());
            repos.live().note_event(&event)?;
            changed(&event.id, repos, ask)?;
        } else {
            plans::leave(&event.id, room.clone(), repos, ask)?;
        }
        Ok(())
    })?;
    Ok(Some(Written::Done(())))
}

/// Only the host can have been in it, to try it out.
async fn leave(outside: Outside<'_>, room: &RoomRef) -> Went {
    let Some(host) = open(outside.rooms, outside.secrets) else {
        return Ok(Some(not_set_up()));
    };
    let closed = or_gone(host.close(at(room)).await);
    if closed != Written::Done(()) {
        return Ok(Some(closed));
    }
    Ok(Some(or_gone(match host.forget(at(room)).await {
        Written::Done(_) => Written::Done(()),
        Written::Maybe(fault) => Written::Maybe(fault),
        Written::Not(fault) => Written::Not(fault),
    })))
}

async fn made(host: &dyn RoomHost, company: &str, new: &NewRoom) -> Result<RoomRef, Written<()>> {
    let place = match host.prepare(company).await {
        Written::Done(place) => place,
        Written::Maybe(fault) => return Err(Written::Maybe(fault)),
        Written::Not(fault) => return Err(Written::Not(fault)),
    };
    match host.make_room(&place, new).await {
        Written::Done(room) => Ok(RoomRef { place, room }),
        Written::Maybe(fault) => Err(Written::Maybe(fault)),
        Written::Not(fault) => Err(Written::Not(fault)),
    }
}

fn is_shut(event: &LiveEventRow, now: Timestamp) -> bool {
    match event.state().door(LiveRole::Guest, now) {
        Door::Over | Door::Gone | Door::CalledOff => true,
        Door::Early | Door::Open => false,
    }
}

/// What is not there any more is closed.
fn or_gone(written: Written<()>) -> Written<()> {
    let is_gone = matches!(&written, Written::Not(fault) if fault.kind == FaultKind::NotFound);
    if is_gone { Written::Done(()) } else { written }
}

/// Where only a person can put it right, nothing else tries it again.
fn close_later(
    outside: Outside<'_>,
    event: &LiveEventRow,
    written: &Written<()>,
) -> Result<(), DbFault> {
    let needs_person = matches!(written, Written::Not(fault) if fault.kind == FaultKind::SignIn);
    if !needs_person || outside.clock.now() >= after(event.times.closes_at(), CLOSE_FOR) {
        return Ok(());
    }
    change(outside, &event.id, &mut |event, repos, ask| {
        Ok(plans::close_later(&event.id, repos, ask)?)
    })
}

async fn close(outside: Outside<'_>, id: &Id<LiveEvent>) -> Went {
    let now = outside.clock.now();
    let is_wanted = |event: &LiveEventRow| event.closed_at.is_none() && is_shut(event, now);
    let Some(event) = row(outside, id)?.filter(is_wanted) else {
        return Ok(None);
    };
    if let Some(room) = &event.room {
        let written = match open(outside.rooms, outside.secrets) {
            Some(host) => or_gone(host.close(at(room)).await),
            None => not_set_up(),
        };
        if written != Written::Done(()) {
            close_later(outside, &event, &written)?;
            return Ok(Some(written));
        }
    }
    change(outside, id, &mut |mut event, repos, ask| {
        event.closed_at = Some(ask.now);
        repos.live().note_event(&event)?;
        Ok(changed(&event.id, repos, ask)?)
    })?;
    Ok(Some(Written::Done(())))
}

fn at(room: &RoomRef) -> RoomAt<'_> {
    RoomAt {
        place: &room.place,
        room: &room.room,
    }
}

/// The record. `None` where we can't know who came, because it was in no room of ours.
async fn read_stays(
    outside: Outside<'_>,
    event: &LiveEventRow,
) -> Result<Option<Stays>, Written<()>> {
    let Some(room) = event.room.as_ref().filter(|_| event.elsewhere.is_none()) else {
        return Ok(None);
    };
    let host = open(outside.rooms, outside.secrets).ok_or_else(not_set_up)?;
    match host.stays(at(room)).await {
        Ok(stays) => Ok(Some(stays)),
        Err(fault) if fault.kind == FaultKind::NotFound => Ok(None),
        Err(fault) => Err(Written::Not(fault)),
    }
}

async fn count(outside: Outside<'_>, id: &Id<LiveEvent>, asked: u32) -> Went {
    let is_wanted = |event: &LiveEventRow| {
        let called_off =
            event.state().door(LiveRole::Guest, outside.clock.now()) == Door::CalledOff;
        event.kind == LiveKind::Webinar && event.counted_at.is_none() && !called_off
    };
    let Some(event) = row(outside, id)?.filter(is_wanted) else {
        return Ok(None);
    };
    let (record, written) = match read_stays(outside, &event).await {
        Ok(Some(stays)) => (Record::Of(stays), Written::Done(())),
        Ok(None) => (Record::Nowhere, Written::Done(())),
        // The same question can have a better answer later, or somebody puts the key right. After the
        // last one, we go on without.
        Err(Written::Not(fault)) if is_not_repeated(fault.kind) => {
            (Record::Unread, Written::Not(fault))
        }
        Err(written) => return Ok(Some(written)),
    };
    change(outside, id, &mut |event, repos, ask| {
        if !is_wanted(&event) {
            return Ok(());
        }
        note_stays(event, (&record, asked), repos, ask)
    })?;
    Ok(Some(written))
}

/// Whether nobody tries again by itself what failed so.
fn is_not_repeated(kind: FaultKind) -> bool {
    match kind {
        FaultKind::Refused | FaultKind::ChangedFormat | FaultKind::NotFound | FaultKind::SignIn => {
            true
        }
        FaultKind::Down | FaultKind::RateLimited => false,
    }
}

/// What the service said about who was there.
enum Record {
    Of(Stays),
    /// There is none, because it was in no room of ours.
    Nowhere,
    Unread,
}

impl Record {
    /// What is in it, if it can be believed. One without any guest, where the door opened for some,
    /// is not written yet, or got lost.
    fn known(&self, guests: &[LiveGuestRow]) -> Option<&Stays> {
        let Self::Of(stays) = self else {
            return None;
        };
        let mut all = guests.iter();
        let some_came = all.any(|guest| guest.opened_at.is_some());
        let mut all = guests.iter();
        let some_are_in_it = all.any(|guest| stays.contains_key(guest.id.as_str()));
        (some_are_in_it || !some_came).then_some(stays)
    }

    /// Whether another look can tell more.
    fn can_grow(&self, known: Option<&Stays>) -> bool {
        match (self, known) {
            (Self::Nowhere, _) => false,
            (Self::Of(_) | Self::Unread, None) => true,
            (Self::Of(_) | Self::Unread, Some(stays)) => {
                let mut all = stays.values().flatten();
                all.any(|stay| stay.until.is_none())
            }
        }
    }
}

fn minutes_of(guest: &LiveGuestRow, stays: &Stays, event: &LiveEventRow, now: Timestamp) -> u32 {
    let theirs = stays.get(guest.id.as_str()).map(Vec::as_slice);
    minutes_there(theirs.unwrap_or_default(), &event.times, now)
}

/// While it goes on, a look was only for someone who asked.
fn look_again(
    event: &LiveEventRow,
    asked: u32,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    if !is_shut(event, ask.now) {
        return Ok(());
    }
    let next = asked.saturating_add(1);
    let once = format!("count_live_guests:{}:again:{next}", event.id);
    let at = after(ask.now, LOOK_AGAIN);
    plans::count_at(&event.id, (next, once), at, (repos, ask))
}

fn note_stays(
    mut event: LiveEventRow,
    (record, asked): (&Record, u32),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let guests = repos.live().guests(&event.id)?;
    let stays = record.known(&guests);
    let is_complete = event.closed_at.is_some() && !record.can_grow(stays);
    let is_final = is_complete || (asked >= MOST_LOOKS && is_shut(&event, ask.now));
    if is_final {
        event.counted_at = Some(ask.now);
    } else {
        look_again(&event, asked, repos, ask)?;
    }
    for mut guest in guests {
        if stays.is_some() || is_final {
            // What was read while it went on is not all, so without the whole it says nothing.
            guest.minutes = stays.map(|stays| minutes_of(&guest, stays, &event, ask.now));
            repos.live().keep_guest(&guest)?;
        }
        gifts::settle(&event, &mut guest, repos, ask)?;
        if is_final {
            tell_after(&event, &guest, repos, ask)?;
        }
    }
    if is_final {
        repos.live().note_event(&event)?;
        plans::notes(&event, true, repos, ask)?;
    }
    Ok(guests_changed(&event.id, repos, ask)?)
}

/// Whether they came, as far as we know.
pub(super) fn came(guest: &LiveGuestRow) -> bool {
    guest
        .minutes
        .map_or(guest.opened_at.is_some(), |minutes| minutes > 0)
}

fn tell_after(
    event: &LiveEventRow,
    guest: &LiveGuestRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    // Those who were still to come when it was ended before its time heard that it is off.
    let ended_early = event
        .stopped_at
        .is_some_and(|at| at < event.times.starts_at);
    if ended_early && !came(guest) {
        return Ok(());
    }
    let zone = studio_of(event, repos)?.time_zone;
    let Some(at) = plans::morning_after(event, &zone, ask.now) else {
        return Ok(());
    };
    let letter = if came(guest) {
        LiveLetter::ThankYou
    } else {
        LiveLetter::MissedYou
    };
    plans::letter((event, guest), (letter, 0), at, (repos, ask))
}

fn many(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// The numbers, from the list of guests while there is one.
pub(super) fn totals(event: &LiveEventRow, guests: &[LiveGuestRow]) -> LiveTotals {
    let of = |fits: &dyn Fn(&LiveGuestRow) -> bool| {
        many(guests.iter().filter(|guest| fits(guest)).count())
    };
    let mut claims: BTreeMap<ClaimState, u32> = BTreeMap::new();
    for (state, _) in guests.iter().filter_map(|guest| guest.claim) {
        let count = claims.entry(state).or_default();
        *count = count.saturating_add(1);
    }
    let mut stayed: Vec<u32> = guests.iter().filter_map(|guest| guest.minutes).collect();
    stayed.retain(|minutes| *minutes > 0);
    stayed.sort_unstable();
    let middle = stayed.len().checked_div(2).unwrap_or(0);
    let is_known = event.counted_at.is_some() && guests.iter().any(|one| one.minutes.is_some());
    LiveTotals {
        signed_up: many(guests.len()),
        cannot_come: of(&|guest| guest.stopped_at.is_some()),
        said_yes_to_news: of(&|guest| guest.news.is_some()),
        came: is_known.then(|| many(stayed.len())),
        half_stayed: stayed.get(middle).copied().filter(|_| is_known),
        claims,
    }
}

/// First here, where the names are with their addresses, and then at the service.
async fn forget(outside: Outside<'_>, id: &Id<LiveEvent>, asked: u32) -> Went {
    let now = outside.clock.now();
    // One that got another time is forgotten at another time.
    let is_wanted = |event: &LiveEventRow| event.times.guests_until() <= now;
    let Some(event) = row(outside, id)?.filter(is_wanted) else {
        return Ok(None);
    };
    if event.forgotten_at.is_none() {
        change(outside, id, &mut |mut event, repos, ask| {
            let guests = repos.live().guests(&event.id)?;
            event.totals = Some(totals(&event, &guests));
            event.forgotten_at = Some(ask.now);
            repos.live().note_event(&event)?;
            repos.live().forget_guests(&event.id)?;
            Ok(guests_changed(&event.id, repos, ask)?)
        })?;
    }
    let Some(room) = &event.room else {
        return Ok(Some(Written::Done(())));
    };
    let Some(host) = open(outside.rooms, outside.secrets) else {
        return Ok(Some(not_set_up()));
    };
    let all = match host.forget(at(room)).await {
        Written::Done(all) => all,
        Written::Maybe(fault) => return Ok(Some(Written::Maybe(fault))),
        Written::Not(fault) if fault.kind == FaultKind::NotFound => true,
        Written::Not(fault) => return Ok(Some(Written::Not(fault))),
    };
    if !all && asked < MOST_ROUNDS {
        change(outside, id, &mut |event, repos, ask| {
            let nth = event.times.guests_until().as_second();
            let next = (asked.saturating_add(1), nth);
            let at = after(ask.now, NEXT_ROUND);
            Ok(plans::forget_at(&event.id, next, at, (repos, ask))?)
        })?;
    }
    Ok(Some(Written::Done(())))
}
