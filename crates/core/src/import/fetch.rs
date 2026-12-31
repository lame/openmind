//! What to ask an old system for when it is read directly, and in which order. Each question is one
//! short piece of work, and what is left to ask is kept with the import, so a reading that was cut
//! short goes on where it was.

use std::collections::BTreeMap;

use jiff::civil::Date;
use jiff::{SignedDuration, Span, Timestamp};
use serde::{Deserialize, Serialize};

use super::columns::Field;
use super::{
    ImportPart, Verdict,
    plan::{Count, Soon},
};
use crate::sign_in::after;

/// Some studios put down who came only days later.
const BACK: i64 = 7;
const AHEAD: i64 = 365;
/// How far back sales are read. The visits and passes of a client are read from their beginning.
const YEARS_OF_SALES: i64 = 10;
const SALES_AT_ONCE: i64 = 91;
/// No studio kept its records in such a system before.
const FIRST_DAY: Date = Date::constant(2001, 1, 1);
const EVERY: SignedDuration = SignedDuration::from_hours(24);
/// Fewer than this may always go by themselves.
const FEW: u32 = 20;
/// How long a notice waits before its class is read by a quick reading.
pub const SOON: SignedDuration = SignedDuration::from_mins(5);
/// How many classes one quick reading asks for, at most.
pub const CLASSES_AT_ONCE: usize = 25;
/// How many questions quick readings ask in one day of a studio.
pub const SOON_A_DAY: u32 = 300;

/// What the old system says of one thing, by field, in its own way of writing.
pub type Told = BTreeMap<Field, String>;

/// Both days are included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Days {
    pub from: Date,
    pub to: Date,
}

/// A class whose bookings are still to be read.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookedClass {
    pub id: String,
    pub day: Date,
    /// What it is and when, for the visits of those who came.
    pub told: Told,
}

/// It names who teaches.
impl std::fmt::Debug for BookedClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "BookedClass({})", self.id)
    }
}

/// One question. `from` counts what came before, for an answer of several pages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Want {
    People {
        from: u32,
    },
    Sessions {
        days: Days,
        from: u32,
    },
    /// These classes, with their places and state, and then their bookings.
    Classes {
        ids: Vec<String>,
        days: Days,
        from: u32,
    },
    Bookings(BookedClass),
    Appointments {
        days: Days,
        from: u32,
    },
    Sales {
        days: Days,
        from: u32,
    },
    /// Of one client, by the id there.
    Passes {
        person: String,
        from: u32,
    },
    Visits {
        person: String,
        days: Days,
        from: u32,
    },
}

impl Want {
    /// The same question, for the page that begins there.
    #[must_use]
    fn at(mut self, next: u32) -> Self {
        match &mut self {
            Self::People { from }
            | Self::Sessions { from, .. }
            | Self::Classes { from, .. }
            | Self::Appointments { from, .. }
            | Self::Sales { from, .. }
            | Self::Passes { from, .. }
            | Self::Visits { from, .. } => *from = next,
            // All of a class come at once.
            Self::Bookings(_) => {}
        }
        self
    }
}

/// What is asked of each client alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfEach {
    Passes,
    Visits(Days),
}

/// Of which clients.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Whom {
    All,
    /// Those of whom this reading found a booking or a sale.
    Met,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Errand {
    Ask(Want),
    Each {
        of: OfEach,
        whom: Whom,
        /// The last one who was asked for.
        after: Option<String>,
    },
    /// Some months after the other, so no answer has too many pages.
    SalesSince(Days),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FetchKind {
    /// All there is.
    Whole,
    /// What may have changed since the last one.
    News,
    /// Only some classes, for the notices that spoke of them.
    Classes,
}

/// How far a reading is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fetch {
    pub kind: FetchKind,
    /// Nobody asked for it, and nothing waited for a person, so what it finds comes over by itself.
    pub by_itself: bool,
    /// How many questions were asked. The other company may count them too.
    pub asked: u32,
    /// When this reading began. `None` for one kept before it was written down.
    #[serde(default)]
    pub began_at: Option<Timestamp>,
    /// Of which classes the bookings were answered.
    #[serde(default)]
    pub read: Vec<String>,
    /// The next one is the last.
    to_do: Vec<Errand>,
}

fn days_after(day: Date, days: i64) -> Date {
    let end = if days < 0 { Date::MIN } else { Date::MAX };
    let span = Span::new().try_days(days);
    span.and_then(|span| day.checked_add(span)).unwrap_or(end)
}

fn years_before(day: Date, years: i64) -> Date {
    let span = Span::new().try_years(years);
    let before = span.and_then(|span| day.checked_sub(span));
    before.unwrap_or(FIRST_DAY)
}

/// The classes of these days are read with their bookings.
fn around(from: Date, today: Date) -> Days {
    Days {
        from,
        to: days_after(today, AHEAD),
    }
}

impl Fetch {
    /// Of everything. The visits of long ago come from each client, and those of the last days from
    /// the classes.
    pub fn whole(today: Date) -> Self {
        let from = days_after(today, -BACK);
        let before = Days {
            from: FIRST_DAY,
            to: days_after(from, -1),
        };
        let sales = Days {
            from: years_before(today, YEARS_OF_SALES),
            to: today,
        };
        let each = |of| Errand::Each {
            of,
            whom: Whom::All,
            after: None,
        };
        let mut to_do = vec![each(OfEach::Visits(before)), each(OfEach::Passes)];
        to_do.extend(Self::first(around(from, today), sales));
        Self {
            kind: FetchKind::Whole,
            by_itself: false,
            asked: 0,
            began_at: None,
            read: Vec::new(),
            to_do,
        }
    }

    /// Of what may have changed since the last reading.
    pub fn news(today: Date, last: Date) -> Self {
        // One that did not work for a while leaves no gap.
        let from = days_after(today, -BACK).min(days_after(last, -1));
        let sales = Days { from, to: today };
        let mut to_do = vec![Errand::Each {
            of: OfEach::Passes,
            whom: Whom::Met,
            after: None,
        }];
        to_do.extend(Self::first(around(from, today), sales));
        Self {
            kind: FetchKind::News,
            by_itself: false,
            asked: 0,
            began_at: None,
            read: Vec::new(),
            to_do,
        }
    }

    /// Only these classes, with their bookings.
    pub fn classes(ids: Vec<String>, days: Days) -> Self {
        Self {
            kind: FetchKind::Classes,
            by_itself: false,
            asked: 0,
            began_at: None,
            read: Vec::new(),
            to_do: vec![Errand::Ask(Want::Classes { ids, days, from: 0 })],
        }
    }

    fn first(classes: Days, sales: Days) -> [Errand; 4] {
        [
            Errand::SalesSince(sales),
            Errand::Ask(Want::Appointments {
                days: classes,
                from: 0,
            }),
            Errand::Ask(Want::Sessions {
                days: classes,
                from: 0,
            }),
            Errand::Ask(Want::People { from: 0 }),
        ]
    }

    pub fn next(&self) -> Option<&Errand> {
        self.to_do.last()
    }

    /// After an answer: what it leads to comes first, then its next page.
    #[must_use]
    pub fn answered(mut self, next: Option<u32>, booked: Vec<BookedClass>) -> Self {
        self.asked = self.asked.saturating_add(1);
        if let Some(Errand::Ask(want)) = self.to_do.pop() {
            if let Want::Bookings(class) = &want {
                self.read.push(class.id.clone());
            }
            if let Some(next) = next {
                self.to_do.push(Errand::Ask(want.at(next)));
            }
        }
        let booked = booked.into_iter().rev();
        let booked = booked.map(|class| Errand::Ask(Want::Bookings(class)));
        self.to_do.extend(booked);
        self
    }

    /// After an answer to `Want::Classes`: every class that the answer named and that has no
    /// bookings to ask for is answered too.
    #[must_use]
    pub fn answered_named(
        mut self,
        next: Option<u32>,
        named: &[String],
        booked: Vec<BookedClass>,
    ) -> Self {
        let is_classes = matches!(self.next(), Some(Errand::Ask(Want::Classes { .. })));
        if is_classes {
            for id in named_without_bookings(named, &booked) {
                push_once(&mut self.read, id);
            }
        }
        self.answered(next, booked)
    }

    /// Asks for the next client. `None`: there is no other.
    #[must_use]
    pub fn of_client(mut self, person: Option<String>) -> Self {
        let Some(Errand::Each { of, whom, .. }) = self.to_do.pop() else {
            return self;
        };
        let Some(person) = person else {
            return self;
        };
        self.to_do.push(Errand::Each {
            of,
            whom,
            after: Some(person.clone()),
        });
        self.to_do.push(Errand::Ask(match of {
            OfEach::Passes => Want::Passes { person, from: 0 },
            OfEach::Visits(days) => Want::Visits {
                person,
                days,
                from: 0,
            },
        }));
        self
    }

    /// Asks for the sales of the next months.
    #[must_use]
    pub fn of_months(mut self) -> Self {
        let Some(Errand::SalesSince(days)) = self.to_do.pop() else {
            return self;
        };
        let to = days_after(days.from, SALES_AT_ONCE - 1).min(days.to);
        if to < days.to {
            let from = days_after(to, 1);
            self.to_do
                .push(Errand::SalesSince(Days { from, to: days.to }));
        }
        let days = Days { to, ..days };
        self.to_do.push(Errand::Ask(Want::Sales { days, from: 0 }));
        self
    }

    /// The parts of which this reading has everything. What an earlier one had of them besides is
    /// gone there.
    pub fn covers(&self) -> &'static [ImportPart] {
        use ImportPart as P;
        match self.kind {
            FetchKind::Whole => &[
                P::People,
                P::Passes,
                P::Sessions,
                P::Bookings,
                P::Appointments,
                P::PastVisits,
                P::PastSales,
            ],
            FetchKind::News => &[
                P::People,
                P::Sessions,
                P::Bookings,
                P::Appointments,
                P::PastVisits,
                P::PastSales,
            ],
            FetchKind::Classes => &[],
        }
    }
}

/// The days that a reading looks back over, around today.
pub fn around_today(today: Date) -> Days {
    around(days_after(today, -BACK), today)
}

/// Whether a class on this day is older than the days that a daily reading looks back.
pub fn is_too_old(day: Date, today: Date) -> bool {
    day < days_after(today, -BACK)
}

/// How many classes may be asked for now. One question for the list and one for each class must fit
/// in what is left of the day, and at most `CLASSES_AT_ONCE`. A new day starts at zero.
pub fn classes_to_ask(soon: Option<&Soon>, today: Date) -> usize {
    let asked = soon
        .filter(|soon| soon.day == today)
        .map_or(0, |soon| soon.asked);
    let left = SOON_A_DAY.saturating_sub(asked).saturating_sub(1);
    usize::try_from(left)
        .unwrap_or(usize::MAX)
        .min(CLASSES_AT_ONCE)
}

/// Adds it when it is not there yet.
fn push_once(read: &mut Vec<String>, id: String) {
    if !read.contains(&id) {
        read.push(id);
    }
}

/// The classes that a quick answer named and that have no bookings to ask for.
#[must_use]
pub fn named_without_bookings(named: &[String], booked: &[BookedClass]) -> Vec<String> {
    let mut read = Vec::new();
    for id in named {
        let is_booked = booked.iter().any(|class| class.id == *id);
        if !is_booked && !read.contains(id) {
            read.push(id.clone());
        }
    }
    read
}

pub fn is_due(last: Timestamp, now: Timestamp) -> bool {
    after(last, EVERY) <= now
}

/// Whether so much is gone all at once that a person should look first. An old system that answers
/// too little must not empty the studio.
pub fn loses_too_much(counts: &[Count], missed: &BTreeMap<ImportPart, u32>) -> bool {
    ImportPart::ALL.iter().any(|part| {
        let of_part = counts.iter().filter(|count| count.part == *part);
        // What is over goes by the way, and is no part of what was still to come.
        let still = of_part.filter(|count| !matches!(count.verdict, Verdict::Gone | Verdict::Over));
        let gone = missed.get(part).copied().unwrap_or_default();
        let all = still.fold(gone, |rows, count| rows.saturating_add(count.rows));
        gone > FEW && gone.saturating_mul(5) > all
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: Date = Date::constant(2027, 1, 10);

    fn class(id: &str) -> BookedClass {
        BookedClass {
            id: id.to_owned(),
            day: TODAY,
            told: Told::new(),
        }
    }

    fn ask(fetch: &Fetch) -> Want {
        match fetch.next() {
            Some(Errand::Ask(want)) => want.clone(),
            other => panic!("{other:?}"),
        }
    }

    fn days(from: &str, to: &str) -> Days {
        Days {
            from: from.parse().unwrap(),
            to: to.parse().unwrap(),
        }
    }

    /// After one answer without another page.
    fn heard(fetch: Fetch) -> Fetch {
        fetch.answered(None, vec![])
    }

    #[test]
    fn everyone_comes_first_and_the_bookings_of_a_page_before_the_next() {
        let mut fetch = Fetch::whole(TODAY);
        assert_eq!(ask(&fetch), Want::People { from: 0 });
        fetch = fetch.answered(Some(200), vec![]);
        assert_eq!(ask(&fetch), Want::People { from: 200 });
        fetch = heard(fetch);
        let days = days("2027-01-03", "2028-01-10");
        assert_eq!(ask(&fetch), Want::Sessions { days, from: 0 });
        fetch = fetch.answered(Some(100), vec![class("7"), class("8")]);
        for id in ["7", "8"] {
            assert_eq!(ask(&fetch), Want::Bookings(class(id)));
            fetch = heard(fetch);
        }
        assert_eq!(ask(&fetch), Want::Sessions { days, from: 100 });
        fetch = heard(fetch);
        assert_eq!(ask(&fetch), Want::Appointments { days, from: 0 });
        assert_eq!(fetch.asked, 6);
    }

    /// Until what comes after the sales, with the days of each question about them.
    fn past_the_sales() -> (Fetch, Vec<Days>) {
        // Clients, classes, private sessions.
        let mut fetch = heard(heard(heard(Fetch::whole(TODAY))));
        let mut asked = Vec::new();
        while matches!(fetch.next(), Some(Errand::SalesSince(_))) {
            fetch = fetch.of_months();
            if let Want::Sales { days, .. } = ask(&fetch) {
                asked.push(days);
            }
            fetch = heard(fetch);
        }
        (fetch, asked)
    }

    #[test]
    fn sales_are_asked_some_months_at_a_time_without_a_gap() {
        let (_, asked) = past_the_sales();
        assert_eq!(asked.len(), 41);
        assert_eq!(asked[0].from, "2017-01-10".parse().unwrap());
        assert_eq!(asked[40].to, TODAY);
        assert!(
            asked
                .windows(2)
                .all(|two| two[0].to.tomorrow().unwrap() == two[1].from)
        );
    }

    #[test]
    fn then_each_client_is_asked_for_passes_and_visits() {
        let (mut fetch, _) = past_the_sales();
        for person in ["1", "2"].map(str::to_owned) {
            fetch = fetch.of_client(Some(person.clone()));
            assert_eq!(ask(&fetch), Want::Passes { person, from: 0 });
            fetch = heard(fetch);
        }
        fetch = fetch.of_client(None).of_client(Some("1".to_owned()));
        let Want::Visits { days, .. } = ask(&fetch) else {
            panic!()
        };
        assert_eq!(days.to, "2027-01-02".parse().unwrap());
        fetch = heard(fetch).of_client(None);
        assert_eq!(fetch.next(), None);
    }

    #[test]
    fn the_news_reach_back_to_the_last_reading() {
        let from = |last: &str| {
            let fetch = Fetch::news(TODAY, last.parse().unwrap()).answered(None, vec![]);
            let Want::Sessions { days, .. } = ask(&fetch) else {
                panic!()
            };
            days.from.to_string()
        };
        assert_eq!(from("2027-01-09"), "2027-01-03");
        assert_eq!(from("2026-12-20"), "2026-12-19");
        assert!(
            !Fetch::news(TODAY, TODAY)
                .covers()
                .contains(&ImportPart::Passes)
        );
    }

    #[test]
    fn an_old_system_that_forgets_much_is_looked_at_first() {
        let count = |verdict, rows| Count {
            part: ImportPart::Bookings,
            verdict,
            rows,
            troubled: 0,
        };
        let lost = |gone, same| {
            loses_too_much(
                &[count(Verdict::Gone, 500), count(Verdict::Same, same)],
                &BTreeMap::from([(ImportPart::Bookings, gone)]),
            )
        };
        assert!(!lost(20, 0));
        assert!(lost(21, 0));
        assert!(!lost(30, 120));
        assert!(lost(30, 100));
    }

    fn soon(asked: u32, day: Date) -> Soon {
        Soon {
            at: Timestamp::UNIX_EPOCH,
            began_at: Timestamp::UNIX_EPOCH,
            round: 1,
            classes: Vec::new(),
            left: Vec::new(),
            goes_on: true,
            day,
            asked,
            is_over: false,
            stopped: false,
        }
    }

    #[test]
    fn a_day_allows_only_so_many_questions_of_classes() {
        let day = TODAY;
        assert_eq!(classes_to_ask(None, day), CLASSES_AT_ONCE);
        assert_eq!(classes_to_ask(Some(&soon(0, day)), day), CLASSES_AT_ONCE);
        // One question for the list, and one for each class.
        assert_eq!(classes_to_ask(Some(&soon(298, day)), day), 1);
        assert_eq!(classes_to_ask(Some(&soon(299, day)), day), 0);
        assert_eq!(classes_to_ask(Some(&soon(SOON_A_DAY, day)), day), 0);
    }

    #[test]
    fn a_new_day_starts_at_zero() {
        let yesterday = TODAY.yesterday().unwrap();
        let tomorrow = TODAY.tomorrow().unwrap();
        let used = soon(SOON_A_DAY, yesterday);
        assert_eq!(classes_to_ask(Some(&used), TODAY), CLASSES_AT_ONCE);
        let used = soon(SOON_A_DAY, tomorrow);
        assert_eq!(classes_to_ask(Some(&used), TODAY), CLASSES_AT_ONCE);
    }

    #[test]
    fn a_quick_reading_remembers_the_classes_whose_bookings_came() {
        let days = days("2027-01-05", "2027-01-06");
        let ids = vec!["7".to_owned(), "8".to_owned()];
        let mut fetch = Fetch::classes(ids.clone(), days);
        assert_eq!(fetch.covers(), []);
        assert_eq!(
            ask(&fetch),
            Want::Classes {
                ids: ids.clone(),
                days,
                from: 0,
            }
        );
        fetch = fetch.answered(None, vec![class("7"), class("8")]);
        assert_eq!(fetch.read, [""; 0]);
        assert_eq!(ask(&fetch), Want::Bookings(class("7")));
        fetch = heard(fetch);
        assert_eq!(fetch.read, ["7"]);
        assert_eq!(ask(&fetch), Want::Bookings(class("8")));
        fetch = heard(fetch);
        assert_eq!(fetch.read, ["7", "8"]);
        assert_eq!(fetch.next(), None);
    }

    #[test]
    fn a_class_that_the_old_system_did_not_name_is_not_read() {
        let days = days("2027-01-05", "2027-01-06");
        let ids = vec!["7".to_owned(), "8".to_owned()];
        let mut fetch = Fetch::classes(ids, days);
        fetch = fetch.answered_named(None, &["7".to_owned()], vec![class("7")]);
        assert_eq!(ask(&fetch), Want::Bookings(class("7")));
        fetch = heard(fetch);
        assert_eq!(fetch.read, ["7"]);
        assert_eq!(fetch.next(), None);
    }

    #[test]
    fn a_named_class_without_bookings_is_read_by_the_quick_reading() {
        let days = days("2027-01-05", "2027-01-06");
        let named = vec!["7".to_owned(), "8".to_owned()];
        let mut fetch = Fetch::classes(named.clone(), days);
        fetch = fetch.answered_named(None, &named, vec![class("8")]);
        assert_eq!(fetch.read, ["7"]);
        assert_eq!(ask(&fetch), Want::Bookings(class("8")));
        fetch = heard(fetch);
        assert_eq!(fetch.read, ["7", "8"]);
        assert_eq!(fetch.next(), None);
    }
}
