//! When in the coming days someone works on their tasks: blocks of time between all else that they
//! have. What stands already stays where it is, unless it is in the way.

use jiff::civil::{Date, Time, Weekday};
use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{Id, Task};
use crate::looks::As;
use crate::zone::Zone;

const QUARTER: i64 = 15;
/// Shorter ones are worth nothing, longer ones tire.
const SHORTEST: i64 = 30;
const LONGEST: i64 = 90;
/// Between a block and what comes after it.
const BREAK: i64 = 15;
/// Of the free time of a day, so much in a hundred is planned. The rest is for what comes up.
const PLANNED: i64 = 70;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
}

impl Span {
    pub fn minutes(self) -> i64 {
        self.ends_at.duration_since(self.starts_at).as_mins().max(0)
    }

    pub fn meets(self, other: Self) -> bool {
        self.starts_at < other.ends_at && other.starts_at < self.ends_at
    }

    fn holds(self, other: Self) -> bool {
        self.starts_at <= other.starts_at && other.ends_at <= self.ends_at
    }

    /// With so many minutes more on each side.
    #[must_use]
    pub fn wider(self, minutes: i64) -> Self {
        Self {
            starts_at: later(self.starts_at, minutes.saturating_neg()),
            ends_at: later(self.ends_at, minutes),
        }
    }
}

/// When someone works on tasks, on the clock of the studio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkHours {
    /// 1 for Monday to 7 for Sunday.
    #[schemars(length(min = 1, max = 7), inner(range(min = 1, max = 7)))]
    pub days: Vec<i8>,
    #[schemars(with = "As<Time>")]
    pub from: Time,
    #[schemars(with = "As<Time>")]
    pub until: Time,
}

impl Default for WorkHours {
    /// What most offices keep, for who said nothing yet.
    fn default() -> Self {
        Self {
            days: vec![1, 2, 3, 4, 5],
            from: Time::constant(9, 0, 0, 0),
            until: Time::constant(17, 0, 0, 0),
        }
    }
}

impl WorkHours {
    /// The field that says something impossible.
    pub fn wrong(&self) -> Option<&'static str> {
        let is_day = |day: &i8| Weekday::from_monday_one_offset(*day).is_ok();
        let mut days = self.days.clone();
        days.sort_unstable();
        days.dedup();
        if days.is_empty() || days.len() != self.days.len() || !days.iter().all(is_day) {
            return Some("days");
        }
        (self.from >= self.until).then_some("until")
    }

    /// The hours of one day. `None` for a day without any.
    fn on(&self, day: Date, zone: &Zone) -> Option<Span> {
        let is_on = self.days.contains(&day.weekday().to_monday_one_offset());
        let span = Span {
            starts_at: zone.end_at(day, self.from)?,
            ends_at: zone.end_at(day, self.until)?,
        };
        is_on.then_some(span)
    }
}

/// A task that wants time. The more urgent comes first in a list of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wish {
    pub task: Id<Task>,
    /// What is still to be done of it.
    pub minutes: i64,
    /// It cannot begin before.
    pub from: Timestamp,
    /// When it has to be done.
    pub until: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub task: Id<Task>,
    pub span: Span,
    /// The person put it there, so it is not for us to move.
    pub is_fixed: bool,
}

/// What a person can work with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Days {
    pub now: Timestamp,
    /// The hours of each day that is planned.
    pub hours: Vec<Span>,
    /// What they do else, with the time around it.
    pub taken: Vec<Span>,
}

impl Days {
    /// From now to the last day.
    pub fn new(hours: &WorkHours, zone: &Zone, now: Timestamp, last: Date) -> Self {
        let days = zone.day(now).series(jiff::Span::new().days(1));
        let days = days.take_while(|day| *day <= last);
        Self {
            now,
            hours: days.filter_map(|day| hours.on(day, zone)).collect(),
            taken: Vec::new(),
        }
    }
}

/// One day: what is free, and how much of it may still be planned.
struct Day {
    free: Vec<Span>,
    room: i64,
}

fn later(at: Timestamp, minutes: i64) -> Timestamp {
    let by = SignedDuration::from_mins(minutes);
    at.checked_add(by).unwrap_or(at)
}

/// The next quarter of an hour.
fn on_quarter(at: Timestamp) -> Timestamp {
    let long = QUARTER.saturating_mul(60);
    let over = at.as_second().rem_euclid(long);
    let is_exact = over == 0 && at.subsec_nanosecond() == 0;
    let more = if is_exact {
        0
    } else {
        long.saturating_sub(over)
    };
    Timestamp::from_second(at.as_second().saturating_add(more)).unwrap_or(at)
}

fn whole_quarters(minutes: i64) -> i64 {
    minutes.div_euclid(QUARTER).saturating_mul(QUARTER)
}

fn sum(spans: &[Span]) -> i64 {
    spans.iter().map(|span| span.minutes()).sum()
}

/// What is left of these once something else is there.
fn without(free: &[Span], taken: Span) -> Vec<Span> {
    let parts = free.iter().flat_map(|one| {
        let before = Span {
            starts_at: one.starts_at,
            ends_at: one.ends_at.min(taken.starts_at),
        };
        let after = Span {
            starts_at: one.starts_at.max(taken.ends_at),
            ends_at: one.ends_at,
        };
        [before, after]
    });
    parts.filter(|part| part.starts_at < part.ends_at).collect()
}

fn day(hours: Span, days: &Days, stays: &[Block]) -> Day {
    let ahead = Span {
        starts_at: hours.starts_at.max(days.now),
        ends_at: hours.ends_at,
    };
    let mut free = days
        .taken
        .iter()
        .fold(vec![hours], |free, taken| without(&free, *taken));
    let own = stays.iter().map(|block| block.span);
    let own: Vec<Span> = own.filter(|span| hours.meets(*span)).collect();
    // Of the whole day, so that the evening does not fill up with what the morning kept free.
    let most = sum(&free).saturating_mul(PLANNED).div_euclid(100);
    let past = Span {
        starts_at: Timestamp::MIN,
        ends_at: ahead.starts_at,
    };
    free = own
        .iter()
        .map(|span| span.wider(BREAK))
        .chain([past])
        .fold(free, |free, taken| without(&free, taken));
    Day {
        free,
        room: most.saturating_sub(sum(&own)).max(0),
    }
}

/// How long the next block is, of what is left to do and what fits. `None` for too little.
fn length(left: i64, fits: i64) -> Option<i64> {
    let needs = whole_quarters(left.saturating_add(QUARTER.saturating_sub(1)));
    let most = whole_quarters(fits).min(LONGEST);
    if needs <= most {
        return Some(needs);
    }
    // Rather a shorter one now than a rest that is too short.
    let rest = needs.saturating_sub(most);
    let most = if rest < SHORTEST {
        needs.saturating_sub(SHORTEST).min(most)
    } else {
        most
    };
    (most >= SHORTEST).then_some(most)
}

/// The first block of this day that fits a task before `until`.
fn first(day: &Day, wish: &Wish, until: Timestamp) -> Option<Span> {
    day.free.iter().find_map(|gap| {
        let starts_at = on_quarter(gap.starts_at.max(wish.from));
        let fits = Span {
            starts_at,
            ends_at: gap.ends_at.min(until),
        };
        let long = length(wish.minutes, fits.minutes().min(day.room))?;
        Some(Span {
            starts_at,
            ends_at: later(starts_at, long),
        })
    })
}

/// Blocks for one task, and what is left of it.
fn fill(days: &mut [Day], wish: &mut Wish, until: Timestamp) -> Vec<Block> {
    let mut blocks = Vec::new();
    for day in days {
        while wish.minutes > 0
            && let Some(span) = first(day, wish, until)
        {
            day.free = without(&day.free, span.wider(BREAK));
            day.room = day.room.saturating_sub(span.minutes());
            wish.minutes = wish.minutes.saturating_sub(span.minutes());
            blocks.push(Block {
                task: wish.task.clone(),
                span,
                is_fixed: false,
            });
        }
    }
    blocks
}

/// What still has to be placed once these blocks stand.
fn rest(wishes: &[Wish], stays: &[Block]) -> Vec<Wish> {
    let of = |wish: &Wish| {
        let own = stays.iter().filter(|block| block.task == wish.task);
        let placed: i64 = own.map(|block| block.span.minutes()).sum();
        Wish {
            minutes: wish.minutes.saturating_sub(placed),
            ..wish.clone()
        }
    };
    wishes.iter().map(of).collect()
}

fn placed(days: &Days, wishes: &[Wish], stays: Vec<Block>) -> Vec<Block> {
    let mut free: Vec<Day> = days
        .hours
        .iter()
        .map(|one| day(*one, days, &stays))
        .collect();
    let mut left = rest(wishes, &stays);
    let mut blocks = stays;
    // First all that can still be done in time. What cannot is done after that, rather than never.
    for wish in &mut left {
        let until = wish.until;
        blocks.extend(fill(&mut free, wish, until));
    }
    for wish in &mut left {
        blocks.extend(fill(&mut free, wish, Timestamp::MAX));
    }
    blocks.sort_by_key(|block| block.span);
    blocks
}

/// How many minutes are not done in time.
fn short(wishes: &[Wish], blocks: &[Block]) -> i64 {
    let of = |wish: &Wish| {
        let in_time = |block: &&Block| block.task == wish.task && block.span.ends_at <= wish.until;
        let done: i64 = blocks
            .iter()
            .filter(in_time)
            .map(|one| one.span.minutes())
            .sum();
        wish.minutes.saturating_sub(done).max(0)
    };
    wishes.iter().map(of).sum()
}

/// Whether a block of ours can stay. One that is under way does, whatever comes.
fn can_stay(block: &Block, days: &Days, wishes: &[Wish], there: &[Block]) -> bool {
    let span = block.span;
    let Some(wish) = wishes.iter().find(|wish| wish.task == block.task) else {
        return false;
    };
    let is_free = days.hours.iter().any(|hours| hours.holds(span))
        && !days.taken.iter().any(|taken| taken.meets(span))
        && !there.iter().any(|one| one.is_fixed && one.span.meets(span));
    span.starts_at <= days.now || (is_free && span.starts_at >= wish.from)
}

/// Without the last ones of a task that needs less than it had.
fn enough(wishes: &[Wish], blocks: Vec<Block>) -> Vec<Block> {
    let mut left = wishes.to_vec();
    let (fixed, mut ours): (Vec<_>, Vec<_>) = blocks.into_iter().partition(|one| one.is_fixed);
    ours.sort_by_key(|block| block.span);
    let mut stays = Vec::new();
    for block in fixed.into_iter().chain(ours) {
        let wish = left.iter_mut().find(|wish| wish.task == block.task);
        let is_needed = wish.as_ref().is_some_and(|wish| wish.minutes > 0);
        if let Some(wish) = wish {
            wish.minutes = wish.minutes.saturating_sub(block.span.minutes());
        }
        if block.is_fixed || is_needed {
            stays.push(block);
        }
    }
    stays
}

/// The blocks as they should be. What stands stays, unless all could be done in better time without
/// it. What the person put somewhere always stays.
pub fn plan(days: &Days, wishes: &[Wish], there: &[Block]) -> Vec<Block> {
    let is_kept = |block: &&Block| block.is_fixed || can_stay(block, days, wishes, there);
    let stays: Vec<Block> = there.iter().filter(is_kept).cloned().collect();
    let kept = placed(days, wishes, enough(wishes, stays.clone()));
    let is_firm = |block: &Block| block.is_fixed || block.span.starts_at <= days.now;
    let firm = stays.into_iter().filter(is_firm).collect();
    let anew = placed(days, wishes, enough(wishes, firm));
    if short(wishes, &anew) < short(wishes, &kept) {
        anew
    } else {
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        format!("2027-01-{text}:00-05:00").parse().unwrap()
    }

    fn span(from: &str, until: &str) -> Span {
        Span {
            starts_at: at(from),
            ends_at: at(until),
        }
    }

    fn wish(number: u8, minutes: i64, until: &str) -> Wish {
        Wish {
            task: Id::example(number),
            minutes,
            from: at("01T00:00"),
            until: at(until),
        }
    }

    fn block(number: u8, from: &str, until: &str, is_fixed: bool) -> Block {
        Block {
            task: Id::example(number),
            span: span(from, until),
            is_fixed,
        }
    }

    /// From Tuesday the 5th at nine to the Thursday after it.
    fn days(now: &str, taken: &[(&str, &str)]) -> Days {
        let zone = "America/New_York".parse().unwrap();
        let last = Date::constant(2027, 1, 7);
        let taken = taken.iter().map(|(from, until)| span(from, until));
        Days {
            taken: taken.collect(),
            ..Days::new(&WorkHours::default(), &zone, at(now), last)
        }
    }

    fn said(blocks: &[Block]) -> Vec<String> {
        let zone: Zone = "America/New_York".parse().unwrap();
        let time = |at| zone.time(at).strftime("%H:%M").to_string();
        let one = |block: &Block| {
            let Span { starts_at, ends_at } = block.span;
            let day = zone.day(starts_at).day();
            format!("{day} {}-{}", time(starts_at), time(ends_at))
        };
        blocks.iter().map(one).collect()
    }

    #[test]
    fn work_goes_between_what_is_there_in_pieces() {
        let days = days("05T09:07", &[("05T10:00", "05T12:00")]);
        let blocks = plan(&days, &[wish(1, 200, "05T23:59")], &[]);
        // Nothing of less than half an hour is left over.
        assert_eq!(
            said(&blocks),
            ["5 09:15-10:00", "5 12:00-13:30", "5 13:45-14:55"]
                .map(|one| one.replace("14:55", "15:00"))
        );
    }

    #[test]
    fn a_day_is_never_filled_up() {
        let blocks = plan(&days("05T09:00", &[]), &[wish(1, 2000, "05T23:59")], &[]);
        let first: i64 = blocks
            .iter()
            .filter(|block| block.span.ends_at < at("06T00:00"))
            .map(|block| block.span.minutes())
            .sum();
        // Seven tenths of eight hours.
        assert!((300..=336).contains(&first), "{first}");
    }

    #[test]
    fn what_comes_first_gets_the_first_place_that_is_in_time() {
        let wishes = [wish(1, 60, "05T23:59"), wish(2, 60, "06T23:59")];
        let blocks = plan(&days("05T09:00", &[]), &wishes, &[]);
        assert_eq!(said(&blocks), ["5 09:00-10:00", "5 10:15-11:15"]);
        assert_eq!(blocks[0].task, Id::example(1));
    }

    #[test]
    fn what_stands_stays() {
        let there = [block(1, "06T11:00", "06T12:00", false)];
        let wishes = [wish(1, 60, "06T23:59"), wish(2, 60, "06T23:59")];
        let blocks = plan(&days("05T09:00", &[]), &wishes, &there);
        assert_eq!(said(&blocks), ["5 09:00-10:00", "6 11:00-12:00"]);
        // Nothing changes when nothing changed.
        assert_eq!(plan(&days("05T09:20", &[]), &wishes, &blocks), blocks);
    }

    #[test]
    fn what_is_in_the_way_goes_elsewhere() {
        let there = [
            block(1, "05T11:00", "05T12:00", false),
            block(2, "05T11:00", "05T12:00", true),
        ];
        let wishes = [wish(1, 60, "06T23:59"), wish(2, 60, "06T23:59")];
        // The person knows best where theirs belongs.
        for taken in [&[][..], &[("05T11:30", "05T13:00")]] {
            assert_eq!(
                said(&plan(&days("05T09:00", taken), &wishes, &there)),
                ["5 09:00-10:00", "5 11:00-12:00"]
            );
        }
    }

    #[test]
    fn a_closed_task_has_no_block_and_a_shorter_one_fewer() {
        let there = [
            block(1, "05T10:00", "05T11:00", false),
            block(2, "05T11:15", "05T12:15", false),
            block(2, "05T13:00", "05T14:00", false),
        ];
        let blocks = plan(&days("05T09:00", &[]), &[wish(2, 45, "06T23:59")], &there);
        assert_eq!(said(&blocks), ["5 11:15-12:15"]);
    }

    #[test]
    fn what_became_urgent_takes_the_place_of_what_can_wait() {
        let busy = [("05T10:30", "05T17:00")];
        let days = days("05T08:00", &busy);
        let there = [block(1, "05T09:00", "05T10:00", false)];
        let wishes = [wish(2, 60, "05T23:59"), wish(1, 60, "07T23:59")];
        let blocks = plan(&days, &wishes, &there);
        assert_eq!(said(&blocks), ["5 09:00-10:00", "6 09:00-10:00"]);
        assert_eq!(blocks[0].task, Id::example(2));
    }

    #[test]
    fn what_cannot_be_done_in_time_is_done_later() {
        let days = days("05T09:00", &[("05T09:00", "05T17:00")]);
        let blocks = plan(&days, &[wish(1, 60, "05T23:59")], &[]);
        assert_eq!(said(&blocks), ["6 09:00-10:00"]);
    }

    #[test]
    fn work_under_way_stays_and_nothing_begins_before_its_day() {
        let there = [block(1, "05T09:00", "05T10:00", false)];
        let days = days("05T09:30", &[("05T09:15", "05T09:45")]);
        let late = Wish {
            from: at("07T00:00"),
            ..wish(2, 30, "07T23:59")
        };
        let blocks = plan(&days, &[wish(1, 60, "05T23:59"), late], &there);
        assert_eq!(said(&blocks), ["5 09:00-10:00", "7 09:00-09:30"]);
    }

    #[test]
    fn hours_that_make_no_sense_are_found() {
        let usual = WorkHours::default();
        assert_eq!(usual.wrong(), None);
        for days in [vec![], vec![0], vec![8], vec![1, 1]] {
            assert_eq!(
                WorkHours {
                    days,
                    ..usual.clone()
                }
                .wrong(),
                Some("days")
            );
        }
        let until = usual.from;
        assert_eq!(WorkHours { until, ..usual }.wrong(), Some("until"));
    }
}
