//! Whether the work of a person fits their next weeks, and what could go to another day if not. It only
//! suggests: a person moves the tasks.

use std::cmp::Reverse;

use jiff::civil::Date;

use crate::board::Priority;
use crate::id::{Id, Task};
use crate::time_card::{Week, after};

/// Tasks are moved out of so many weeks, from this one on.
pub const WEEKS: usize = 4;
/// So many are known, so that what is moved finds room.
pub const WEEKS_KNOWN: usize = 6;

/// A task with a last day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub task: Id<Task>,
    pub due_on: Date,
    /// What is left to do of it.
    pub minutes: u32,
    pub priority: Priority,
    /// Whether nobody has begun it yet.
    pub is_free: bool,
    /// The last day of its project.
    pub not_after: Option<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub task: Id<Task>,
    pub from: Date,
    /// `None` where no week has room. Then it can wait in the backlog.
    pub to: Option<Date>,
}

/// Which of the weeks from this one on a day is in. What is late counts for this week. `None` after the
/// last one that is known.
fn place(day: Date, this_week: Week) -> Option<usize> {
    (0..WEEKS_KNOWN).find(|weeks| day <= later(this_week, *weeks).sunday())
}

fn later(week: Week, weeks: usize) -> Week {
    let days = i32::try_from(weeks).unwrap_or(0).saturating_mul(7);
    Week::of(after(week.monday(), days))
}

/// How much is due in each week.
pub fn loads(today: Date, works: &[Work]) -> [u32; WEEKS_KNOWN] {
    let mut loads = [0; WEEKS_KNOWN];
    for work in works {
        add(
            &mut loads,
            place(work.due_on, Week::of(today)),
            work.minutes,
        );
    }
    loads
}

fn add(loads: &mut [u32; WEEKS_KNOWN], place: Option<usize>, minutes: u32) {
    if let Some(load) = place.and_then(|place| loads.get_mut(place)) {
        *load = load.saturating_add(minutes);
    }
}

/// The same day of the first later week that has room for it.
fn with_room(
    work: &Work,
    from: usize,
    (this_week, rooms): (Week, &[u32; WEEKS_KNOWN]),
    loads: &[u32; WEEKS_KNOWN],
) -> Option<(usize, Date)> {
    let into = i32::from(work.due_on.weekday().to_monday_zero_offset());
    let weeks = rooms.iter().zip(loads).enumerate();
    let free = weeks
        .skip(from.saturating_add(1))
        .find(|(_, (room, load))| load.saturating_add(work.minutes) <= **room);
    let place = free?.0;
    let day = after(later(this_week, place).monday(), into);
    work.not_after
        .is_none_or(|last| day <= last)
        .then_some((place, day))
}

/// What can leave a week, the least important first, and of those what is due last.
fn movable(works: &[Work], place: usize, this_week: Week) -> Vec<&Work> {
    let mut found: Vec<_> = works
        .iter()
        .filter(|work| {
            work.is_free && work.minutes > 0 && self::place(work.due_on, this_week) == Some(place)
        })
        .collect();
    found.sort_by_key(|work| {
        let order = match work.priority {
            Priority::Low => 0,
            Priority::Medium => 1,
            Priority::High => 2,
        };
        (order, Reverse(work.due_on), work.task.clone())
    });
    found
}

/// What could go to another day, so that each week holds no more than its room. Tasks are taken out one
/// by one until it fits. What finds room nowhere may wait, unless it is urgent or its project needs it.
pub fn suggest(today: Date, rooms: &[u32; WEEKS_KNOWN], works: &[Work]) -> Vec<Suggestion> {
    let this_week = Week::of(today);
    let mut loads = loads(today, works);
    let mut found = Vec::new();
    for (place, room) in rooms.iter().enumerate().take(WEEKS) {
        let candidates = movable(works, place, this_week);
        let mut stay = Vec::new();
        for work in candidates {
            if !is_over(&loads, place, *room) {
                break;
            }
            let Some((to, day)) = with_room(work, place, (this_week, rooms), &loads) else {
                stay.push(work);
                continue;
            };
            add(&mut loads, Some(to), work.minutes);
            take(&mut loads, place, work.minutes);
            found.push(suggestion(work, Some(day)));
        }
        for work in stay {
            let may_wait = work.priority != Priority::High && work.not_after.is_none();
            if may_wait && is_over(&loads, place, *room) {
                take(&mut loads, place, work.minutes);
                found.push(suggestion(work, None));
            }
        }
    }
    found
}

fn suggestion(work: &Work, to: Option<Date>) -> Suggestion {
    Suggestion {
        task: work.task.clone(),
        from: work.due_on,
        to,
    }
}

fn is_over(loads: &[u32; WEEKS_KNOWN], place: usize, room: u32) -> bool {
    loads.get(place).is_some_and(|load| *load > room)
}

fn take(loads: &mut [u32; WEEKS_KNOWN], place: usize, minutes: u32) {
    if let Some(load) = loads.get_mut(place) {
        *load = load.saturating_sub(minutes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEDNESDAY: Date = Date::constant(2027, 1, 6);

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn work(number: u8, due_on: &str, minutes: u32) -> Work {
        Work {
            task: Id::example(number),
            due_on: day(due_on),
            minutes,
            priority: Priority::Medium,
            is_free: true,
            not_after: None,
        }
    }

    fn found(rooms: [u32; WEEKS_KNOWN], works: &[Work]) -> Vec<(Id<Task>, Option<Date>)> {
        let all = suggest(WEDNESDAY, &rooms, works).into_iter();
        all.map(|one| (one.task, one.to)).collect()
    }

    #[test]
    fn nothing_moves_where_all_fits() {
        let works = [work(1, "2027-01-04", 60), work(2, "2027-01-10", 60)];
        assert_eq!(found([120; WEEKS_KNOWN], &works), []);
        // What is late counts too.
        assert_eq!(loads(WEDNESDAY, &works), [120, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn the_least_important_goes_to_the_same_day_of_a_week_with_room() {
        let works = [
            Work {
                priority: Priority::Low,
                ..work(1, "2027-01-07", 60)
            },
            work(2, "2027-01-08", 60),
            // The next week is full already.
            work(3, "2027-01-12", 100),
        ];
        let to = Some(day("2027-01-21"));
        assert_eq!(found([100; WEEKS_KNOWN], &works), [(Id::example(1), to)]);
        let latest = [work(1, "2027-01-07", 60), work(2, "2027-01-08", 60)];
        let to = Some(day("2027-01-15"));
        assert_eq!(found([100; WEEKS_KNOWN], &latest), [(Id::example(2), to)]);
    }

    #[test]
    fn what_was_begun_or_ends_with_its_project_stays() {
        let begun = Work {
            is_free: false,
            ..work(1, "2027-01-07", 60)
        };
        let last = Work {
            not_after: Some(day("2027-01-09")),
            ..work(2, "2027-01-07", 60)
        };
        assert_eq!(found([30; WEEKS_KNOWN], &[begun, last]), []);
    }

    #[test]
    fn what_fits_nowhere_may_wait_unless_it_is_urgent() {
        let urgent = Work {
            priority: Priority::High,
            ..work(1, "2027-01-07", 60)
        };
        let works = [urgent, work(2, "2027-01-07", 60)];
        assert_eq!(found([10; WEEKS_KNOWN], &works), [(Id::example(2), None)]);
    }

    #[test]
    fn what_was_moved_takes_room_there() {
        let works = [work(1, "2027-01-07", 60), work(2, "2027-01-07", 60)];
        let to = |day: &str| Some(self::day(day));
        let rooms = [0, 60, 60, 60, 60, 60];
        let expected = [
            (Id::example(1), to("2027-01-14")),
            (Id::example(2), to("2027-01-21")),
        ];
        assert_eq!(found(rooms, &works), expected);
        // Nobody is asked about what is far away.
        let far = [work(1, "2027-02-10", 60)];
        assert_eq!(found([0; WEEKS_KNOWN], &far), []);
    }
}
