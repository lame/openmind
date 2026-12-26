//! Reading the values of a report: days, times, amounts and answers, as people write them.

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::money::Cents;
use crate::zone::Zone;

/// What comes first in a day of three numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DayOrder {
    MonthFirst,
    DayFirst,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DecimalSign {
    Point,
    Comma,
}

/// How a file writes what can be read in two ways.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Writing {
    pub days: DayOrder,
    pub decimals: DecimalSign,
    /// For phone numbers without one, such as `1`. `None`: such numbers are left out.
    #[schemars(length(max = 3))]
    pub country_code: Option<String>,
}

/// A day, and a time if it says one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub day: Date,
    pub time: Option<Time>,
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
/// Such as `USD`.
const LONGEST_CURRENCY: usize = 3;
/// Two digits below this are of our century.
const CENTURY: i16 = 2000;

fn month(word: &str) -> Option<i8> {
    let start: String = word.to_lowercase().chars().take(3).collect();
    let place = MONTHS.iter().position(|month| *month == start)?;
    i8::try_from(place.checked_add(1)?).ok()
}

fn year(text: &str) -> Option<i16> {
    let year: i16 = text.parse().ok()?;
    match text.len() {
        2 => year.checked_add(CENTURY),
        4 => Some(year),
        _ => None,
    }
}

/// The three parts of a day, in the order they stand in.
fn day_of(parts: [&str; 3], order: DayOrder) -> Option<Date> {
    let [first, second, third] = parts;
    if first.len() == 4 {
        return Date::new(year(first)?, second.parse().ok()?, third.parse().ok()?).ok();
    }
    let number = |text: &str| text.parse::<i8>().ok();
    let (month, day) = match (month(first), month(second)) {
        (Some(month), _) => (month, number(second)?),
        (None, Some(month)) => (month, number(first)?),
        (None, None) => match order {
            DayOrder::MonthFirst => (number(first)?, number(second)?),
            DayOrder::DayFirst => (number(second)?, number(first)?),
        },
    };
    Date::new(year(third)?, month, day).ok()
}

/// The day in the first words of a text, and what follows it. A weekday before it means nothing.
fn split_day(text: &str, order: DayOrder) -> Option<(Date, &str)> {
    let is_sign = |letter: char| "/-., ".contains(letter);
    let mut rest = text.trim_start();
    let mut parts = Vec::new();
    while parts.len() < 3 {
        let end = rest
            .find(|letter: char| is_sign(letter) || (letter == 'T' && !parts.is_empty()))
            .unwrap_or(rest.len());
        let (part, after) = rest.split_at_checked(end)?;
        let is_weekday =
            parts.is_empty() && part.chars().all(char::is_alphabetic) && month(part).is_none();
        if part.is_empty() {
            return None;
        }
        if !is_weekday {
            parts.push(part);
        }
        rest = if parts.len() < 3 {
            after.trim_start_matches(is_sign)
        } else {
            after
        };
    }
    let parts = <[&str; 3]>::try_from(parts).ok()?;
    Some((day_of(parts, order)?, rest))
}

/// `6:30 PM`, `18:30` or `18:30:00`.
pub fn time(text: &str) -> Option<Time> {
    let text = text.trim().to_lowercase().replace([' ', '.'], "");
    let (text, half) = match (text.strip_suffix("am"), text.strip_suffix("pm")) {
        (Some(text), _) => (text.to_owned(), Some(0)),
        (_, Some(text)) => (text.to_owned(), Some(12)),
        (None, None) => (text, None),
    };
    let mut parts = text.split(':');
    let hour: i8 = parts.next()?.parse().ok()?;
    let minute = match parts.next() {
        Some(minute) => minute.parse().ok()?,
        // `6 pm` is a time, and a lone number is none.
        None if half.is_some() => 0,
        None => return None,
    };
    let is_plain = parts.clone().count() <= 1 && parts.all(|seconds| seconds.len() == 2);
    let hour = match half {
        None => hour,
        Some(half) if (1..=12).contains(&hour) => hour.checked_rem(12)?.checked_add(half)?,
        Some(_) => return None,
    };
    let time = Time::new(hour, minute, 0, 0).ok()?;
    is_plain.then_some(time)
}

/// A day with or without a time. One that names its distance from UTC is turned into the clock of
/// the studio.
pub fn moment(text: &str, order: DayOrder, zone: &Zone) -> Option<Moment> {
    let text = text.trim();
    if let Ok(at) = text.replacen(' ', "T", 1).parse::<Timestamp>() {
        return Some(Moment {
            day: zone.day(at),
            time: Some(zone.time(at)),
        });
    }
    let (day, rest) = split_day(text, order)?;
    let rest = rest.trim_start_matches(['T', ' ', ',', '-']);
    let rest = rest.strip_prefix("at ").unwrap_or(rest).trim();
    if rest.is_empty() {
        return Some(Moment { day, time: None });
    }
    // Some reports write fractions of a second.
    let rest = match rest.split_once('.') {
        Some((time, fraction)) if fraction.chars().all(|sign| sign.is_ascii_digit()) => time,
        Some(_) | None => rest,
    };
    let time = Some(time(rest)?);
    // Midnight is how a spreadsheet writes a day alone.
    Some(Moment {
        day,
        time: time.filter(|time| *time != Time::midnight()),
    })
}

/// A day that has no time of its own. Written as midnight it is the day it names, wherever that
/// midnight was.
pub fn day(text: &str, order: DayOrder, zone: &Zone) -> Option<Date> {
    let moment = moment(text, order, zone)?;
    let named = split_day(text, order).filter(|(_, rest)| {
        let clock = rest.trim_start_matches(['T', ' ']);
        clock.starts_with("00:00")
    });
    Some(named.map_or(moment.day, |(day, _)| day))
}

/// Nobody is born in the future: `3/14/90` is of the century before. A year of four digits that
/// has not come yet is a mistake.
pub fn birthday(text: &str, day: Date, today: Date) -> Option<Date> {
    if day <= today {
        return Some(day);
    }
    let mut numbers = text.split(|letter: char| !letter.is_ascii_digit());
    if numbers.any(|number| number.len() == 4) {
        return None;
    }
    let year = day.year().checked_sub(100)?;
    Date::new(year, day.month(), day.day()).ok()
}

/// The order that all of these days can be read in. `None` when none of them tells.
pub fn day_order<'a>(texts: impl IntoIterator<Item = &'a str>) -> Option<DayOrder> {
    let can = |text: &str, order| split_day(text, order).is_some();
    let mut found = None;
    for text in texts {
        let by_month = can(text, DayOrder::MonthFirst);
        let by_day = can(text, DayOrder::DayFirst);
        match (by_month, by_day) {
            (true, false) if found.is_none() => found = Some(DayOrder::MonthFirst),
            (false, true) if found.is_none() => found = Some(DayOrder::DayFirst),
            _ => {}
        }
    }
    found
}

/// How the first rows of a file seem to be written. A person looks at it and may say otherwise.
pub fn likely_writing(sample: &[Vec<String>]) -> Writing {
    let cells = || sample.iter().flatten().map(String::as_str);
    // `12,50` can only have a comma for decimals. `1,234` can be both.
    let has_comma = cells().any(|cell| {
        let has_digit = cell.contains(|letter: char| letter.is_ascii_digit());
        has_digit
            && !cell.contains(char::is_alphabetic)
            && amount(cell, DecimalSign::Point).is_none()
            && amount(cell, DecimalSign::Comma).is_some()
    });
    Writing {
        days: day_order(cells()).unwrap_or(DayOrder::MonthFirst),
        decimals: if has_comma {
            DecimalSign::Comma
        } else {
            DecimalSign::Point
        },
        country_code: None,
    }
}

/// An amount with its signs: `$1,234.50`, `(12.00)` or `12,50 €`.
pub fn amount(text: &str, decimals: DecimalSign) -> Option<Cents> {
    let text = text.trim();
    let (text, is_negative) = match text
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
    {
        Some(inner) => (inner, true),
        None => (text, false),
    };
    let plain = digits(text, decimals)?;
    let plain = plain.strip_suffix('.').unwrap_or(&plain);
    let padded = match plain.strip_prefix("-.").or(plain.strip_prefix('.')) {
        Some(rest) if plain.starts_with('-') => format!("-0.{rest}"),
        Some(rest) => format!("0.{rest}"),
        None => plain.to_owned(),
    };
    let cents: Cents = padded.parse().ok()?;
    Some(if is_negative { cents.negated() } else { cents })
}

/// The digits, with a point before the decimals. The currency may stand before or after them, and
/// nothing else between them: `2 for 50` and `1e5` are no amounts.
fn digits(text: &str, decimals: DecimalSign) -> Option<String> {
    let (decimal, group) = match decimals {
        DecimalSign::Point => ('.', ','),
        DecimalSign::Comma => (',', '.'),
    };
    let letters = text.chars().filter(|letter| letter.is_alphabetic());
    let is_around =
        |letter: char| letter.is_alphabetic() || letter.is_whitespace() || "$€£¥".contains(letter);
    let is_below_zero = text.trim_start_matches(is_around).starts_with('-');
    let text = text.trim_matches(|letter: char| is_around(letter) || letter == '-');
    // Some write `1 234` or `1'234`.
    let is_group = |letter: char| letter == '\'' || letter.is_whitespace();
    let text = text.replace(is_group, &group.to_string());
    let mut plain = String::from(if is_below_zero { "-" } else { "" });
    for letter in text.chars().filter(|letter| *letter != group) {
        match letter {
            _ if letter == decimal => plain.push('.'),
            '0'..='9' => plain.push(letter),
            _ => return None,
        }
    }
    // `1.500` may be one and a half or fifteen hundred.
    let is_unclear = plain
        .split_once('.')
        .is_some_and(|(_, rest)| rest.len() == 3);
    let is_clear = !is_unclear && !has_wrong_groups(&text, decimal, group);
    (is_clear && letters.count() <= LONGEST_CURRENCY).then_some(plain)
}

/// `12,5` with a point for decimals is no 125. After each sign for thousands come three digits.
fn has_wrong_groups(text: &str, decimal: char, group: char) -> bool {
    let whole = text.split(decimal).next().unwrap_or_default();
    whole.split(group).skip(1).any(|part| {
        let digits = part.chars().filter(char::is_ascii_digit).count();
        digits != 3
    }) || text
        .split(decimal)
        .skip(1)
        .any(|fraction| fraction.contains(group))
}

/// A whole number, such as `10` or `10.00`.
pub fn count(text: &str) -> Option<u32> {
    let text = text.trim();
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let is_whole = fraction.chars().all(|sign| sign == '0');
    whole.parse().ok().filter(|_| is_whole)
}

/// Whether a text is one of the ways to say that there is no limit.
pub fn is_unlimited(text: &str) -> bool {
    let text = text.trim().to_lowercase();
    text.contains("unlimited") || text == "\u{221e}"
}

/// Yes or no. `None` for an empty or unclear answer, which is not a yes.
pub fn answer(text: &str) -> Option<bool> {
    match text.trim().to_lowercase().as_str() {
        "yes" | "y" | "true" | "1" | "opted in" | "subscribed" | "opt in" => Some(true),
        "no" | "n" | "false" | "0" | "opted out" | "unsubscribed" | "opt out" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn at(text: &str, order: DayOrder) -> Option<(Date, Option<String>)> {
        let zone = "America/New_York".parse().unwrap();
        let moment = moment(text, order, &zone)?;
        Some((moment.day, moment.time.map(|time| time.to_string())))
    }

    #[test]
    fn a_file_shows_how_it_is_written() {
        let writing = |cells: &[&str]| {
            let row = cells.iter().map(|cell| (*cell).to_owned()).collect();
            let likely = likely_writing(&[row]);
            (likely.days, likely.decimals)
        };
        let ours = (DayOrder::MonthFirst, DecimalSign::Point);
        assert_eq!(writing(&["Ana", "1/2/2027", "1,234", "12.50"]), ours);
        let theirs = (DayOrder::DayFirst, DecimalSign::Comma);
        assert_eq!(
            writing(&["Ana, Bo", "31/2/2027", "30/1/2027", "12,50"]),
            theirs
        );
        assert_eq!(writing(&[]), ours);
    }

    #[test]
    fn a_day_is_read_as_people_write_it() {
        use DayOrder::{DayFirst, MonthFirst};
        let christmas = date(2026, 12, 25);
        for (text, order) in [
            ("12/25/2026", MonthFirst),
            ("25/12/2026", DayFirst),
            ("25.12.26", DayFirst),
            ("2026-12-25", DayFirst),
            ("2026/12/25", MonthFirst),
            ("Dec 25, 2026", DayFirst),
            ("25 December 2026", MonthFirst),
            ("Fri, Dec 25, 2026", MonthFirst),
            ("Friday 12/25/2026", MonthFirst),
            ("12/25/2026 12:00:00 AM", MonthFirst),
            ("2026-12-25T00:00:00", MonthFirst),
        ] {
            assert_eq!(at(text, order), Some((christmas, None)), "{text}");
        }
        for text in [
            "",
            "12/2026",
            "13/25/2026",
            "02/30/2026",
            "tomorrow",
            "1/2/3/4",
        ] {
            assert_eq!(at(text, MonthFirst), None, "{text}");
        }
    }

    #[test]
    fn a_time_belongs_to_the_clock_of_the_studio() {
        let evening = Some((date(2026, 12, 25), Some("18:30:00".to_owned())));
        for text in [
            "12/25/2026 6:30 PM",
            "2026-12-25 18:30:00",
            "2026-12-25T18:30:00.000",
            "Dec 25, 2026 at 6:30pm",
            "2026-12-25T23:30:00Z",
            "2026-12-25T18:30:00-05:00",
        ] {
            assert_eq!(at(text, DayOrder::MonthFirst), evening, "{text}");
        }
    }

    #[test]
    fn a_day_without_a_time_is_the_day_that_was_written() {
        let zone = "America/New_York".parse().unwrap();
        let read = |text| day(text, DayOrder::MonthFirst, &zone);
        for text in [
            "2026-12-25T00:00:00Z",
            "2026-12-25 00:00:00+00:00",
            "2026-12-25T00:00:00.000Z",
            "2026-12-25T18:30:00Z",
            "12/25/2026",
        ] {
            assert_eq!(read(text), Some(date(2026, 12, 25)), "{text}");
        }
    }

    #[test]
    fn nobody_is_born_in_the_future() {
        let zone = "America/New_York".parse().unwrap();
        let read = |text| {
            let day = day(text, DayOrder::MonthFirst, &zone)?;
            birthday(text, day, date(2027, 1, 5))
        };
        assert_eq!(read("3/14/90"), Some(date(1990, 3, 14)));
        assert_eq!(read("3/14/19"), Some(date(2019, 3, 14)));
        assert_eq!(read("1990-03-14T00:00:00Z"), Some(date(1990, 3, 14)));
        assert_eq!(read("3/14/2090"), None);
    }

    #[test]
    fn times_are_whole_minutes_of_a_day() {
        let shown = |text| time(text).map(|time| time.to_string());
        assert_eq!(shown("12:05 a.m.").as_deref(), Some("00:05:00"));
        assert_eq!(shown("12 PM").as_deref(), Some("12:00:00"));
        assert_eq!(shown("9:15").as_deref(), Some("09:15:00"));
        for text in ["25:00", "13:00 pm", "0:30 am", "9", "noon", "9:15:00:00"] {
            assert_eq!(shown(text), None, "{text}");
        }
    }

    #[test]
    fn the_order_of_a_day_shows_in_one_that_fits_only_one() {
        let order = |texts: &[&str]| day_order(texts.iter().copied());
        assert_eq!(
            order(&["1/2/2026", "1/13/2026"]),
            Some(DayOrder::MonthFirst)
        );
        assert_eq!(order(&["13/1/2026"]), Some(DayOrder::DayFirst));
        assert_eq!(order(&["1/2/2026", "2026-12-25", "x"]), None);
    }

    #[test]
    fn an_amount_is_read_with_its_signs() {
        use DecimalSign::{Comma, Point};
        let cents = |text, sign| amount(text, sign).map(Cents::get);
        for (text, sign, expected) in [
            ("$1,234.50", Point, 123_450),
            ("1.234,50 \u{20ac}", Comma, 123_450),
            ("(12.00)", Point, -1200),
            ("-$5", Point, -500),
            ("USD 20.00", Point, 2000),
            (".5", Point, 50),
            ("1,234", Point, 123_400),
            ("12,5", Comma, 1250),
            ("1 234,50 kr", Comma, 123_450),
            ("1'234.50", Point, 123_450),
            ("$-.50", Point, -50),
            ("25.0000", Point, 2500),
        ] {
            assert_eq!(cents(text, sign), Some(expected), "{text}");
        }
        for (text, sign) in [
            ("", Point),
            ("free", Point),
            ("12,5", Point),
            ("1.234.50", Point),
            ("1.23", Comma),
            ("10%", Point),
            ("1.005", Point),
            ("1.500", Point),
            ("1e5", Point),
            ("2 for 50", Point),
            ("5 classes", Point),
            ("5 10", Point),
            ("5-10", Point),
        ] {
            assert_eq!(cents(text, sign), None, "{text}");
        }
    }

    #[test]
    fn only_a_clear_answer_counts() {
        assert_eq!(answer("Yes"), Some(true));
        assert_eq!(answer("opted out"), Some(false));
        assert_eq!(answer(""), None);
        assert_eq!(answer("maybe"), None);
        assert_eq!(
            (count("10.00"), count("9.5"), count("-1")),
            (Some(10), None, None)
        );
        assert!(is_unlimited("Unlimited (monthly)"));
    }
}
