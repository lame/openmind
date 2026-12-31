//! Reminders of visits: when each person wants one, and the job that plans them.

use jiff::SignedDuration;
use openmind_contract::me::Done;
use openmind_contract::problem::FieldCode;
use openmind_contract::telling::{GetMyReminders, Reminders, SetMyReminders};
use openmind_core::access::{ApiScope, Need};
use openmind_core::booking::policy::BookingPolicy;
use openmind_core::sign_in::after;
use openmind_core::telling::{EARLIEST_REMINDER_HOURS, JUST_TOLD, remind_at};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::Repos;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::news::RemindBetween;

use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::family::on_behalf_of;

/// The job looks this far to both sides, so nobody is missed if it runs late once.
const AROUND: SignedDuration = SignedDuration::from_hours(2);

/// Plans the reminders whose time is near. Whether there are more.
pub fn plan_reminders(most: u32, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let which = RemindBetween {
        from: ask.now.checked_sub(AROUND).unwrap_or(ask.now),
        until: after(ask.now, AROUND),
        usual_hours: BookingPolicy::default().remind_hours,
        just_told: JUST_TOLD,
        most,
    };
    let visits = repos.news().to_remind(which)?;
    let more = visits.len() >= usize::try_from(most).unwrap_or(usize::MAX);
    for visit in visits {
        let starts_at = visit.starts_at;
        let Some(at) = remind_at(visit.remind_hours, visit.booked_at, starts_at) else {
            continue;
        };
        let booking = visit.booking;
        let effect = NewEffect {
            id: ask.new_id()?,
            // Another time is another reminder.
            once_key: format!(
                "remind_of_visit:{booking}:{}:{}",
                starts_at.as_millisecond(),
                at.as_millisecond()
            ),
            lane: format!("person:{}", visit.person),
            effect: Effect::RemindOfVisit {
                booking,
                starts_at,
                at,
            },
            merchant: Some(visit.merchant),
            run_after: at,
            give_up_at: starts_at,
        };
        repos.effects().add(&effect, ask.now)?;
    }
    Ok(more)
}

impl Query for GetMyReminders {
    type Answer = Reminders;
    const FACTS: Facts = Facts {
        name: "get_my_reminders",
        path: "/api/v1/me/reminders",
        title: "When I am reminded",
        description: "How many hours before a visit the person who asks, or someone they look after, wants to be reminded by email.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::MySchedule),
    };

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self::default()
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Reminders, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        Ok(Reminders {
            hours_before: repos.news().reminder_wish(&person)?,
        })
    }
}

impl Command for SetMyReminders {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_my_reminders",
        path: "/api/v1/me/reminders/set",
        title: "Choose when I am reminded",
        description: "Sets how many hours before a visit the person who asks, or someone they look after, is reminded by email. Without a number, the studio decides.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            person_id: None,
            hours_before: Some(2),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        if self
            .hours_before
            .is_some_and(|hours| hours > EARLIEST_REMINDER_HOURS)
        {
            return Err(Refusal::fields(&[("hours_before", FieldCode::WrongForm)]).into());
        }
        repos.news().set_reminder_wish(&person, self.hours_before)?;
        repos.jobs().wake(JobName::PlanReminders, ask.now)?;
        Ok(Done {})
    }
}
