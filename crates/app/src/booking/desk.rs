//! What the front desk does: booking for a client, and saying who came.

use openmind_contract::bookings::{
    BookForClient, BookingCancelled, BookingMade, CheckIn, ForgiveBooking, MarkNoShow, UndoCheckIn,
    UsePass, WhenFull,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::booking::policy::MissedRule;
use openmind_core::booking::{
    AskedBy, BookingAsk, BookingEvent, BookingState, Ended, IfFull, PayWish, Uses, can_check_in,
};
use openmind_core::id::{Booking, Id, Studio};
use openmind_core::pass::{PassFacts, PassUse, Wish, choose};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::bookings::{BookingRow, BookingSource, PaidWith};

use super::cancel::found;
use super::client::made;
use super::settle::is_settled;
use super::{
    Guest, Place, book, end, later, leads_it, sees_who_comes, step, waitlist, works_the_desk,
};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::deposits::{ask_for_the_rest, is_there_after_all, not_there, or_kept};
use crate::fees::{Cost, end_with_fee, has_fee, no_fee};
use crate::passes;

/// A booking in this studio, with its session.
fn here(
    id: &Id<Booking>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<(BookingRow, Place), Stop> {
    let row = found(id, repos)?;
    let place = Place::in_studio(&row.session, studio, repos)?;
    place.check_ours()?;
    Ok((row, place))
}

impl Command for BookForClient {
    type Done = BookingMade;
    const FACTS: Facts = Facts {
        name: "book_for_client",
        path: "/api/v1/desk/book",
        title: "Book for a client",
        description: "Books a place for a client, also shortly after the start. It takes the visit from a pass of theirs. Without one they pay at the desk.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            session_id: Id::example(1),
            person_id: Id::example(1),
            attendance: None,
            pass_id: None,
            pays_at_desk: false,
            when_full: WhenFull::Refuse,
        }
    }

    fn needs(&self) -> Need {
        works_the_desk(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BookingMade, Stop> {
        let place = Place::in_studio(&self.session_id, &self.studio_id, repos)?;
        place.check_ours()?;
        if place.option.is_some() {
            // It belongs to the client who booked it.
            return Err(ProblemCode::NotFound.into());
        }
        let wish = BookingAsk {
            by: AskedBy::Staff,
            mode: self.attendance.unwrap_or(place.usual_mode()),
            pay: match &self.pass_id {
                _ if self.pays_at_desk => PayWish::AtDesk,
                Some(pass) => PayWish::Pass(Wish::This(pass.clone())),
                None => PayWish::PassOrDesk,
            },
            if_full: match self.when_full {
                WhenFull::Refuse => IfFull::Refuse,
                WhenFull::Wait => IfFull::Wait,
                WhenFull::AddPlace => IfFull::AddPlace,
            },
        };
        let guest = Guest {
            person: &self.person_id,
            source: BookingSource::Staff,
            by: None,
        };
        Ok(made(book(&place, &guest, &wish, repos, ask)?))
    }
}

/// Someone was marked as missing and got the visit back, and then came after all.
fn take_again(
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Some(pass) = repos.passes().last_of(&row.id)? else {
        return Ok(());
    };
    if repos.passes().used_by(&row.id)?.is_some() {
        return Ok(());
    }
    // If the pass is of no use any more, the roster shows that the visit is still to be paid.
    match used_for(row, place, &Wish::This(pass), repos)? {
        Some(used) => Ok(passes::take(&used, &row.id, repos, ask)?),
        None => Ok(()),
    }
}

/// The same for a visit that is paid for afterwards, also with a pass that was bought since.
pub fn used_since(
    row: &BookingRow,
    place: &Place,
    wish: &Wish,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<PassUse>, Stop> {
    let on_time = used_for(row, place, wish, repos)?;
    if on_time.is_some() {
        return Ok(on_time);
    }
    let today = place.studio.time_zone.day(ask.now);
    let visit_on = place.session.slot.day;
    let held = held_by(row, repos)?.into_iter();
    let held: Vec<_> = held
        .map(|pass| pass.bought_since(visit_on, today))
        .collect();
    Ok(pick(&held, place, wish))
}

/// The old system still takes visits from those that follow.
fn held_by(row: &BookingRow, repos: &dyn Repos) -> Result<Vec<PassFacts>, DbFault> {
    let held = repos.passes().of(&row.person)?.into_iter();
    let held = held.filter(|pass| !pass.followed);
    Ok(held.map(|pass| pass.facts).collect())
}

fn pick(held: &[PassFacts], place: &Place, wish: &Wish) -> Option<PassUse> {
    let session = place.facts();
    choose(held, &session.cover, session.uses, wish).ok()
}

pub fn used_for(
    row: &BookingRow,
    place: &Place,
    wish: &Wish,
    repos: &dyn Repos,
) -> Result<Option<PassUse>, Stop> {
    Ok(pick(&held_by(row, repos)?, place, wish))
}

/// Checks someone in, with all that follows for what they pay.
pub(super) fn came(
    row: BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BookingRow, Stop> {
    let was_missing = row.state == BookingState::NoShow;
    let row = step(row, BookingEvent::CheckedIn, None, repos, ask)?;
    take_again(&row, place, repos, ask)?;
    if was_missing {
        no_fee(&row.id, repos, ask)?;
        is_there_after_all(&row, place, repos, ask)?;
    }
    ask_for_the_rest(&row, place, repos, ask)?;
    Ok(row)
}

impl Command for CheckIn {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "check_in",
        path: "/api/v1/desk/check-in",
        title: "Check in",
        description: "Notes that someone came. Instructors can do it for their own sessions. It is possible from twelve hours before the start to a day after the end.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            booking_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::in_session_of(&self.booking_id, &self.studio_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let (row, place) = here(&self.booking_id, &self.studio_id, repos)?;
        leads_it(&place.session, ask)?;
        if !can_check_in(&place.facts(), ask.now) {
            return Err(ProblemCode::NotOpen.into());
        }
        if row.state == BookingState::Attended {
            return Ok(Done {});
        }
        if is_settled(&place, repos)? {
            return Err(ProblemCode::NotOpen.into());
        }
        came(row, &place, repos, ask)?;
        Ok(Done {})
    }
}

impl Command for UndoCheckIn {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "undo_check_in",
        path: "/api/v1/desk/undo-check-in",
        title: "Undo a check-in",
        description: "Takes a check-in back, up to a day after the end.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            booking_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::in_session_of(&self.booking_id, &self.studio_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let (row, place) = here(&self.booking_id, &self.studio_id, repos)?;
        leads_it(&place.session, ask)?;
        if is_settled(&place, repos)? {
            return Err(ProblemCode::NotOpen.into());
        }
        let row = step(row, BookingEvent::CheckInUndone, None, repos, ask)?;
        not_there(&row, &place, repos, ask)?;
        Ok(Done {})
    }
}

impl Command for MarkNoShow {
    type Done = BookingCancelled;
    const FACTS: Facts = Facts {
        name: "mark_no_show",
        path: "/api/v1/desk/no-show",
        title: "Mark as missing",
        description: "Notes that someone did not come. The studio's rules say whether the visit is used up. A day after the end it happens by itself to whoever was not checked in.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            booking_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about::in_session_of(&self.booking_id, &self.studio_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BookingCancelled, Stop> {
        let (row, place) = here(&self.booking_id, &self.studio_id, repos)?;
        leads_it(&place.session, ask)?;
        if ask.now < place.session.slot.starts_at || is_settled(&place, repos)? {
            return Err(ProblemCode::NotOpen.into());
        }
        let ended = Ended {
            event: BookingEvent::NotSeen,
            uses: match place.rules.booking.no_show {
                // Whoever pays the fee gets the visit back. That depends on the pass.
                MissedRule::KeepUse | MissedRule::DoNotMark | MissedRule::Fee => Uses::Keep,
                MissedRule::GiveBack => Uses::GiveBack,
            },
        };
        let ended = or_kept(ended, &row.id, &place, repos)?;
        if ended.uses == Uses::Keep {
            later::pay_now(&row, &place, repos, ask)?;
        }
        let Cost { over, fee, .. } = end_with_fee(row, ended, &place, repos, ask)?;
        Ok(BookingCancelled {
            state: over.row.state,
            visit_returned: over.returned,
            fee,
        })
    }
}

impl Command for ForgiveBooking {
    type Done = BookingCancelled;
    const FACTS: Facts = Facts {
        name: "forgive_booking",
        path: "/api/v1/desk/forgive",
        title: "Let it pass",
        description: "Lets a late cancel or a missed visit pass. The visit goes back to the pass it came from.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            booking_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        works_the_desk(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BookingCancelled, Stop> {
        let (row, place) = here(&self.booking_id, &self.studio_id, repos)?;
        let ended = Ended {
            event: BookingEvent::Forgiven,
            uses: Uses::GiveBack,
        };
        let over = end(row, ended, repos, ask)?;
        no_fee(&over.row.id, repos, ask)?;
        waitlist::fill(&place, repos, ask)?;
        Ok(BookingCancelled {
            state: over.row.state,
            visit_returned: over.returned,
            fee: None,
        })
    }
}

fn paid_with(row: &BookingRow, repos: &dyn Repos) -> Result<PaidWith, Stop> {
    let mut roster = repos.bookings().roster(&row.session)?.into_iter();
    let line = roster.find(|line| line.booking.id == row.id);
    // Whoever is not on the list has nothing to pay.
    Ok(line.map_or(PaidWith::Pass, |line| line.payment))
}

/// Also if there is a bill for it, or was one that was let go.
pub fn is_paid(row: &BookingRow, repos: &dyn Repos) -> Result<bool, Stop> {
    Ok(paid_with(row, repos)? != PaidWith::Nothing)
}

impl Command for UsePass {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "use_pass",
        path: "/api/v1/desk/use-pass",
        title: "Pay with a pass",
        description: "Takes the visit of a booking that is still to be paid from a pass of the client. If there is a bill for it, nobody has to pay that any more, and a deposit goes back.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::BookForPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            booking_id: Id::example(1),
            pass_id: None,
        }
    }

    fn needs(&self) -> Need {
        works_the_desk(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let (row, place) = here(&self.booking_id, &self.studio_id, repos)?;
        let has_place = matches!(
            row.state,
            BookingState::Booked | BookingState::Attended | BookingState::NoShow
        );
        let paid = paid_with(&row, repos)?;
        let is_paid = matches!(paid, PaidWith::Pass | PaidWith::Order);
        // Whoever owes the fee has the visit back. It has to be let go first.
        if !has_place || is_paid || has_fee(&row.id, repos)? {
            return Err(ProblemCode::NotOpen.into());
        }
        let wish = self.pass_id.clone().map_or(Wish::Best, Wish::This);
        let used = used_since(&row, &place, &wish, repos, ask)?;
        let used = used.ok_or(ProblemCode::NoUsablePass)?;
        if matches!(paid, PaidWith::Bill | PaidWith::Deposit) {
            // The pass pays it instead.
            passes::give_back(&row.id, repos, ask)?;
        }
        passes::take(&used, &row.id, repos, ask)?;
        if is_settled(&place, repos)? {
            passes::earned(&row.id, &place, repos, ask)?;
        }
        Ok(Done {})
    }
}
