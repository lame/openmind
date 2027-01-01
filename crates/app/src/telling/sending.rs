//! Turns the news that waits into one email, right before it is sent.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use openmind_core::booking::BookingState;
use openmind_core::id::{Booking, Id, Person};
use openmind_core::locale::Locale;
use openmind_core::schedule::SessionState;
use openmind_core::telling::{Audience, BookingNews, HELPS_FOR, JUST_TOLD, remind_at};
use openmind_ports::database::DbFault;
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::news::{Before, NewsRow};
use openmind_ports::repos::people::Mailbox;

use super::calendar;
use super::letters::{About, Header, Told, letter};
use super::visit::{Reader, Visit, known_before, visit};
use crate::jobs::fault;
use crate::texts::planning::Beside;
use crate::words::Letter;

/// Who reads an email about someone: they themselves, or whoever books for them.
pub(crate) struct Recipient {
    pub person: Id<Person>,
    pub given_name: String,
    pub company: String,
    pub locale: Locale,
    mailbox: Mailbox,
    address: Option<String>,
}

impl Recipient {
    pub fn header(&self, now: Timestamp) -> Header<'_> {
        Header {
            given_name: &self.given_name,
            company: &self.company,
            locale: &self.locale,
            now,
            address: self.address.as_deref(),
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
pub(crate) fn recipient(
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
                address: repos.company().address()?,
            }));
        }
    }
    Ok(None)
}

/// All that waits to be told about one booking.
struct Gathered {
    first: BookingNews,
    news: BookingNews,
    /// How the session was when they last heard of it.
    was: Option<Before>,
}

impl Gathered {
    fn new(row: NewsRow) -> Self {
        Self {
            first: row.news,
            news: row.news,
            was: row.was,
        }
    }

    /// An instructor only cares whether a session was in their calendar, and is now.
    fn for_instructor(&self, person: &Id<Person>, visit: &Visit) -> Option<BookingNews> {
        let instructor = visit.place.session.staging.instructor.as_ref();
        let had = self.first != BookingNews::Booked;
        let has = instructor == Some(person) && visit.state == BookingState::Booked;
        match (had, has) {
            (true, true) => Some(BookingNews::Moved),
            (true, false) => Some(BookingNews::Cancelled),
            (false, true) => Some(BookingNews::Booked),
            (false, false) => None,
        }
    }

    /// What is told, with the time it is about. `None` if nothing of it is true any more.
    fn told(
        self,
        person: &Id<Person>,
        reader: &Reader<'_>,
        repos: &dyn Repos,
        mut visit: Visit,
    ) -> Result<Option<Told>, DbFault> {
        let news = match reader.audience {
            Audience::Client => Some(self.news),
            Audience::Instructor => self.for_instructor(person, &visit),
        };
        let Some(news) = news else {
            return Ok(None);
        };
        let before = self.was.as_ref();
        let before = before.map(|was| known_before(was, &visit, reader, repos));
        let changed = before.transpose()?.flatten();
        if news == BookingNews::Moved && self.was.is_some() && changed.is_none() {
            return Ok(None);
        }
        let now = (visit.starts_at, visit.ends_at);
        let was = self.was.map(|was| (was.starts_at, was.ends_at));
        if goes_on(About::News(news)) {
            visit.was = changed;
        } else {
            // They never heard of the new time.
            (visit.starts_at, visit.ends_at) = was.unwrap_or(now);
        }
        Ok(Some((reader.audience, About::News(news), visit)))
    }
}

/// Whether to say it now. An instructor's news follows from their calendar, whatever became of the
/// booking.
fn is_true((audience, about, visit): &Told, now: Timestamp) -> bool {
    let About::News(news) = about else {
        return false;
    };
    let state = match (audience, news) {
        (Audience::Instructor, BookingNews::Cancelled) => BookingState::Cancelled,
        (Audience::Instructor | Audience::Client, _) => visit.state,
    };
    news.is_true(state, (visit.starts_at, visit.ends_at), now)
}

/// The email with all the news for a person. `None` if none of it is true any more.
pub(crate) fn news(
    repos: &dyn Repos,
    person: &Id<Person>,
    beside: &Beside<'_>,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let (effect, now) = (beside.email, beside.now);
    let since = now.checked_sub(HELPS_FOR).unwrap_or(now);
    let rows = repos.news().take_news(person, effect, since)?;
    let Some(recipient) = recipient(person, repos)? else {
        return Ok(None);
    };
    let mut gathered: BTreeMap<(Audience, Id<Booking>), Gathered> = BTreeMap::new();
    for row in rows {
        match gathered.entry((row.audience, row.booking.clone())) {
            Entry::Occupied(mut found) => {
                let one = found.get_mut();
                one.news = one.news.then(row.news);
            }
            Entry::Vacant(free) => {
                free.insert(Gathered::new(row));
            }
        }
    }
    let mut told = Vec::new();
    for ((audience, booking), one) in gathered {
        let reader = Reader {
            person: &recipient.person,
            locale: &recipient.locale,
            audience,
        };
        let visit = seen(&booking, &reader, repos)?.map(|(_, visit)| visit);
        let one = visit.map(|visit| one.told(person, &reader, repos, visit));
        let one = one.transpose()?.flatten();
        if let Some(one) = one.filter(|one| is_true(one, now)) {
            told.push(one);
        } else {
            repos.news().forget_news(effect, &booking, audience)?;
        }
    }
    sort(&mut told);
    beside.text_of_visits(&told, &recipient.person, repos)?;
    sent(&told, recipient, repos, now)
}

/// The booking as it is now, if its studio is still live.
pub(crate) fn seen(
    booking: &Id<Booking>,
    reader: &Reader<'_>,
    repos: &dyn Repos,
) -> Result<Option<(BookingRow, Visit)>, DbFault> {
    let Some(row) = repos.bookings().get(booking)? else {
        return Ok(None);
    };
    let visit = visit(&row, reader, repos).map_err(fault)?;
    let visit = visit.filter(|visit| visit.place.live.is_some());
    Ok(visit.map(|visit| (row, visit)))
}

fn sort(told: &mut [Told]) {
    told.sort_by_key(|(audience, about, visit)| (*audience, order(*about), visit.starts_at));
}

/// Whether one of those who come has yet to fill in a form for what they have booked.
fn asks_for_form(told: &[Told], repos: &dyn Repos, now: Timestamp) -> Result<bool, DbFault> {
    let coming = told.iter().filter(|(audience, about, _)| {
        *audience == Audience::Client && (goes_on(*about) || *about == About::Reminder)
    });
    let who: BTreeSet<_> = coming.map(|(_, _, visit)| &visit.client).collect();
    for person in who {
        if !repos.forms().asked_of(person, now)?.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn sent(
    told: &[Told],
    recipient: Recipient,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    if told.is_empty() {
        return Ok(None);
    }
    let booked = told
        .iter()
        .filter(|(audience, about, _)| *audience == Audience::Client && goes_on(*about));
    let file = calendar::file(booked.map(|(_, _, visit)| visit), now);
    let asks = asks_for_form(told, repos, now)?;
    let letter = letter(told, asks, &recipient.header(now));
    Ok(Some(recipient.message(letter, file)))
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

/// It takes place, and they come. So it belongs in their calendar.
fn goes_on(about: About) -> bool {
    match about {
        About::News(BookingNews::Booked | BookingNews::PlaceGiven | BookingNews::Moved) => true,
        About::News(
            BookingNews::PlaceOffered | BookingNews::Cancelled | BookingNews::CalledOff,
        )
        | About::Reminder => false,
    }
}

/// The reminder of one visit. `None` if it begins at another time by now, or not at all, if they
/// want none or want it at another time, or if they have just been told of something new about it.
pub(crate) fn reminder(
    repos: &dyn Repos,
    booking: &Id<Booking>,
    (starts_at, at): (Timestamp, Timestamp),
    beside: &Beside<'_>,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let now = beside.now;
    let Some(row) = repos.bookings().get(booking)? else {
        return Ok(None);
    };
    let since = now.checked_sub(JUST_TOLD).unwrap_or(now);
    let is_known = repos.news().told_since(booking, since)?;
    let recipient = recipient(&row.person, repos)?;
    let Some(recipient) = recipient.filter(|_| !is_known) else {
        return Ok(None);
    };
    let reader = Reader {
        person: &recipient.person,
        locale: &recipient.locale,
        audience: Audience::Client,
    };
    let wish = repos.news().reminder_wish(&row.person)?;
    let Some((row, visit)) = seen(booking, &reader, repos)? else {
        return Ok(None);
    };
    let hours = wish.unwrap_or(visit.place.rules.booking.remind_hours);
    let is_so = visit.starts_at == starts_at
        && now < starts_at
        && remind_at(hours, row.created_at, starts_at) == Some(at)
        && visit.state == BookingState::Booked
        && visit.place.session.state == SessionState::Open;
    let told = is_so.then_some((Audience::Client, About::Reminder, visit));
    let told: Vec<_> = told.into_iter().collect();
    beside.text_of_visits(&told, &recipient.person, repos)?;
    sent(&told, recipient, repos, now)
}
