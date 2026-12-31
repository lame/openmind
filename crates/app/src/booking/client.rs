//! A client books for themselves, or for someone they look after.

use openmind_contract::bookings::{BookSession, BookingMade};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::booking::{AskedBy, BookingAsk, IfFull, PayWish};
use openmind_core::id::{Id, Pass};
use openmind_core::pass::Wish;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::{BookingRow, BookingSource};

use super::paying::check_not_too_many;
use super::{Guest, Place, book, current};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::family::on_behalf_of;
use crate::fees::agree;

pub fn made(row: BookingRow) -> BookingMade {
    BookingMade {
        booking_id: row.id,
        state: row.state,
        kept_until: row.runs_out_at,
    }
}

pub fn wish(pass: Option<&Id<Pass>>) -> PayWish {
    PayWish::Pass(pass.map_or(Wish::Best, |pass| Wish::This(pass.clone())))
}

impl Command for BookSession {
    type Done = BookingMade;
    const FACTS: Facts = Facts {
        name: "book_session",
        path: "/api/v1/bookings/create",
        title: "Book a place",
        description: "Books a place for the person who asks, or for someone they look after, and takes the visit from a pass. Also takes a place that was offered from the waitlist. When it is full it is refused, unless `wait` asks for a place in line.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::BookForMe),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::AboutHidden;

    fn example() -> Self {
        Self {
            session_id: Id::example(1),
            person_id: None,
            attendance: None,
            pass_id: None,
            wait: false,
            agrees_to_fees: None,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BookingMade, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        let place = Place::for_clients(&self.session_id, repos)?;
        if place.live.is_none() {
            return Err(ProblemCode::NotLive.into());
        }
        // Whoever has a booking or an offer already goes on with it.
        if current(&place, &person, repos, ask.now)?.is_none() {
            place.check_single(&person, repos)?;
        }
        let wish = BookingAsk {
            by: AskedBy::Client,
            mode: self.attendance.unwrap_or(place.usual_mode()),
            pay: wish(self.pass_id.as_ref()),
            if_full: if self.wait {
                IfFull::Wait
            } else {
                IfFull::Refuse
            },
        };
        let guest = Guest {
            person: &person,
            source: BookingSource::Client,
            by: None,
        };
        let row = book(&place, &guest, &wish, repos, ask)?;
        check_not_too_many(&row, repos, ask)?;
        agree(&row.id, self.agrees_to_fees.as_ref(), repos, ask)?;
        Ok(made(row))
    }
}
