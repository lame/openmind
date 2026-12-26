//! Private sessions: what can be booked, and the times that are free for it.

use std::collections::BTreeMap;

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp, ToSpan};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::busy::{Interval, merge};
use crate::id::{Id, Person, Room};
use crate::money::Cents;
use crate::schedule::{Slot, slot};
use crate::zone::Zone;

pub mod hours;
pub mod request;
#[cfg(test)]
mod tests;

use hours::OpenTimes;

/// Where it is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HeldAt {
    Studio,
    Online,
    /// At the client's place. The instructor travels.
    Client,
}

/// How a client gets a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// They take a free time, and it is theirs.
    AtOnce,
    /// They ask, and the studio answers.
    AskFirst,
    /// Only staff book it.
    StaffOnly,
}

/// When it is paid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaidWhen {
    /// With a pass, when it is booked.
    AtBooking,
    /// With a pass if there is one, or else a part when it is booked, and the rest once they came.
    Deposit,
    /// With a pass if there is one, or else at the session. Whoever has not paid a day later gets a
    /// bill for that day.
    After,
    /// With a pass if there is one, or else by a bill that comes a day after the session, with some
    /// days to pay it.
    Invoice,
}

/// What happens to a deposit when the client cancels late or does not come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DepositKept {
    /// It goes back.
    Never,
    LateOrNoShow,
}

/// What is paid when it is booked. Whoever cancels in time gets it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Deposit {
    /// If the session costs less, that is all there is to pay.
    pub amount: Cents,
    pub kept: DepositKept,
}

/// What one person does with someone they have never had before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NewClients {
    AtOnce,
    AskFirst,
    /// They take nobody new.
    Closed,
}

/// Minutes that the calendar is blocked around a session. Clients do not see them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Around {
    pub before: u16,
    pub after: u16,
}

impl Around {
    /// All that a session takes, from setting up to clearing away.
    pub fn taken(self, slot: &Slot) -> Interval {
        self.around(slot.starts_at, slot.ends_at)
    }

    /// With the way there and the way back.
    #[must_use]
    pub fn with_travel(self, minutes: u16) -> Self {
        Self {
            before: self.before.saturating_add(minutes),
            after: self.after.saturating_add(minutes),
        }
    }

    fn around(self, starts_at: Timestamp, ends_at: Timestamp) -> Interval {
        Interval {
            start: earlier(starts_at, self.before),
            end: later(ends_at, self.after),
        }
    }
}

/// How one person wants to be booked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TimeRules {
    /// How long before the start it can still be booked.
    #[schemars(range(max = 43_200))]
    pub notice_minutes: u32,
    /// How far ahead it can be booked.
    #[schemars(range(min = 1, max = 365))]
    pub days_ahead: u16,
    /// 5, 10, 15, 20, 30 or 60.
    pub start_every_minutes: u16,
    /// Private sessions on one day. Nothing means as many as fit.
    pub most_a_day: Option<u16>,
    /// Free time between any two things.
    #[schemars(range(max = 480))]
    pub gap_minutes: u16,
    pub new_clients: NewClients,
}

impl Default for TimeRules {
    fn default() -> Self {
        Self {
            notice_minutes: 12 * 60,
            days_ahead: 60,
            start_every_minutes: 30,
            most_a_day: None,
            gap_minutes: 0,
            new_clients: NewClients::AtOnce,
        }
    }
}

const MOST_NOTICE: u32 = 30 * 24 * 60;
const MOST_GAP: u16 = 8 * 60;

impl TimeRules {
    /// The first field with a number that makes no sense.
    pub fn wrong_field(&self) -> Option<&'static str> {
        let checks = [
            ("notice_minutes", self.notice_minutes <= MOST_NOTICE),
            ("days_ahead", (1..=365).contains(&self.days_ahead)),
            (
                "start_every_minutes",
                [5, 10, 15, 20, 30, 60].contains(&self.start_every_minutes),
            ),
            ("most_a_day", self.most_a_day != Some(0)),
            ("gap_minutes", self.gap_minutes <= MOST_GAP),
        ];
        let wrong = checks.into_iter().find(|(_, fits)| !fits);
        wrong.map(|(field, _)| field)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    /// The client has been with this person before.
    Before,
    New,
}

/// One person who gives the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffTimes {
    pub person: Id<Person>,
    pub open: OpenTimes,
    pub rules: TimeRules,
    /// Everything they are taken by, with the time around it.
    pub taken: Vec<Interval>,
    /// How many private sessions they have on a day.
    pub booked: BTreeMap<Date, u16>,
    pub client: Known,
}

/// What a room is taken by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomTimes {
    pub room: Id<Room>,
    pub taken: Vec<Interval>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomNeed {
    None,
    OneOf(Vec<RoomTimes>),
}

/// The same facts fill the calendar that a client sees and check the booking when it is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreeTimeFacts {
    pub minutes: u32,
    pub around: Around,
    pub way: Way,
    pub staff: Vec<StaffTimes>,
    pub rooms: RoomNeed,
    pub zone: Zone,
}

/// The days that are looked at. Both are included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DayRange {
    pub from: Date,
    pub to: Date,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreeTime {
    pub slot: Slot,
    pub staff: Id<Person>,
    pub room: Option<Id<Room>>,
    /// At once, or only when asked.
    pub way: Way,
}

/// Every free time in these days, one for each start, with whoever takes it. Of several people who
/// are free, first comes one who can be booked at once, then who the client had before, then who has
/// the least to do that day.
pub fn free_times(facts: &FreeTimeFacts, days: DayRange, now: Timestamp) -> Vec<FreeTime> {
    let mut found: BTreeMap<Timestamp, (Rank, FreeTime)> = BTreeMap::new();
    for one in &facts.staff {
        let Some(way) = way_for(facts.way, one) else {
            continue;
        };
        for slot in starts(facts, one, days, now) {
            let Ok(room) = free_room(facts, &slot) else {
                continue;
            };
            let rank = rank(one, way, slot.day);
            let is_better = found
                .get(&slot.starts_at)
                .is_none_or(|(best, _)| rank < *best);
            if is_better {
                let time = FreeTime {
                    slot,
                    staff: one.person.clone(),
                    room,
                    way,
                };
                found.insert(slot.starts_at, (rank, time));
            }
        }
    }
    found.into_values().map(|(_, time)| time).collect()
}

/// The lowest goes first.
type Rank = (bool, bool, u16, Id<Person>);

fn rank(one: &StaffTimes, way: Way, day: Date) -> Rank {
    (
        way != Way::AtOnce,
        one.client == Known::New,
        one.booked.get(&day).copied().unwrap_or(0),
        one.person.clone(),
    )
}

/// How this client gets a time with this person. `None`: not at all.
fn way_for(way: Way, one: &StaffTimes) -> Option<Way> {
    match (way, one.client, one.rules.new_clients) {
        (Way::StaffOnly, _, _) | (_, Known::New, NewClients::Closed) => None,
        (Way::AskFirst, _, _) | (_, Known::New, NewClients::AskFirst) => Some(Way::AskFirst),
        (Way::AtOnce, Known::Before, _) | (Way::AtOnce, Known::New, NewClients::AtOnce) => {
            Some(Way::AtOnce)
        }
    }
}

/// The times that one person has free.
fn starts(facts: &FreeTimeFacts, one: &StaffTimes, days: DayRange, now: Timestamp) -> Vec<Slot> {
    let rules = &one.rules;
    let today = facts.zone.day(now);
    let last = today.saturating_add(i64::from(rules.days_ahead).days());
    let earliest = later_by(now, i64::from(rules.notice_minutes));
    let taken = merge(&one.taken);
    let mut free = Vec::new();
    for day in days_between(days.from.max(today), days.to.min(last)) {
        let booked = one.booked.get(&day).copied().unwrap_or(0);
        if rules.most_a_day.is_some_and(|most| booked >= most) {
            continue;
        }
        for hours in one.open.on(day) {
            let end = hours.end_on(day, &facts.zone);
            free.extend(
                hours
                    .starts(facts.minutes, rules.start_every_minutes)
                    // A time that the clock skips or shows twice is not offered.
                    .filter_map(|time| slot(&facts.zone, day, time, facts.minutes).ok())
                    .filter(|slot| end.is_some_and(|end| slot.ends_at <= end))
                    .filter(|slot| slot.starts_at >= earliest)
                    .filter(|slot| is_free(&taken, with_gap(facts.around.taken(slot), rules))),
            );
        }
    }
    free
}

fn days_between(from: Date, to: Date) -> impl Iterator<Item = Date> {
    from.series(1.days()).take_while(move |day| *day <= to)
}

fn with_gap(needed: Interval, rules: &TimeRules) -> Interval {
    Interval {
        start: earlier(needed.start, rules.gap_minutes),
        end: later(needed.end, rules.gap_minutes),
    }
}

/// `taken` is sorted, and nothing in it overlaps.
fn is_free(taken: &[Interval], needed: Interval) -> bool {
    let next = taken.partition_point(|one| one.end <= needed.start);
    taken.get(next).is_none_or(|one| one.start >= needed.end)
}

struct AllTaken;

/// `None`: no room is needed.
fn free_room(facts: &FreeTimeFacts, slot: &Slot) -> Result<Option<Id<Room>>, AllTaken> {
    let RoomNeed::OneOf(rooms) = &facts.rooms else {
        return Ok(None);
    };
    let needed = facts.around.taken(slot);
    let free = rooms
        .iter()
        .find(|room| is_free(&merge(&room.taken), needed));
    free.map(|room| Some(room.room.clone())).ok_or(AllTaken)
}

fn earlier(at: Timestamp, minutes: u16) -> Timestamp {
    let by = SignedDuration::from_mins(i64::from(minutes));
    at.checked_sub(by).unwrap_or(Timestamp::MIN)
}

fn later(at: Timestamp, minutes: u16) -> Timestamp {
    later_by(at, i64::from(minutes))
}

fn later_by(at: Timestamp, minutes: i64) -> Timestamp {
    let by = SignedDuration::from_mins(minutes);
    at.checked_add(by).unwrap_or(Timestamp::MAX)
}

/// The closest free times to one that is gone, by time.
pub fn closest(times: Vec<FreeTime>, to: Timestamp, most: usize) -> Vec<FreeTime> {
    let mut times = times;
    times.sort_by_key(|time| time.slot.starts_at.duration_since(to).abs());
    times.truncate(most);
    times.sort_by_key(|time| time.slot.starts_at);
    times
}
