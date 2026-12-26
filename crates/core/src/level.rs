//! Levels of clients, such as "Member" and "Gold". A level opens things for a client, and never
//! gives a permission of staff.

use jiff::civil::Date;

use crate::id::{ClientLevel, Id, PersonLevel};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldLevel {
    pub id: Id<PersonLevel>,
    pub level: Id<ClientLevel>,
    pub name: String,
    /// The higher, the better.
    pub rank: u32,
    /// The last day it counts. `None`: until someone ends it.
    pub last_day: Option<Date>,
}

/// The one that counts today.
pub fn highest(held: &[HeldLevel], today: Date) -> Option<&HeldLevel> {
    held.iter()
        .filter(|held| held.last_day.is_none_or(|last| today <= last))
        .max_by_key(|held| (held.rank, held.last_day.is_none(), held.last_day))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn the_highest_that_is_not_over_counts() {
        let held = |number: u8, rank, last_day| HeldLevel {
            id: Id::example(number),
            level: Id::example(number),
            name: String::new(),
            rank,
            last_day,
        };
        let june = |day| Some(date(2027, 6, day));
        let all = [held(1, 1, None), held(2, 2, june(9)), held(3, 2, june(10))];
        for (day, expected) in [(9, 3), (10, 3), (11, 1)] {
            let found = highest(&all, date(2027, 6, day)).unwrap();
            assert_eq!(found.id, Id::example(expected), "day {day}");
        }
        assert_eq!(highest(&all[1..], date(2027, 6, 11)), None);
    }
}
