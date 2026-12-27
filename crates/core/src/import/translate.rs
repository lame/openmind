//! From a row of a file to a record.

use std::num::NonZeroU8;

use jiff::civil::{Date, Time};

use super::columns::{Columns, Field, missing};
use super::read::{self, Writing};
use super::record::{
    NO, OutsideBooking, OutsideMembership, Record, UNLIMITED, YES, word_of, write_interval,
};
use super::{ImportPart, Trouble, TroubleKind};
use crate::contact::{Email, Phone};
use crate::money::Cents;
use crate::product::BillingInterval;
use crate::search::words_of_name;
use crate::zone::Zone;

/// Longer texts are cut.
const LONGEST_TEXT: usize = 200;

/// Words for a state in the reports of others.
const MEMBERSHIP_WORDS: [(OutsideMembership, &str); 22] = {
    use OutsideMembership::{Active, Ended, Ending, Frozen, PastDue};
    [
        (Active, "active"),
        (Active, "current"),
        (Active, "ok"),
        (Frozen, "frozen"),
        (Frozen, "suspended"),
        (Frozen, "paused"),
        (Frozen, "on hold"),
        (Ending, "ending"),
        (Ending, "pending cancellation"),
        (Ending, "pending cancel"),
        (Ending, "cancelling"),
        (PastDue, "past due"),
        (PastDue, "declined"),
        (PastDue, "unpaid"),
        (PastDue, "payment failed"),
        (Ended, "ended"),
        (Ended, "inactive"),
        (Ended, "expired"),
        (Ended, "terminated"),
        (Ended, "cancelled"),
        (Ended, "canceled"),
        (Ended, "completed"),
    ]
};

const BOOKING_WORDS: [(OutsideBooking, &str); 25] = {
    use OutsideBooking::{Attended, Booked, Cancelled, LateCancelled, NoShow, Waiting};
    [
        (Booked, "booked"),
        (Booked, "reserved"),
        (Booked, "confirmed"),
        (Booked, "scheduled"),
        (Booked, "active"),
        (Booked, "open"),
        (Booked, "no"),
        (Waiting, "waiting"),
        (Waiting, "waitlist"),
        (Waiting, "waitlisted"),
        (Attended, "attended"),
        (Attended, "signed in"),
        (Attended, "checked in"),
        (Attended, "completed"),
        (Attended, "arrived"),
        (Attended, "yes"),
        (NoShow, "no show"),
        (NoShow, "noshow"),
        (NoShow, "absent"),
        (LateCancelled, "late cancelled"),
        (LateCancelled, "late canceled"),
        (LateCancelled, "late cancel"),
        (Cancelled, "cancelled"),
        (Cancelled, "canceled"),
        (Cancelled, "early cancel"),
    ]
};

/// How often, in the words of others.
const INTERVALS: [(&str, u8, Unit); 11] = [
    ("weekly", 1, Unit::Week),
    ("biweekly", 2, Unit::Week),
    ("bi weekly", 2, Unit::Week),
    ("every other week", 2, Unit::Week),
    ("monthly", 1, Unit::Month),
    ("bimonthly", 2, Unit::Month),
    ("quarterly", 3, Unit::Month),
    ("yearly", 1, Unit::Year),
    ("annually", 1, Unit::Year),
    ("annual", 1, Unit::Year),
    ("once a month", 1, Unit::Month),
];

#[derive(Clone, Copy)]
enum Unit {
    Week,
    Month,
    Year,
}

impl Unit {
    fn times(self, count: NonZeroU8) -> BillingInterval {
        match self {
            Self::Week => BillingInterval::Weeks(count),
            Self::Month => BillingInterval::Months(count),
            Self::Year => BillingInterval::Years(count),
        }
    }
}

/// What a file says about itself, as a person confirmed it.
#[derive(Clone, Copy, Debug)]
pub struct Reading<'a> {
    pub part: ImportPart,
    pub columns: &'a Columns,
    pub writing: &'a Writing,
    pub zone: &'a Zone,
    /// Where the studio is. Nobody was born after it.
    pub today: Date,
}

/// What a row became.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translated {
    pub record: Record,
    pub troubles: Vec<Trouble>,
}

impl Translated {
    pub fn is_usable(&self) -> bool {
        !self.troubles.iter().any(|trouble| trouble.is_fatal())
    }
}

/// An empty cell says that a pass never ends. Without the column, nobody said so. Neither does a row
/// without a first day in a file that has them: that pass begins with its first use, which we cannot
/// know the length of.
fn is_end_unsaid(record: &Record, columns: &Columns) -> bool {
    let is_unbegun = columns.contains_key(&Field::StartsOn) && !record.has(Field::StartsOn);
    !columns.contains_key(&Field::ExpiresOn) || (is_unbegun && !record.has(Field::ExpiresOn))
}

/// `None` for a row with nothing in it, such as the last line of many reports.
pub fn translate(row: &[String], reading: Reading<'_>) -> Option<Translated> {
    let mut record = Record::default();
    let mut troubles = Vec::new();
    for (field, column) in reading.columns {
        let text = row.get(*column).map_or("", |cell| cell.trim());
        if text.is_empty() || is_dash(text) {
            continue;
        }
        match value(kind(*field), text, reading) {
            Some(value) => record.set(*field, value),
            None => troubles.push(Trouble::unreadable(*field)),
        }
        if *field == Field::Day {
            add_time(&mut record, text, reading);
        }
    }
    if record == Record::default() && troubles.is_empty() {
        return None;
    }
    if record
        .cents(Field::Amount)
        .is_some_and(|sum| sum < Cents::ZERO)
    {
        troubles.push(Trouble {
            kind: TroubleKind::NotSupported,
            field: Field::Amount,
        });
    }
    if reading.part == ImportPart::Passes && is_end_unsaid(&record, reading.columns) {
        troubles.push(Trouble::of(TroubleKind::Assumed, Field::ExpiresOn));
    }
    set_minutes(&mut record);
    split_name(&mut record);
    add_missing(&record, reading.part, &mut troubles);
    Some(Translated { record, troubles })
}

fn is_dash(text: &str) -> bool {
    matches!(text, "-" | "--" | "\u{2013}" | "\u{2014}" | "N/A" | "n/a")
}

/// How the values of a field are written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Email,
    Phone,
    Answer,
    /// Of a class, which may have its time with it.
    When,
    Day,
    /// A day with its time, which without the time says nothing.
    Moment,
    Birthday,
    Time,
    Money,
    Uses,
    Number,
    Interval,
    Membership,
    Booking,
}

fn kind(field: Field) -> Kind {
    use Field as F;
    match field {
        F::PersonId
        | F::PassId
        | F::MembershipId
        | F::GiftCode
        | F::SessionId
        | F::BookingId
        | F::SaleId
        | F::CardCustomer
        | F::GivenName
        | F::FamilyName
        | F::FullName
        | F::Tags
        | F::Product
        | F::Service
        | F::Staff
        | F::Room
        | F::Description
        | F::PaidWith => Kind::Text,
        F::Email => Kind::Email,
        F::Phone => Kind::Phone,
        F::Marketing => Kind::Answer,
        F::BornOn => Kind::Birthday,
        F::Day => Kind::When,
        F::LastVisitOn
        | F::BoughtOn
        | F::StartsOn
        | F::ExpiresOn
        | F::NextBillOn
        | F::CommittedUntil
        | F::EndsOn
        | F::FrozenUntil => Kind::Day,
        F::Time | F::EndTime => Kind::Time,
        F::Price | F::ValueLeft | F::Amount | F::Total => Kind::Money,
        F::VisitsLeft | F::VisitsTotal => Kind::Uses,
        F::Minutes | F::Capacity | F::WaitlistPlace => Kind::Number,
        F::BilledEvery => Kind::Interval,
        F::MembershipState => Kind::Membership,
        F::BookingState => Kind::Booking,
        F::BookedAt | F::CancelledAt => Kind::Moment,
    }
}

/// What a cell says, in our way of writing. `None` when it cannot be read.
fn value(kind: Kind, text: &str, reading: Reading<'_>) -> Option<String> {
    let writing = reading.writing;
    match kind {
        Kind::Text => Some(text.chars().take(LONGEST_TEXT).collect()),
        Kind::Email => text.parse::<Email>().ok().map(|it| it.as_str().to_owned()),
        Kind::Phone => phone(text, writing).map(|it| it.as_str().to_owned()),
        Kind::Answer => read::answer(text).map(|yes| if yes { YES } else { NO }.to_owned()),
        Kind::When => moment(text, reading).map(|moment| moment.day.to_string()),
        Kind::Day => read::day(text, writing.days, reading.zone).map(|day| day.to_string()),
        Kind::Moment => {
            let moment = moment(text, reading)?;
            let at = reading.zone.end_at(moment.day, moment.time?)?;
            Some(at.to_string())
        }
        Kind::Birthday => {
            let day = read::day(text, writing.days, reading.zone)?;
            read::birthday(text, day, reading.today).map(|day| day.to_string())
        }
        Kind::Time => read::time(text)
            .or_else(|| moment(text, reading)?.time)
            .map(clock),
        Kind::Money => read::amount(text, writing.decimals).map(|sum| sum.get().to_string()),
        Kind::Uses if read::is_unlimited(text) => Some(UNLIMITED.to_owned()),
        Kind::Uses | Kind::Number => read::count(text).map(|count| count.to_string()),
        Kind::Interval => interval(text).map(write_interval),
        Kind::Membership => own_word(&MEMBERSHIP_WORDS, &OutsideMembership::WORDS, text),
        Kind::Booking => own_word(&BOOKING_WORDS, &OutsideBooking::WORDS, text),
    }
}

/// Many reports write the day and the time of a class in one cell.
fn add_time(record: &mut Record, text: &str, reading: Reading<'_>) {
    let time = moment(text, reading).and_then(|moment| moment.time);
    if let Some(time) = time.filter(|_| !record.has(Field::Time)) {
        record.set(Field::Time, clock(time));
    }
}

fn plain(text: &str) -> String {
    words_of_name(text).join(" ")
}

fn own_word<T: Copy + PartialEq>(
    theirs: &[(T, &str)],
    own: &[(T, &str)],
    text: &str,
) -> Option<String> {
    let state = word_of(theirs, &plain(text))?;
    let (_, word) = own.iter().find(|(one, _)| *one == state)?;
    Some((*word).to_owned())
}

fn moment(text: &str, reading: Reading<'_>) -> Option<read::Moment> {
    read::moment(text, reading.writing.days, reading.zone)
}

fn clock(time: Time) -> String {
    time.strftime("%H:%M").to_string()
}

/// A number without its country gets the one of the file.
fn phone(text: &str, writing: &Writing) -> Option<Phone> {
    if let Ok(phone) = text.parse() {
        return Some(phone);
    }
    let country = writing.country_code.as_deref()?;
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    let is_number = text
        .chars()
        .all(|sign| sign.is_ascii_digit() || " -.()".contains(sign));
    let digits = digits.trim_start_matches('0');
    // In North America, some write the 1 and some do not.
    let national = match digits.strip_prefix(country) {
        Some(rest) if country == "1" && rest.len() == 10 => rest,
        Some(_) | None => digits,
    };
    let fits = is_number && (country != "1" || national.len() == 10);
    format!("+{country}{national}")
        .parse()
        .ok()
        .filter(|_| fits)
}

/// `Monthly`, `1 month` or `every 4 weeks`.
fn interval(text: &str) -> Option<BillingInterval> {
    let text = plain(text);
    if let Some((_, count, unit)) = INTERVALS.iter().find(|(word, _, _)| *word == text) {
        return NonZeroU8::new(*count).map(|count| unit.times(count));
    }
    let text = text.strip_prefix("every ").unwrap_or(&text);
    let (count, unit) = text.split_once(' ').unwrap_or(("1", text));
    let unit = match unit {
        "week" | "weeks" => Unit::Week,
        "month" | "months" => Unit::Month,
        "year" | "years" => Unit::Year,
        _ => return None,
    };
    Some(unit.times(count.parse().ok()?))
}

/// From the end, when a file says that instead of the length.
fn set_minutes(record: &mut Record) {
    if record.has(Field::Minutes) {
        return;
    }
    let (Some(start), Some(end)) = (record.time(Field::Time), record.time(Field::EndTime)) else {
        return;
    };
    // A class that ends after midnight.
    let day = Date::constant(2000, 1, 1);
    let ends_on = if end > start {
        day
    } else {
        day.tomorrow().unwrap_or(day)
    };
    let length = day
        .to_datetime(start)
        .duration_until(ends_on.to_datetime(end));
    record.set(Field::Minutes, length.as_mins().to_string());
}

/// `Diaz, Ana` or `Ana Diaz`: the family name is the last word, or what stands before a comma.
fn split_name(record: &mut Record) {
    if record.has(Field::GivenName) {
        return;
    }
    let Some(name) = record.text(Field::FullName).map(str::to_owned) else {
        // Someone with one name has it as the given one.
        if let Some(only) = record.take(Field::FamilyName) {
            record.set(Field::GivenName, only);
        }
        return;
    };
    let (given, family) = match name.split_once(',') {
        Some((family, given)) => (given, family),
        None => name.trim().rsplit_once(' ').unwrap_or((&name, "")),
    };
    let (given, family) = (given.trim(), family.trim());
    let (given, family) = if given.is_empty() {
        (family, "")
    } else {
        (given, family)
    };
    record.set(Field::GivenName, given.to_owned());
    if !family.is_empty() && !record.has(Field::FamilyName) {
        record.set(Field::FamilyName, family.to_owned());
    }
}

/// What a row of this kind needs and does not have. A value that was there and could not be read is
/// named once.
pub fn add_missing(record: &Record, part: ImportPart, troubles: &mut Vec<Trouble>) {
    let mut lacks = missing(part, |field| record.has(field));
    let is_timed = matches!(part, ImportPart::Sessions | ImportPart::Appointments)
        || (part == ImportPart::Bookings && !record.has(Field::SessionId));
    if is_timed && !record.has(Field::Time) {
        lacks.push(Field::Time);
    }
    for field in lacks {
        if !troubles.iter().any(|trouble| trouble.field == field) {
            troubles.push(Trouble::missing(field));
        }
    }
}

/// Whether what a row says is before this day, or was called off. It is no work to bring over.
pub fn is_over(part: ImportPart, record: &Record, today: Date) -> bool {
    let is_before = |field| record.day(field).is_some_and(|day| day < today);
    match part {
        ImportPart::Passes | ImportPart::GiftCards => is_before(Field::ExpiresOn),
        // Some call it ended as soon as someone ends it, though it is paid until a later day.
        ImportPart::Memberships => record.day(Field::EndsOn).map_or_else(
            || {
                let is_paid = record.day(Field::NextBillOn).is_some_and(|day| day > today);
                record.membership_state() == Some(OutsideMembership::Ended) && !is_paid
            },
            |day| day <= today,
        ),
        ImportPart::Sessions | ImportPart::Bookings | ImportPart::Appointments => {
            is_before(Field::Day) || record.booking_state().is_some_and(is_settled)
        }
        ImportPart::Credit
        | ImportPart::People
        | ImportPart::PastVisits
        | ImportPart::PastSales
        | ImportPart::SavedCards => false,
    }
}

fn is_settled(state: OutsideBooking) -> bool {
    match state {
        OutsideBooking::Booked | OutsideBooking::Waiting => false,
        OutsideBooking::Attended
        | OutsideBooking::NoShow
        | OutsideBooking::LateCancelled
        | OutsideBooking::Cancelled => true,
    }
}

/// Whether nothing is left of it, for good. A pass without visits still matters when a class to
/// come was booked with it, and a member without visits gets new ones with the next bill.
pub fn is_used_up(part: ImportPart, record: &Record) -> bool {
    let left = match part {
        ImportPart::Passes => Field::VisitsLeft,
        ImportPart::Credit | ImportPart::GiftCards => Field::Amount,
        ImportPart::People
        | ImportPart::Memberships
        | ImportPart::Sessions
        | ImportPart::Bookings
        | ImportPart::Appointments
        | ImportPart::PastVisits
        | ImportPart::PastSales
        | ImportPart::SavedCards => return false,
    };
    record.count(left) == Some(0)
}

#[cfg(test)]
mod tests {
    use super::super::columns::suggest;
    use super::super::read::{DayOrder, DecimalSign};
    use super::*;
    use crate::pass::UsesLeft;

    fn cells(line: &str) -> Vec<String> {
        line.split('|').map(str::to_owned).collect()
    }

    fn read(part: ImportPart, headers: &str, row: &str) -> Option<Translated> {
        let columns = suggest(part, &cells(headers));
        let writing = Writing {
            days: DayOrder::MonthFirst,
            decimals: DecimalSign::Point,
            country_code: Some("1".to_owned()),
        };
        let reading = Reading {
            part,
            columns: &columns,
            writing: &writing,
            zone: &"America/New_York".parse().unwrap(),
            today: Date::constant(2027, 1, 5),
        };
        translate(&cells(row), reading)
    }

    fn troubles(part: ImportPart, headers: &str, row: &str) -> Vec<(TroubleKind, Field)> {
        let found = read(part, headers, row).unwrap().troubles;
        found.into_iter().map(|one| (one.kind, one.field)).collect()
    }

    const PEOPLE: &str = "Client ID|Name|Email|Mobile Phone|Birth Date|Email opt in";

    #[test]
    fn a_client_is_read_in_our_way_of_writing() {
        let row = "77|Diaz, Ana Maria|Ana@Example.com|(305) 555-0123|4/9/1988|Yes";
        let found = read(ImportPart::People, PEOPLE, row).unwrap();
        assert_eq!(found.troubles, []);
        let record = found.record;
        for (field, value) in [
            (Field::GivenName, "Ana Maria"),
            (Field::FamilyName, "Diaz"),
            (Field::Email, "ana@example.com"),
            (Field::Phone, "+13055550123"),
            (Field::BornOn, "1988-04-09"),
            (Field::Marketing, YES),
        ] {
            assert_eq!(record.text(field), Some(value), "{field:?}");
        }
        assert!(!format!("{record:?}").contains("Ana"));
    }

    #[test]
    fn a_bad_phone_is_left_out_and_a_bad_last_day_stops_the_pass() {
        let row = "77|Ana Diaz|ana@example.com|call me|4/9/1988|";
        let found = read(ImportPart::People, PEOPLE, row).unwrap();
        assert_eq!(found.troubles, [Trouble::unreadable(Field::Phone)]);
        assert!(found.is_usable());
        let headers = "Client ID|Pricing Option|Remaining|Expiration Date";
        let found = read(ImportPart::Passes, headers, "77|10 classes|4|soon").unwrap();
        assert_eq!(found.troubles, [Trouble::unreadable(Field::ExpiresOn)]);
        assert!(!found.is_usable());
    }

    #[test]
    fn what_is_missing_is_named_once() {
        use TroubleKind::{Missing, Unreadable};
        let headers = "Client ID|Pricing Option|Remaining|Expiration Date";
        assert_eq!(
            troubles(ImportPart::Passes, headers, "|10 classes|many|"),
            [(Unreadable, Field::VisitsLeft), (Missing, Field::PersonId)]
        );
        let headers = "Client ID|Class|Date";
        assert_eq!(
            troubles(ImportPart::Bookings, headers, "77|Morning Flow|1/2/2027"),
            [(Missing, Field::Time)]
        );
        assert_eq!(read(ImportPart::Bookings, headers, " | -- |"), None);
    }

    #[test]
    fn a_pass_keeps_its_name_while_it_is_used() {
        let headers = "Email|Pricing Option|Remaining|Purchase Date|Price";
        let read = |row| read(ImportPart::Passes, headers, row).unwrap().record;
        let before = read("ana@example.com|10 classes|4|1/2/2026|$150.00");
        let after = read("ana@example.com|10 classes|3|1/2/2026|$150.00");
        assert_eq!(
            before.outside_id(ImportPart::Passes),
            after.outside_id(ImportPart::Passes)
        );
        assert_ne!(before.hash(), after.hash());
        assert_eq!(before.cents(Field::Price), Cents::new(15_000).ok());
        assert_eq!(before.uses(Field::VisitsLeft), Some(UsesLeft::Count(4)));
        assert!(!is_used_up(ImportPart::Passes, &before));
        // This report has no column for it.
        let headers = "Email|Pricing Option|Remaining";
        let found = troubles(ImportPart::Passes, headers, "ana@example.com|10 classes|4");
        assert_eq!(found, [(TroubleKind::Assumed, Field::ExpiresOn)]);
        // It begins with its first use, and nobody says how long it lasts then.
        let headers = "Email|Pricing Option|Remaining|Start Date|Expiration Date";
        let of = |row| troubles(ImportPart::Passes, headers, row);
        assert_eq!(of("ana@example.com|10 classes|4||"), found);
        assert_eq!(of("ana@example.com|10 classes|4|1/2/2026|"), []);
    }

    #[test]
    fn a_member_without_visits_or_with_paid_days_is_not_over() {
        let headers = "Client ID|Membership|Price|Next billing date|Status|Remaining";
        let read = |row: &str| read(ImportPart::Memberships, headers, row).unwrap().record;
        let today = Date::constant(2027, 1, 5);
        let used = read("77|Four a month|60|1/20/2027|Active|0");
        assert!(!is_used_up(ImportPart::Memberships, &used));
        let is_over = |row| is_over(ImportPart::Memberships, &read(row), today);
        assert!(!is_over("77|Four a month|60|1/20/2027|Cancelled|2"));
        assert!(is_over("77|Four a month|60|1/5/2027|Cancelled|2"));
        assert!(is_over("77|Four a month|60||Cancelled|2"));
    }

    #[test]
    fn a_class_is_known_by_what_it_is_and_when() {
        let headers = "Class|Date|End Time|Instructor";
        let row = "Morning Flow|1/2/2027 11:30 PM|12:30 AM|Eva";
        let record = read(ImportPart::Sessions, headers, row).unwrap().record;
        assert_eq!(record.count(Field::Minutes), Some(60));
        assert_eq!(
            record.class_key().as_deref(),
            Some("2027-01-02 23:30 morning flow")
        );
        let day = record.day(Field::Day).unwrap();
        assert!(!is_over(ImportPart::Sessions, &record, day));
        assert!(is_over(
            ImportPart::Sessions,
            &record,
            day.tomorrow().unwrap()
        ));
    }

    #[test]
    fn states_and_intervals_are_known_in_the_words_of_others() {
        let headers = "Client ID|Membership|Price|Next billing date|Interval|Status";
        let read = |row: &str| read(ImportPart::Memberships, headers, row).unwrap().record;
        let record = read("77|Unlimited|120|1/5/2027|Every 4 weeks|Suspended");
        assert_eq!(record.membership_state(), Some(OutsideMembership::Frozen));
        let weeks = NonZeroU8::new(4).unwrap();
        assert_eq!(record.every(), Some(BillingInterval::Weeks(weeks)));
        for (word, every) in [
            ("Monthly", "1 months"),
            ("3 months", "3 months"),
            ("year", "1 years"),
        ] {
            let record = read(&format!("77|Unlimited|120|1/5/2027|{word}|Active"));
            assert_eq!(record.text(Field::BilledEvery), Some(every), "{word}");
        }
        let (kind, field) = (TroubleKind::Unreadable, Field::MembershipState);
        let row = "77|Unlimited|120|1/5/2027|Monthly|Purple";
        assert_eq!(
            troubles(ImportPart::Memberships, headers, row),
            [(kind, field)]
        );
    }

    #[test]
    fn a_debt_is_no_credit() {
        let found = troubles(
            ImportPart::Credit,
            "Email|Balance",
            "ana@example.com|-20.00",
        );
        assert_eq!(found, [(TroubleKind::NotSupported, Field::Amount)]);
    }
}
