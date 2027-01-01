//! The words of the emails about bookings.

use jiff::Timestamp;
use openmind_core::locale::Locale;
use openmind_core::telling::{Audience, BookingNews};

use super::dates::{city, day, moment, time};
use super::receipts::price;
use super::visit::{Visit, Where};
use crate::words::{Language, Letter, language};

/// With more, the maps are left out.
const IN_FULL: usize = 3;

/// Why the email is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum About {
    News(BookingNews),
    Reminder,
}

/// Who gets it, and from whom.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Header<'a> {
    pub given_name: &'a str,
    pub company: &'a str,
    pub locale: &'a Locale,
    pub now: Timestamp,
    /// Where our pages are. `None` if nobody knows it yet, and then an email has no links.
    pub address: Option<&'a str>,
}

impl Header<'_> {
    /// "Your bookings: `https://studio.example/bookings`".
    pub(crate) fn link(&self, (english, spanish): (&str, &str), path: &str) -> Option<String> {
        let address = self.address?;
        Some(format!("{}: {address}{path}", self.say(english, spanish)))
    }

    pub(crate) fn say(&self, english: &str, spanish: &str) -> String {
        let words = match language(self.locale) {
            Language::English => english,
            Language::Spanish => spanish,
        };
        words.to_owned()
    }

    /// The whole email, with a greeting and who it is from.
    pub(crate) fn letter(&self, subject: String, parts: &[String]) -> Letter {
        // Whoever signed up with a code by email may have given no name yet.
        let hello = format!("{} {}", self.say("Hi", "Hola"), self.given_name);
        Letter {
            subject,
            text: format!(
                "{},\n\n{}\n\n{}\n",
                hello.trim_end(),
                parts.join("\n\n"),
                self.company
            ),
        }
    }
}

pub(crate) type Told = (Audience, About, Visit);

fn heading(audience: Audience, about: About, header: &Header<'_>) -> String {
    use BookingNews as N;
    let (english, spanish) = match (audience, about) {
        (_, About::Reminder) => ("Reminder", "Recordatorio"),
        (Audience::Client, About::News(N::Booked)) => ("You are booked", "Reserva confirmada"),
        (Audience::Client, About::News(N::PlaceGiven)) => {
            ("You have a place now", "Ya tienes un lugar")
        }
        (Audience::Client, About::News(N::PlaceOffered)) => {
            ("A place is free for you", "Hay un lugar libre para ti")
        }
        (Audience::Client, About::News(N::Moved)) => {
            ("Your booking has changed", "Tu reserva cambió")
        }
        (Audience::Client, About::News(N::Cancelled)) => {
            ("Your booking is cancelled", "Tu reserva está cancelada")
        }
        (Audience::Client, About::News(N::CalledOff)) => {
            ("Cancelled by the studio", "Cancelada por el estudio")
        }
        (Audience::Instructor, About::News(N::Booked | N::PlaceGiven | N::PlaceOffered)) => {
            ("New booking", "Nueva reserva")
        }
        (Audience::Instructor, About::News(N::Moved)) => {
            ("A booking has changed", "Una reserva cambió")
        }
        (Audience::Instructor, About::News(N::Cancelled | N::CalledOff)) => {
            ("A booking was cancelled", "Se canceló una reserva")
        }
    };
    header.say(english, spanish)
}

/// They come, or are asked to, so they need to know where.
fn is_on(about: About) -> bool {
    use BookingNews as N;
    match about {
        About::Reminder | About::News(N::Booked | N::PlaceGiven | N::PlaceOffered | N::Moved) => {
            true
        }
        About::News(N::Cancelled | N::CalledOff) => false,
    }
}

/// "Friday, January 8, 6:00 PM to 7:00 PM".
fn when(
    visit: &Visit,
    (starts_at, ends_at): (Timestamp, Timestamp),
    header: &Header<'_>,
) -> String {
    let (zone, locale) = (&visit.place.studio.time_zone, header.locale);
    let on = day(zone.day(starts_at), locale);
    let [from, until] = [starts_at, ends_at].map(|at| time(zone.time(at), locale));
    let line = match language(locale) {
        Language::English => format!("{on}, {from} to {until}"),
        Language::Spanish => format!("{on}, de {from} a {until}"),
    };
    if visit.place_kind != Where::Online {
        return line;
    }
    let city = city(zone);
    match language(locale) {
        Language::English => format!("{line} ({city} time)"),
        Language::Spanish => format!("{line} (hora de {city})"),
    }
}

fn digit(half: u8) -> char {
    let digit = char::from_digit(u32::from(half), 16).unwrap_or_default();
    digit.to_ascii_uppercase()
}

/// So that a phone opens its map.
fn map(address: &str) -> String {
    let mut query = String::new();
    for byte in address.bytes() {
        if byte.is_ascii_alphanumeric() {
            query.push(char::from(byte));
        } else {
            query.extend(['%', digit(byte >> 4), digit(byte & 15)]);
        }
    }
    format!("https://www.google.com/maps/search/?api=1&query={query}")
}

fn place(audience: Audience, visit: &Visit, header: &Header<'_>) -> Option<String> {
    match (visit.place_kind, audience) {
        (Where::Online, _) => Some(header.say("Online", "En línea")),
        (Where::AtClient, Audience::Client) => Some(header.say("At your place", "En tu casa")),
        (Where::AtClient, Audience::Instructor) => Some(header.say(
            "At the client's place. You find the address in your calendar in Openmind.",
            "En casa del cliente. La dirección está en tu calendario en Openmind.",
        )),
        (Where::Studio, _) => {
            let parts = [visit.room.as_deref(), visit.address.as_deref()];
            let parts: Vec<_> = parts.into_iter().flatten().collect();
            (!parts.is_empty()).then(|| parts.join(", "))
        }
    }
}

/// What it is, for whom, when, with whom and where.
fn facts((audience, about, visit): &Told, header: &Header<'_>) -> Vec<String> {
    let mut lines = vec![visit.what.clone()];
    if let Some(who) = &visit.who {
        lines.push(match audience {
            Audience::Client => format!("{} {who}", header.say("For", "Para")),
            Audience::Instructor => who.clone(),
        });
    }
    lines.push(when(visit, (visit.starts_at, visit.ends_at), header));
    if let Some(was) = &visit.was {
        let time = was.time.map(|time| when(visit, time, header));
        let was: Vec<_> = time.into_iter().chain(was.rest.iter().cloned()).collect();
        lines.push(format!(
            "{} {}",
            header.say("Before:", "Antes:"),
            was.join(", ")
        ));
    }
    if !is_on(*about) {
        return lines;
    }
    if let Some(with) = &visit.with {
        lines.push(format!("{} {with}", header.say("With", "Con")));
    }
    lines.extend(place(*audience, visit, header));
    lines
}

/// What a late cancel cost them.
fn cost(visit: &Visit, header: &Header<'_>) -> Option<String> {
    if let Some(fee) = &visit.fee {
        let mut amount = price(fee.amount, fee.currency);
        if fee.is_before_tax {
            amount.push_str(&header.say(" plus tax", " más impuestos"));
        }
        return Some(header.say(
            &format!("It was too late to cancel for free. The fee is {amount}. It is charged or billed a day after the session."),
            &format!("Ya había pasado el plazo para cancelar gratis. El cargo es de {amount}. Se cobra o se factura un día después de la sesión."),
        ));
    }
    visit.used_up.then(|| {
        header.say(
            "It was too late to cancel for free, so the visit is used up.",
            "Ya había pasado el plazo para cancelar gratis, así que la visita se descuenta.",
        )
    })
}

/// What they can still do about it, or what it cost them.
fn rule((audience, about, visit): &Told, header: &Header<'_>) -> Option<String> {
    use BookingNews as N;
    if *audience == Audience::Instructor {
        return None;
    }
    let moment = |at| moment(at, &visit.place.studio.time_zone, header.locale);
    match about {
        About::Reminder | About::News(N::Booked | N::PlaceGiven | N::Moved) => {
            let until = visit.place.rules.booking.cancel_until(visit.starts_at);
            let free = header.say(
                "You can cancel for free until",
                "Puedes cancelar gratis hasta el",
            );
            (header.now < until).then(|| sentence(&format!("{free} {}", moment(until))))
        }
        About::News(N::PlaceOffered) => visit.kept_until.map(|until| {
            let kept = header.say("It is kept for you until", "Lo guardamos para ti hasta el");
            let take = header.say(
                "Take it in your account, or it goes to the next in line.",
                "Acéptalo en tu cuenta, o pasará a la siguiente persona.",
            );
            format!("{} {take}", sentence(&format!("{kept} {}", moment(until))))
        }),
        About::News(N::Cancelled) => cost(visit, header),
        About::News(N::CalledOff) => Some(header.say(
            "If you used a pass, the visit is back on it.",
            "Si usaste un pase, la visita vuelve a estar disponible.",
        )),
    }
}

/// With a full stop, unless "p. m." already ends with one.
pub(crate) fn sentence(words: &str) -> String {
    let stop = if words.ends_with('.') { "" } else { "." };
    format!("{words}{stop}")
}

fn map_line((_, about, visit): &Told, header: &Header<'_>) -> Option<String> {
    let address = visit.address.as_deref().filter(|_| is_on(*about))?;
    Some(format!("{}: {}", header.say("Map", "Mapa"), map(address)))
}

fn subject(told: &[Told], header: &Header<'_>) -> String {
    let mut headings = told
        .iter()
        .map(|(audience, about, _)| heading(*audience, *about, header));
    let first = headings.next().unwrap_or_default();
    if let [(_, _, visit)] = told {
        let zone = &visit.place.studio.time_zone;
        let at = moment(visit.starts_at, zone, header.locale);
        return format!("{first}: {}, {at}", visit.what);
    }
    if headings.all(|heading| heading == first) {
        return format!("{first} ({})", told.len());
    }
    let news = header.say(
        "News about your bookings at",
        "Novedades de tus reservas en",
    );
    format!("{news} {}", header.company)
}

/// Where to go from here. An email to one person is rarely about both.
fn links(told: &[Told], asks_for_form: bool, header: &Header<'_>) -> Vec<String> {
    let first = |audience| told.iter().find(|one| one.0 == audience);
    let form = asks_for_form.then(|| {
        header.say(
            "There is still a form to fill in before you come. You find it with your bookings.",
            "Todavía falta rellenar un formulario antes de venir. Lo encuentras con tus reservas.",
        )
    });
    let bookings = first(Audience::Client)
        .and_then(|_| header.link(("Your bookings", "Tus reservas"), "/bookings"));
    let calendar = first(Audience::Instructor).and_then(|(_, _, visit)| {
        let studio = &visit.place.studio;
        let day = studio.time_zone.day(visit.starts_at);
        let page = format!("/calendar?studio={}&day={day}", studio.id);
        header.link(("Your calendar", "Tu calendario"), &page)
    });
    let links = [form, bookings, calendar].into_iter().flatten();
    links.collect()
}

/// One email for all of it. What is of one kind stands together.
pub(crate) fn letter(told: &[Told], asks_for_form: bool, header: &Header<'_>) -> Letter {
    let mut parts = Vec::new();
    let mut last = String::new();
    let mut coming = told.iter().skip(1);
    for one in told {
        let (audience, about, _) = one;
        let heading = heading(*audience, *about, header);
        if heading != last {
            parts.push(format!("{heading}:"));
            last = heading;
        }
        let mut lines = facts(one, header);
        if told.len() <= IN_FULL {
            lines.extend(map_line(one, header));
        }
        let rule = rule(one, header);
        // What is the same for several is said after the last of them.
        let is_said_later = coming
            .next()
            .is_some_and(|next| next.1 == *about && self::rule(next, header) == rule);
        lines.extend(rule.filter(|_| !is_said_later));
        parts.push(lines.join("\n"));
    }
    let links = links(told, asks_for_form, header);
    if !links.is_empty() {
        parts.push(links.join("\n"));
    }
    header.letter(subject(told, header), &parts)
}
