//! Packs of visits, bought, used and run out, and whose were over for good.

use std::collections::BTreeSet;

use openmind_core::id::{Pass, PassUse, Person, Product};

use super::*;

#[derive(Clone, Copy)]
enum Good {
    Always,
    Until(Date),
    /// From the first visit on.
    Days(i32),
    Months(i32),
}

pub struct Pack {
    person: u64,
    good: Good,
    /// Without a number, as many as they like.
    visits: Option<usize>,
    /// The lesson, by its number, and the place of the booking in it.
    pub used: Vec<(usize, usize)>,
    /// The day staff took off all that was left.
    emptied: Option<Date>,
}

fn last_good_day(good: Good, first: Option<Date>) -> Option<Date> {
    match good {
        Good::Always => None,
        Good::Until(day) => Some(day),
        Good::Days(days) => Some(first?.checked_add(days.days()).unwrap()),
        Good::Months(months) => Some(first?.checked_add(months.months()).unwrap()),
    }
}

/// Some of the visits of one client that no other pack paid for, the earliest first.
fn visits_for(
    (person, good, most): (u64, Good, usize),
    lessons: &[Lesson],
    paid: &mut BTreeSet<(usize, usize)>,
) -> Vec<(usize, usize)> {
    let mut all = Vec::new();
    for (number, lesson) in lessons.iter().enumerate() {
        let place = lesson.bookings.iter().position(|(who, _)| *who == person);
        all.extend(
            place
                .filter(|place| lesson.bookings[*place].1 == "attended")
                .map(|place| (number, place)),
        );
    }
    all.sort_by_key(|(number, _)| (lessons[*number].day, lessons[*number].hour));
    all.dedup_by_key(|(number, _)| (lessons[*number].day, lessons[*number].hour));
    all.retain(|visit| !paid.contains(visit));
    let first = all.first().map(|(number, _)| lessons[*number].day);
    let last = last_good_day(good, first);
    all.retain(|(number, _)| last.is_none_or(|last| lessons[*number].day <= last));
    all.truncate(most);
    paid.extend(all.iter().copied());
    all
}

pub fn made_up_packs(dice: &mut Dice, lessons: &[Lesson]) -> Vec<Pack> {
    let mut paid = BTreeSet::new();
    let packs = (0..140).map(|_| {
        let person = dice.client(CLIENTS);
        let good = match dice.below(6) {
            0 => Good::Always,
            1 | 2 => Good::Until(dice.day()),
            3 | 4 => Good::Days(dice.pick([10, 30])),
            _ => Good::Months(dice.pick([1, 2])),
        };
        let visits = dice.pick([None, Some(0), Some(1), Some(1), Some(2), Some(3)]);
        let most = visits.unwrap_or(4).min(dice.pick([0, 2, 5]));
        let used = visits_for((person, good, most), lessons, &mut paid);
        let is_left = visits.is_some_and(|visits| used.len() < visits);
        Pack {
            person,
            good,
            visits,
            used,
            emptied: (is_left && dice.below(3) == 0).then(|| dice.day().min(TODAY)),
        }
    });
    packs.collect()
}

const USE: &str = "INSERT INTO entitlement_uses VALUES (?, ?, ?, ?, ?, 0, ?, NULL, ?)";

fn write_pack(tx: &impl Sql, number: u64, pack: &Pack) -> Result<(), DbFault> {
    let pass: Id<Pass> = numbered(number);
    let product: Id<Product> = match pack.good {
        Good::Days(10) => id(11),
        Good::Days(_) => id(12),
        Good::Months(1) => id(13),
        Good::Months(_) => id(14),
        Good::Always | Good::Until(_) => id(10),
    };
    let (from, until) = match pack.good {
        Good::Always => (Some("2026-01-01"), None),
        Good::Until(day) => (Some("2026-01-01"), Some(day.to_string())),
        Good::Days(_) | Good::Months(_) => (None, None),
    };
    tx.run(
        "INSERT INTO entitlements VALUES (?, ?, ?, 'mer_00000000010000000000000000', 'courtesy',
           NULL, ?, 0, ?, ?, 'active', 0)",
        &[
            text(pass.as_str()),
            text(numbered::<Person>(pack.person).as_str()),
            text(product.as_str()),
            pack.visits
                .map(|visits| i64::try_from(visits).unwrap())
                .into(),
            from.into(),
            until.as_deref().into(),
        ],
    )?;
    for (nth, (lesson, place)) in (0..).zip(&pack.used) {
        let lesson = u64::try_from(*lesson).unwrap().saturating_add(1);
        let place = u64::try_from(*place).unwrap();
        let booking: Id<Booking> = numbered(lesson.saturating_mul(10).saturating_add(place));
        let given = [
            text(&use_id(number, nth)),
            text(pass.as_str()),
            text(booking.as_str()),
            1_i64.into(),
            text("booking"),
            worth(number).into(),
            0_i64.into(),
        ];
        tx.run(USE, &given)?;
    }
    empty(tx, number, pack)
}

/// Of each visit with this pack.
pub fn worth(number: u64) -> i64 {
    i64::try_from(number % 40).unwrap().saturating_mul(25)
}

fn use_id(number: u64, nth: u64) -> String {
    numbered::<PassUse>(number.saturating_mul(10).saturating_add(nth)).to_string()
}

fn empty(tx: &impl Sql, number: u64, pack: &Pack) -> Result<(), DbFault> {
    if let Some((day, visits)) = pack.emptied.zip(pack.visits) {
        // Late in the evening, when it is the next day already in Greenwich.
        let zone: openmind_core::zone::Zone = "America/New_York".parse().unwrap();
        let evening = zone
            .end_at(day, jiff::civil::time(21, 0, 0, 0))
            .unwrap()
            .as_millisecond();
        let left = visits.abs_diff(pack.used.len());
        let given = [
            text(&use_id(number, 9)),
            text(numbered::<Pass>(number).as_str()),
            None::<&str>.into(),
            i64::try_from(left).unwrap().into(),
            text("adjustment"),
            0_i64.into(),
            evening.into(),
        ];
        tx.run(USE, &given)?;
    }
    Ok(())
}

pub fn write_packs(tx: &impl Sql, year: &Year) -> Result<(), DbFault> {
    let kinds = [
        (10, r#"{"type":"forever"}"#),
        (11, r#"{"type":"days","count":10}"#),
        (12, r#"{"type":"days","count":30}"#),
        (13, r#"{"type":"months","count":1}"#),
        (14, r#"{"type":"months","count":2}"#),
    ];
    for (number, lasts) in kinds {
        let terms = format!(
            r#"{{"type":"pack","uses":3,"valid":{{"starts":"first_use","lasts":{lasts}}}}}"#
        );
        tx.run(
            "INSERT INTO products VALUES (?, 'mer_00000000010000000000000000', 'pack', '{}', ?,
               'none', NULL, NULL, 1, 1, NULL)",
            &[text(id::<Product>(number).as_str()), text(&terms)],
        )?;
    }
    for (number, pack) in (1..).zip(&year.packs) {
        write_pack(tx, number, pack)?;
    }
    Ok(())
}

#[derive(PartialEq)]
enum End {
    /// It can still be used.
    Open,
    On(Date),
    /// It had no visits when it came here.
    Unknown,
}

impl Year {
    fn end(&self, pack: &Pack) -> End {
        let days: Vec<Date> = pack
            .used
            .iter()
            .map(|(lesson, _)| self.lessons[*lesson].day)
            .collect();
        let last = last_good_day(pack.good, days.first().copied());
        let is_empty = pack.emptied.is_some() || pack.visits == Some(days.len());
        if is_empty {
            let gone = days.last().copied().max(pack.emptied);
            return gone.map_or(End::Unknown, |gone| {
                End::On(last.map_or(gone, |last| last.min(gone)))
            });
        }
        match last {
            Some(last) if last < TODAY => End::On(last),
            _ => End::Open,
        }
    }

    fn outlasts(&self, person: u64, end: Date) -> bool {
        let packs = self.packs.iter().filter(|pack| pack.person == person);
        let has_pack = packs
            .map(|pack| self.end(pack))
            .any(|other| other == End::Open || matches!(other, End::On(day) if day > end));
        let members = self.members.iter();
        has_pack
            || members
                .filter(|member| member.person == person && !member.is_pending)
                .any(|member| member.until.is_none_or(|until| until > end))
    }

    /// Whose last pack was over in these days.
    pub fn lost(&self, studios: &[u8], days: Days) -> BTreeSet<u64> {
        let gone = self.packs.iter().filter(|pack| {
            let last = pack.used.last();
            let studio = last.map(|(lesson, _)| self.lessons[*lesson].studio);
            let studio = studio.or_else(|| home(pack.person));
            let is_here = studio.is_none_or(|studio| studios.contains(&studio));
            let End::On(end) = self.end(pack) else {
                return false;
            };
            is_here && has(days, end) && !self.outlasts(pack.person, end)
        });
        gone.map(|pack| pack.person).collect()
    }
}
