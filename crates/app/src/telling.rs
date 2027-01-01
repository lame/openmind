//! Emails about bookings. Whatever changes a booking notes the news here, in the same transaction.
//! A minute later one email tells a person all of it, as it is by then.

use jiff::Timestamp;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::Actor;
use openmind_core::booking::BookingState;
use openmind_core::id::{Id, Merchant, Person, Service, Studio};
use openmind_core::service::ServiceKind;
use openmind_core::sign_in::after;
use openmind_core::telling::{Audience, BookingNews, HELPS_FOR, tell_at};
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::news::{Before, NewsRow};
use openmind_ports::repos::schedule::SessionRow;

use crate::action::{Ask, Stop};
use crate::lines;

pub(crate) mod bills;
pub(crate) mod board;
pub(crate) mod calendar;
pub(crate) mod card_code;
pub(crate) mod dates;
pub(crate) mod letters;
pub(crate) mod numbers;
pub(crate) mod receipts;
pub mod reminders;
pub mod requests;
pub(crate) mod sending;
pub mod substitutes;
pub(crate) mod visit;

/// The merchant whose clients are told. Only a live one writes to anyone, so what was booked while
/// a studio is being set up, or is brought over from another system, is told to nobody.
fn live_merchant(session: &SessionRow, repos: &dyn Repos) -> Result<Option<Id<Merchant>>, Stop> {
    let rules = repos.places().rules(&session.studio)?;
    let rules = rules.ok_or(ProblemCode::NotFound)?;
    let mut merchants = repos.books().merchants()?.into_iter();
    let merchant = merchants.find(|merchant| merchant.id == rules.merchant);
    let line = lines::of_session(session, repos)?;
    let is_live = merchant.is_some_and(|merchant| merchant.live(Some(line)).is_some());
    Ok(is_live.then_some(rules.merchant))
}

/// Whether clients get emails about the sessions of a studio, for many at once.
pub(crate) struct Tells {
    merchant: Option<MerchantRow>,
    kinds: Vec<(Id<Service>, ServiceKind)>,
}

impl Tells {
    pub(crate) fn of(studio: &Id<Studio>, repos: &dyn Repos) -> Result<Self, DbFault> {
        let seller = repos.places().rules(studio)?.map(|rules| rules.merchant);
        let mut merchants = repos.books().merchants()?.into_iter();
        Ok(Self {
            merchant: merchants.find(|merchant| seller.as_ref() == Some(&merchant.id)),
            kinds: repos.services().kinds()?,
        })
    }

    /// Nobody hears of one that is over, and of any before the business is live.
    pub(crate) fn clients_of(&self, session: &SessionRow, now: Timestamp) -> bool {
        let line = lines::of_session_among(session, &self.kinds);
        let merchant = self.merchant.as_ref();
        merchant.is_some_and(|one| one.live(Some(line)).is_some()) && now < session.slot.ends_at
    }
}

fn note(
    row: &NewsRow,
    (merchant, starts_at): (&Id<Merchant>, Timestamp),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    repos.news().add_news(row, ask.now)?;
    let person = &row.person;
    let run_after = tell_at(ask.now, starts_at);
    let effect = NewEffect {
        id: ask.new_id()?,
        // All that one change brings about is one email.
        once_key: format!("tell_of_bookings:{person}:{}", ask.now.as_millisecond()),
        lane: format!("person:{person}"),
        effect: Effect::TellOfBookings(person.clone()),
        merchant: Some(merchant.clone()),
        run_after,
        give_up_at: after(run_after, HELPS_FOR),
    };
    Ok(repos.effects().add(&effect, ask.now)?)
}

/// Whoever gives a private session hears of what others do to their calendar.
fn instructor<'a>(session: &'a SessionRow, ask: &Ask<'_>) -> Option<&'a Id<Person>> {
    let instructor = session.staging.instructor.as_ref();
    instructor.filter(|one| session.private.is_some() && ask.person().ok() != Some(one))
}

/// Something happened to one booking.
pub(crate) fn of_booking(
    row: &BookingRow,
    news: BookingNews,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if news == BookingNews::Booked && matches!(ask.actor, Actor::Job(_)) {
        // The next weeks of a standing time. They know of it, and are reminded of each.
        return Ok(());
    }
    let session = repos.schedule().session(&row.session)?;
    let session = session.ok_or(ProblemCode::NotFound)?;
    let Some(merchant) = live_merchant(&session, repos)? else {
        return Ok(());
    };
    let client = NewsRow {
        person: row.person.clone(),
        booking: row.id.clone(),
        audience: Audience::Client,
        news,
        was: None,
    };
    let when = session.slot.starts_at;
    note(&client, (&merchant, when), repos, ask)?;
    if let Some((person, news)) = instructor(&session, ask).zip(news.for_instructor()) {
        let instructor = NewsRow {
            person: person.clone(),
            audience: Audience::Instructor,
            news,
            ..client
        };
        note(&instructor, (&merchant, when), repos, ask)?;
    }
    Ok(())
}

/// What the instructors hear when a private session moves: the one who had it, and the one who has
/// it now.
fn for_instructors<'a>(
    was: &'a SessionRow,
    now: &'a SessionRow,
    ask: &Ask<'_>,
) -> Vec<(&'a Id<Person>, BookingNews)> {
    let (before, after) = (instructor(was, ask), instructor(now, ask));
    if before == after && was.staging.instructor == now.staging.instructor {
        return after
            .map(|one| (one, BookingNews::Moved))
            .into_iter()
            .collect();
    }
    let gone = before.map(|one| (one, BookingNews::Cancelled));
    let new = after.map(|one| (one, BookingNews::Booked));
    gone.into_iter().chain(new).collect()
}

/// A session has another time, room or instructor. Whoever only waits for it hears of the time once
/// they get a place.
pub(crate) fn of_session(
    was: &SessionRow,
    now: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let same_place = was.staging.room == now.staging.room;
    let same_person = was.staging.instructor == now.staging.instructor;
    if was.slot == now.slot && same_place && same_person {
        return Ok(());
    }
    let Some(merchant) = live_merchant(now, repos)? else {
        return Ok(());
    };
    let before = Before::of(was);
    let soonest = was.slot.starts_at.min(now.slot.starts_at);
    let rows = repos.bookings().live_in(&now.id)?.into_iter();
    for row in rows.filter(|row| row.state == BookingState::Booked) {
        let client = (&row.person, Audience::Client, BookingNews::Moved);
        let instructors = for_instructors(was, now, ask).into_iter();
        let instructors = instructors.map(|(person, news)| (person, Audience::Instructor, news));
        for (person, audience, news) in std::iter::once(client).chain(instructors) {
            let news = NewsRow {
                person: person.clone(),
                booking: row.id.clone(),
                audience,
                news,
                was: (news != BookingNews::Booked).then(|| before.clone()),
            };
            note(&news, (&merchant, soonest), repos, ask)?;
        }
    }
    Ok(())
}
