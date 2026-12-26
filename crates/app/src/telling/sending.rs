//! Turns the news that waits into one email, right before it is sent.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::booking::BookingState;
use openmind_core::id::{Booking, EffectRow, Id, Person};
use openmind_core::locale::Locale;
use openmind_core::merchant::MerchantState;
use openmind_core::schedule::SessionState;
use openmind_core::telling::{Audience, BookingNews, HELPS_FOR};
use openmind_ports::database::DbFault;
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::people::Mailbox;

use super::calendar;
use super::letters::{About, Header, Told, letter};
use super::visit::{Reader, Visit, visit};
use crate::jobs::fault;
use crate::words::Letter;

/// Who reads an email about someone: they themselves, or whoever books for them.
pub(super) struct Recipient {
    pub person: Id<Person>,
    pub given_name: String,
    pub company: String,
    pub locale: Locale,
    mailbox: Mailbox,
}

impl Recipient {
    pub fn header(&self, now: Timestamp) -> Header<'_> {
        Header {
            given_name: &self.given_name,
            company: &self.company,
            locale: &self.locale,
            now,
        }
    }

    pub fn message(self, letter: Letter, calendar: Option<String>) -> OutgoingMessage {
        OutgoingMessage {
            to: self.mailbox.email,
            subject: letter.subject,
            text: letter.text,
            calendar,
        }
    }
}

fn is_active(person: &Id<Person>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let row = repos.directory().get(person)?;
    Ok(row.is_some_and(|row| row.presence == Presence::Active))
}

/// `None` if nobody can be reached, or if the person no longer comes here.
pub(super) fn recipient(
    person: &Id<Person>,
    repos: &dyn Repos,
) -> Result<Option<Recipient>, DbFault> {
    let Some(company) = repos.company().get()? else {
        return Ok(None);
    };
    if !is_active(person, repos)? {
        return Ok(None);
    }
    let guardians = repos.directory().guardians(person)?.into_iter();
    let guardians = guardians.filter(|row| row.can_book).map(|row| row.guardian);
    for reader in std::iter::once(person.clone()).chain(guardians) {
        let mailbox = repos.people().mailbox(&reader)?;
        let name = repos.people().name(&reader)?;
        let Some((mailbox, name)) = mailbox.zip(name) else {
            continue;
        };
        if is_active(&reader, repos)? {
            let locale = mailbox.language.clone();
            return Ok(Some(Recipient {
                person: reader,
                given_name: name.given,
                company: company.name,
                locale: locale.unwrap_or(company.default_locale),
                mailbox,
            }));
        }
    }
    Ok(None)
}

/// For an instructor, a booking that is with someone else by now is as good as cancelled.
fn is_true(news: BookingNews, row: &BookingRow, visit: &Visit, told: &Hearer<'_>) -> bool {
    let starts_at = visit.starts_at;
    if told.audience == Audience::Client {
        return news.is_true(row.state, starts_at, told.now);
    }
    let instructor = visit.place.session.staging.instructor.as_ref();
    let is_theirs = instructor == Some(told.person) && row.state == BookingState::Booked;
    let is_gone = news == BookingNews::Cancelled;
    is_theirs != is_gone && told.now < starts_at
}

struct Hearer<'a> {
    person: &'a Id<Person>,
    audience: Audience,
    now: Timestamp,
}

/// The email with all the news for a person. `None` if none of it is true any more.
pub(crate) fn news(
    repos: &dyn Repos,
    person: &Id<Person>,
    effect: &Id<EffectRow>,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let since = now.checked_sub(HELPS_FOR).unwrap_or(now);
    let rows = repos.news().take_news(person, effect, since)?;
    let Some(recipient) = recipient(person, repos)? else {
        return Ok(None);
    };
    let mut news: BTreeMap<(Audience, Id<Booking>), BookingNews> = BTreeMap::new();
    for row in rows {
        let told = news.entry((row.audience, row.booking)).or_insert(row.news);
        *told = told.then(row.news);
    }
    let mut told = Vec::new();
    for ((audience, booking), news) in news {
        let reader = Reader {
            person: &recipient.person,
            locale: &recipient.locale,
            audience,
        };
        let about = Hearer {
            person,
            audience,
            now,
        };
        let Some((row, visit)) = seen(&booking, &reader, repos)? else {
            continue;
        };
        if is_true(news, &row, &visit, &about) {
            told.push((audience, About::News(news), visit));
        }
    }
    Ok(sent(told, recipient, now))
}

/// The booking as it is now, if its studio is still live.
fn seen(
    booking: &Id<Booking>,
    reader: &Reader<'_>,
    repos: &dyn Repos,
) -> Result<Option<(BookingRow, Visit)>, DbFault> {
    let Some(row) = repos.bookings().get(booking)? else {
        return Ok(None);
    };
    let visit = visit(&row, reader, repos).map_err(fault)?;
    let visit = visit.filter(|visit| visit.place.state == MerchantState::Live);
    Ok(visit.map(|visit| (row, visit)))
}

fn sent(mut told: Vec<Told>, recipient: Recipient, now: Timestamp) -> Option<OutgoingMessage> {
    if told.is_empty() {
        return None;
    }
    told.sort_by_key(|(audience, about, visit)| (*audience, order(*about), visit.starts_at));
    let booked = told
        .iter()
        .filter(|(audience, about, _)| *audience == Audience::Client && goes_in_calendar(*about));
    let file = calendar::file(booked.map(|(_, _, visit)| visit), now);
    let letter = letter(&told, &recipient.header(now));
    Some(recipient.message(letter, file))
}

/// What is lost comes first.
fn order(about: About) -> u8 {
    match about {
        About::News(BookingNews::CalledOff) => 0,
        About::News(BookingNews::Cancelled) => 1,
        About::News(BookingNews::Moved) => 2,
        About::News(BookingNews::PlaceOffered) => 3,
        About::News(BookingNews::PlaceGiven) => 4,
        About::News(BookingNews::Booked) => 5,
        About::Reminder => 6,
    }
}

fn goes_in_calendar(about: About) -> bool {
    match about {
        About::News(BookingNews::Booked | BookingNews::PlaceGiven | BookingNews::Moved) => true,
        About::News(
            BookingNews::PlaceOffered | BookingNews::Cancelled | BookingNews::CalledOff,
        )
        | About::Reminder => false,
    }
}

/// The reminder of one visit. `None` if it begins at another time by now, or not at all.
pub(crate) fn reminder(
    repos: &dyn Repos,
    booking: &Id<Booking>,
    starts_at: Timestamp,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let Some(row) = repos.bookings().get(booking)? else {
        return Ok(None);
    };
    let Some(recipient) = recipient(&row.person, repos)? else {
        return Ok(None);
    };
    let reader = Reader {
        person: &recipient.person,
        locale: &recipient.locale,
        audience: Audience::Client,
    };
    let seen = seen(booking, &reader, repos)?;
    let visit = seen.map(|(_, visit)| visit).filter(|visit| {
        visit.starts_at == starts_at
            && now < starts_at
            && visit.state == BookingState::Booked
            && visit.place.session.state == SessionState::Open
    });
    let told = visit.map(|visit| (Audience::Client, About::Reminder, visit));
    Ok(sent(told.into_iter().collect(), recipient, now))
}
