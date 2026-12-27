//! Plans the text that goes beside an email, while the email is written.

use jiff::Timestamp;
use openmind_core::id::{Booking, EffectRow, Id, Kind, Merchant, Person};
use openmind_core::sign_in::after;
use openmind_core::telling::{Audience, BookingNews, HELPS_FOR};
use openmind_core::texting::{Matter, TextKind, text_at};
use openmind_core::zone::Zone;
use openmind_ports::ambient::IdSource;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect, TextAbout};
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::schedule::SessionRow;
use openmind_ports::repos::substitutes::SubstitutionRow;

use super::accounts::working;
use super::mine::wants;
use crate::action::Ask;
use crate::telling::letters::{About, Told};

/// The month a text counts in, where the merchant is.
pub(crate) fn month(merchant: &MerchantRow, now: Timestamp) -> String {
    let day = merchant.zone.day(now);
    format!("{:04}-{:02}", day.year(), day.month())
}

/// One text that is to go out.
pub(super) struct Plan<'a> {
    pub person: &'a Id<Person>,
    pub merchant: &'a Id<Merchant>,
    pub about: TextAbout,
    pub run_after: Timestamp,
    pub until: Timestamp,
    /// Planning the same again keeps the first.
    pub once_key: String,
}

impl Plan<'_> {
    pub fn add(
        self,
        repos: &dyn Repos,
        (ids, now): (&dyn IdSource, Timestamp),
    ) -> Result<(), DbFault> {
        let id = ids.next(EffectRow::PREFIX);
        let id = id.parse().map_err(|_| DbFault::Corrupt { column: "id" })?;
        let effect = NewEffect {
            id,
            once_key: self.once_key,
            lane: format!("texts:{}", self.person),
            effect: Effect::SendText {
                person: self.person.clone(),
                merchant: self.merchant.clone(),
                about: self.about,
            },
            merchant: Some(self.merchant.clone()),
            run_after: self.run_after,
            give_up_at: self.until,
        };
        repos.effects().add(&effect, now)
    }
}

/// One text, before we know whether it goes.
struct Text<'a> {
    person: &'a Id<Person>,
    merchant: &'a Id<Merchant>,
    about: TextAbout,
    matter: Matter,
    zone: &'a Zone,
    until: Timestamp,
    /// What it says. An email that is tried again brings no second text, unless there is other news.
    says: String,
}

/// What a text needs to know of the email that it goes beside.
#[derive(Clone, Copy)]
pub(crate) struct Beside<'a> {
    pub email: &'a Id<EffectRow>,
    pub ids: &'a dyn IdSource,
    pub now: Timestamp,
}

/// What is worth a text. The rest can wait until they look at their email.
fn kind((audience, about, _): &Told) -> Option<TextKind> {
    if *audience == Audience::Instructor {
        return None;
    }
    match about {
        About::Reminder => Some(TextKind::Reminder),
        About::News(BookingNews::PlaceOffered) => Some(TextKind::PlaceOffered),
        About::News(BookingNews::CalledOff) => Some(TextKind::CalledOff),
        About::News(BookingNews::Moved) => Some(TextKind::Moved),
        About::News(BookingNews::Booked | BookingNews::PlaceGiven | BookingNews::Cancelled) => None,
    }
}

impl Beside<'_> {
    fn plan(&self, text: Text<'_>, repos: &dyn Repos) -> Result<(), DbFault> {
        let is_wanted = wants(text.person, repos)? && working(text.merchant, repos)?.is_some();
        let run_after = text_at(self.now, text.matter, text.zone);
        if !is_wanted || run_after >= text.until {
            return Ok(());
        }
        let plan = Plan {
            person: text.person,
            merchant: text.merchant,
            about: text.about,
            run_after,
            until: text.until,
            once_key: format!("text:{}:{}", self.email, text.says),
        };
        plan.add(repos, (self.ids, self.now))
    }

    /// One text for all of it: the first thing in the email, and how much more there is.
    pub(crate) fn text_of_visits(
        &self,
        told: &[Told],
        person: &Id<Person>,
        repos: &dyn Repos,
    ) -> Result<(), DbFault> {
        let mut worth = told.iter().filter_map(|one| Some((kind(one)?, &one.2)));
        let Some((news, visit)) = worth.next() else {
            return Ok(());
        };
        let is_called_off = news == TextKind::CalledOff;
        let booking: Id<Booking> = visit.booking.clone();
        let starts = visit.starts_at.as_millisecond();
        let text = Text {
            says: format!("{booking}:{news:?}:{starts}"),
            person,
            merchant: &visit.place.rules.merchant,
            about: TextAbout::Visit {
                booking,
                news,
                starts_at: visit.starts_at,
                more: worth.count(),
            },
            matter: Matter {
                starts_at: Some(visit.starts_at),
                is_called_off,
            },
            zone: &visit.place.studio.time_zone,
            until: if is_called_off {
                visit.ends_at
            } else {
                visit.starts_at
            },
        };
        self.plan(text, repos)
    }

    pub(crate) fn text_of_substitute(
        &self,
        row: &SubstitutionRow,
        session: &SessionRow,
        person: &Id<Person>,
        repos: &dyn Repos,
    ) -> Result<(), DbFault> {
        let mut studios = repos.places().studios()?.into_iter();
        let studio = studios.find(|studio| studio.id == session.studio);
        let rules = repos.places().rules(&session.studio)?;
        let Some((studio, rules)) = studio.zip(rules) else {
            return Ok(());
        };
        let text = Text {
            says: format!("{}:{}", row.id, row.version),
            person,
            merchant: &rules.merchant,
            about: TextAbout::Substitute {
                substitution: row.id.clone(),
                version: row.version,
            },
            matter: Matter {
                starts_at: Some(row.starts_at),
                is_called_off: false,
            },
            zone: &studio.time_zone,
            until: row.starts_at,
        };
        self.plan(text, repos)
    }
}

/// The first text to someone, or to a new number.
pub(super) fn plan_welcome(
    person: &Id<Person>,
    merchant: &Id<Merchant>,
    since: Timestamp,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(), DbFault> {
    let id: Id<EffectRow> = ask.new_id()?;
    let plan = Plan {
        person,
        merchant,
        about: TextAbout::Welcome { since },
        run_after: ask.now,
        until: after(ask.now, HELPS_FOR),
        once_key: format!("welcome:{id}"),
    };
    plan.add(repos, (ask.ids, ask.now))
}
