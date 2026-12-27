//! Plans one time, changes it, and cancels it.

use jiff::civil::Date;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::schedule::{
    CancelSession, ChangeSession, CreateSession, OpenSession, Plan, SessionCreated,
};
use openmind_core::access::{ApiScope, Need};
use openmind_core::id::{Id, Person, Service, Session, Studio};
use openmind_core::schedule::{Changed, SessionState, Slot};
use openmind_ports::repos::schedule::{SessionRow, Staging};
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Stop};
use crate::booking::cancel::session_cancelled;
use crate::booking::waitlist;
use crate::courses::session_moved;
use crate::form::Form;
use crate::places::kept;
use crate::plan::{
    Planned, Setting, check_free_for_class, edits, example_plan, read_plan, setting, slot_on,
};
use crate::substitutes::follow;
use crate::telling::of_session;

pub const LONGEST_REASON: usize = 300;

/// What a person says about one time.
struct Said<'a> {
    day: &'a str,
    plan: &'a Plan,
    service: &'a Id<Service>,
}

/// When it is, and what it takes. It cannot be over already.
fn read(
    said: &Said<'_>,
    setting: &Setting,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(Slot, Staging), Stop> {
    let mut form = Form::default();
    let day: Result<Date, _> = form.read("day", said.day);
    let studio = &setting.studio;
    let planned = read_plan(&mut form, said.plan, said.service, &studio.id, repos)?;
    form.finish()?;
    let Planned {
        time,
        minutes,
        staging,
    } = planned;
    let slot = slot_on(&studio.time_zone, day?, time, minutes)?;
    let mut form = Form::default();
    form.check("day", slot.ends_at > ask.now);
    form.finish()?;
    Ok((slot, staging))
}

/// One that is still to come, in this studio.
fn coming(id: &Id<Session>, studio: &Id<Studio>, repos: &dyn Repos) -> Result<SessionRow, Stop> {
    let row = repos.schedule().session(id)?;
    let row = row
        .filter(|row| row.studio == *studio)
        .ok_or(ProblemCode::NotFound)?;
    match row.state {
        SessionState::Draft | SessionState::Open => Ok(row),
        SessionState::Cancelled | SessionState::Finished => Err(ProblemCode::NotOpen.into()),
    }
}

fn note(event: &DomainEvent, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    repos.events().add(event, ask.actor, ask.now)?;
    Ok(Done {})
}

impl Command for CreateSession {
    type Done = SessionCreated;
    const FACTS: Facts = Facts {
        name: "create_session",
        path: "/api/v1/sessions/create",
        title: "Plan one time",
        description: "Plans a class, workshop or course once. A room and an instructor are never in two places at the same time.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            service_id: Id::example(1),
            day: "2027-01-05".to_owned(),
            plan: example_plan(),
            draft: false,
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SessionCreated, Stop> {
        let setting = setting(&self.studio_id, repos, ask)?;
        let said = Said {
            day: &self.day,
            plan: &self.plan,
            service: &self.service_id,
        };
        let (slot, staging) = read(&said, &setting, repos, ask)?;
        let row = SessionRow {
            id: ask.new_id()?,
            service: self.service_id.clone(),
            studio: setting.studio.id,
            in_series: None,
            course: None,
            slot,
            staging,
            private: None,
            state: if self.draft {
                SessionState::Draft
            } else {
                SessionState::Open
            },
            changed: Changed::default(),
            cancelled_reason: None,
            version: 1,
        };
        check_free_for_class(&row, None, repos, ask.now)?;
        repos.schedule().add_session(&row)?;
        let session_id = row.id.clone();
        note(&DomainEvent::SessionPlanned { session: row.id }, repos, ask)?;
        Ok(SessionCreated { session_id })
    }
}

/// What the series must leave alone from now on.
fn changed(row: &SessionRow, slot: &Slot, staging: &Staging) -> Changed {
    let old = &row.staging;
    let places = (staging.capacity, staging.online_capacity);
    row.changed
        .and(Changed::TIME, *slot != row.slot)
        .and(Changed::ROOM, staging.room != old.room)
        .and(Changed::INSTRUCTOR, staging.instructor != old.instructor)
        .and(
            Changed::PLACES,
            places != (old.capacity, old.online_capacity),
        )
}

impl Command for ChangeSession {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_session",
        path: "/api/v1/sessions/change",
        title: "Change one time",
        description: "Replaces the day, time, places, room and instructor of one time. The rest of its series stays as it is.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            session_id: Id::example(1),
            day: "2027-01-05".to_owned(),
            plan: example_plan(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let setting = setting(&self.studio_id, repos, ask)?;
        let was = coming(&self.session_id, &self.studio_id, repos)?;
        let said = Said {
            day: &self.day,
            plan: &self.plan,
            service: &was.service,
        };
        let (slot, staging) = read(&said, &setting, repos, ask)?;
        let row = SessionRow {
            changed: changed(&was, &slot, &staging),
            slot,
            staging,
            version: self.version,
            ..was.clone()
        };
        check_free_for_class(&row, Some(&was), repos, ask.now)?;
        kept(repos.schedule().change_session(&row)?)?;
        session_moved(&was, &row, repos, ask)?;
        // There may be more places now.
        waitlist::after_change(&row, repos, ask)?;
        of_session(&was, &row, repos, ask)?;
        follow(&was.slot, &row, repos, ask)?;
        note(&DomainEvent::SessionChanged { session: row.id }, repos, ask)
    }
}

impl Command for OpenSession {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "open_session",
        path: "/api/v1/sessions/open",
        title: "Show a draft",
        description: "Shows a planned time to everyone.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            session_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = coming(&self.session_id, &self.studio_id, repos)?;
        if row.state == SessionState::Open {
            return Ok(Done {});
        }
        if row.course.is_some() {
            // A course is shown as a whole, with `open_course_run`.
            return Err(ProblemCode::NotOpen.into());
        }
        let row = SessionRow {
            state: SessionState::Open,
            ..row
        };
        kept(repos.schedule().change_session(&row)?)?;
        note(&DomainEvent::SessionOpened { session: row.id }, repos, ask)
    }
}

/// Puts someone else in front of it, and leaves the rest as it is.
pub fn give_to(
    was: &SessionRow,
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let staging = Staging {
        instructor: Some(person.clone()),
        ..was.staging.clone()
    };
    let row = SessionRow {
        changed: changed(was, &was.slot, &staging),
        staging,
        ..was.clone()
    };
    check_free_for_class(&row, Some(was), repos, ask.now)?;
    kept(repos.schedule().change_session(&row)?)?;
    of_session(was, &row, repos, ask)?;
    note(&DomainEvent::SessionChanged { session: row.id }, repos, ask)?;
    Ok(())
}

/// Cancels it, with everything that was booked.
pub fn call_off(row: SessionRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let row = SessionRow {
        state: SessionState::Cancelled,
        ..row
    };
    kept(repos.schedule().change_session(&row)?)?;
    session_cancelled(&row, repos, ask)?;
    follow(&row.slot, &row, repos, ask)?;
    note(
        &DomainEvent::SessionCancelled { session: row.id },
        repos,
        ask,
    )
}

/// Takes one that is still to come out of the schedule. If anyone ever booked it, it stays as
/// cancelled, so that nobody's booking disappears. The same if someone said yes to giving it, and has
/// to hear that they need not.
pub fn take_out(row: &SessionRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let search = repos.substitutes().live_substitution(&row.id)?;
    if repos.bookings().has_any(&row.id)? || search.is_some_and(|one| one.taken_by.is_some()) {
        call_off(row.clone(), repos, ask)?;
        return Ok(());
    }
    Ok(repos.schedule().remove_session(&row.id)?)
}

impl Command for CancelSession {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "cancel_session",
        path: "/api/v1/sessions/cancel",
        title: "Cancel one time",
        description: "Cancels one time and gives its room and instructor back. Everyone who booked it gets the visit back. It stays in the schedule as cancelled.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            session_id: Id::example(1),
            reason: String::new(),
        }
    }

    fn needs(&self) -> Need {
        edits(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut form = Form::default();
        let reason = form.maybe_text("reason", &self.reason, LONGEST_REASON);
        form.finish()?;
        let row = SessionRow {
            cancelled_reason: Some(reason).filter(|reason| !reason.is_empty()),
            ..coming(&self.session_id, &self.studio_id, repos)?
        };
        if row.course.is_some() && row.state == SessionState::Draft {
            // Nobody knows of the course yet.
            take_out(&row, repos, ask)?;
            return Ok(Done {});
        }
        call_off(row, repos, ask)
    }
}
