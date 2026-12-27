//! Days and times as people read them.

use jiff::civil::{Date, Time, Weekday};
use openmind_core::locale::Locale;
use openmind_core::zone::Zone;

use crate::words::{Language, language};

const ENGLISH_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const SPANISH_MONTHS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

fn weekday(day: Weekday, language: Language) -> &'static str {
    let (english, spanish) = match day {
        Weekday::Monday => ("Monday", "lunes"),
        Weekday::Tuesday => ("Tuesday", "martes"),
        Weekday::Wednesday => ("Wednesday", "miércoles"),
        Weekday::Thursday => ("Thursday", "jueves"),
        Weekday::Friday => ("Friday", "viernes"),
        Weekday::Saturday => ("Saturday", "sábado"),
        Weekday::Sunday => ("Sunday", "domingo"),
    };
    match language {
        Language::English => english,
        Language::Spanish => spanish,
    }
}

fn month(day: Date, months: &[&'static str; 12]) -> &'static str {
    let index = usize::try_from(day.month().saturating_sub(1)).unwrap_or_default();
    months.get(index).copied().unwrap_or_default()
}

/// "Friday, January 8", "viernes 8 de enero".
pub(crate) fn day(day: Date, locale: &Locale) -> String {
    let language = language(locale);
    let (weekday, number) = (weekday(day.weekday(), language), day.day());
    match language {
        Language::English => format!("{weekday}, {} {number}", month(day, &ENGLISH_MONTHS)),
        Language::Spanish => format!("{weekday} {number} de {}", month(day, &SPANISH_MONTHS)),
    }
}

/// The same with the year, for what is kept for long.
pub(super) fn day_of_year(on: Date, locale: &Locale) -> String {
    let (day, year) = (day(on, locale), on.year());
    match language(locale) {
        Language::English => format!("{day}, {year}"),
        Language::Spanish => format!("{day} de {year}"),
    }
}

/// "6:00 PM", "6:00 p. m.", and "18:00" where that is usual.
pub(super) fn time(time: Time, locale: &Locale) -> String {
    let (hour, minute) = (time.hour(), time.minute());
    let region = locale.as_str().split_once('-').map(|(_, region)| region);
    if matches!(region, Some("ES" | "GB" | "IE" | "ZA")) {
        return format!("{hour:02}:{minute:02}");
    }
    let half = match (language(locale), hour < 12) {
        (Language::English, true) => "AM",
        (Language::English, false) => "PM",
        (Language::Spanish, true) => "a. m.",
        (Language::Spanish, false) => "p. m.",
    };
    let hour = match hour.checked_rem(12) {
        None | Some(0) => 12,
        Some(hour) => hour,
    };
    format!("{hour}:{minute:02} {half}")
}

/// Both, for a moment in the studio's day.
pub(super) fn moment(at: jiff::Timestamp, zone: &Zone, locale: &Locale) -> String {
    let (on, hour) = (day(zone.day(at), locale), time(zone.time(at), locale));
    match language(locale) {
        Language::English => format!("{on} at {hour}"),
        // "A la una", and "a las dos".
        Language::Spanish if hour.starts_with("1:") || hour.starts_with("01:") => {
            format!("{on} a la {hour}")
        }
        Language::Spanish => format!("{on} a las {hour}"),
    }
}

/// "New York", for someone who takes part from elsewhere.
pub(super) fn city(zone: &Zone) -> String {
    let name = zone.name();
    name.rsplit('/').next().unwrap_or(name).replace('_', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_times_read_as_people_write_them() {
        let friday: Date = "2027-01-08".parse().unwrap();
        let [english, spanish, spain] = ["en", "es-US", "es-ES"].map(|it| it.parse().unwrap());
        assert_eq!(day(friday, &english), "Friday, January 8");
        assert_eq!(day(friday, &spanish), "viernes 8 de enero");
        assert_eq!(day_of_year(friday, &english), "Friday, January 8, 2027");
        assert_eq!(day_of_year(friday, &spanish), "viernes 8 de enero de 2027");
        let times = [(0, 5), (12, 0), (18, 30)].map(|(hour, minute)| {
            let at = Time::constant(hour, minute, 0, 0);
            [&english, &spanish, &spain].map(|locale| time(at, locale))
        });
        assert_eq!(times[0], ["12:05 AM", "12:05 a. m.", "00:05"]);
        assert_eq!(times[1], ["12:00 PM", "12:00 p. m.", "12:00"]);
        assert_eq!(times[2], ["6:30 PM", "6:30 p. m.", "18:30"]);
        let zone = "America/New_York".parse().unwrap();
        let one = "2027-01-08T18:00:00Z".parse().unwrap();
        let said = moment(one, &zone, &spanish);
        assert_eq!(said, "viernes 8 de enero a la 1:00 p. m.");
        assert_eq!(city(&"America/New_York".parse().unwrap()), "New York");
    }
}
