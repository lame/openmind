//! When each person can be booked, and how they want it. Everyone can set their own.

use jiff::civil::{Date, Time};
use openmind_contract::appointments::{
    BookableHours, GetBookableHours, OnDays, OpenHours, SetBookableHours, SetTimeRules,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::appointment::TimeRules;
use openmind_core::appointment::hours::{Hours, OpenLine, OpenOn, OpenTimes, Opening};
use openmind_core::id::{Id, Person, Studio};
use openmind_core::schedule::Day;
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::Form;
use crate::plan::{clock, setting};
use crate::version::{check_unchanged, version_of};

const MOST_LINES: usize = 500;

/// Who plans the studio, and the person.
fn own_or_planner(studio: &Id<Studio>, person: &Id<Person>) -> Need {
    let at = Scope::Studio(studio.clone());
    Need::AnyOf(vec![
        Need::Can(Permission::ScheduleEdit, at),
        Need::Own(person.clone()),
    ])
}

/// Someone who works in this studio. A client has no hours.
fn check_works_there(
    studio: &Id<Studio>,
    person: &Id<Person>,
    repos: &dyn Repos,
) -> Result<(), Stop> {
    let mut staff = repos.schedule().staff_of(studio)?.into_iter();
    if staff.any(|one| one.person == *person) {
        Ok(())
    } else {
        Err(ProblemCode::NotFound.into())
    }
}

fn told(line: &OpenLine) -> OpenHours {
    OpenHours {
        on: match line.on {
            OpenOn::Every(weekday) => OnDays::Every { weekday },
            OpenOn::Only(day) => OnDays::Only {
                day: day.to_string(),
            },
        },
        from: clock(line.hours.from()),
        until: clock(line.hours.until()),
        open: line.opening == Opening::Open,
    }
}

fn hours_now(
    person: &Id<Person>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<Vec<OpenHours>, Stop> {
    let hours = repos.appointments().hours(person, studio)?;
    Ok(hours.0.iter().map(told).collect())
}

fn rules_now(person: &Id<Person>, repos: &dyn Repos) -> Result<TimeRules, Stop> {
    Ok(repos.appointments().time_rules(person)?.unwrap_or_default())
}

impl Query for GetBookableHours {
    type Answer = BookableHours;
    const FACTS: Facts = Facts {
        name: "get_bookable_hours",
        path: "/api/v1/appointments/hours",
        title: "When someone can be booked",
        description: "The hours in which one person gives private sessions in a studio, with single days that differ, and how they want to be booked.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        let at = Scope::Studio(self.studio_id.clone());
        Need::Can(Permission::ScheduleView, at)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<BookableHours, Stop> {
        check_works_there(&self.studio_id, &self.person_id, repos)?;
        let hours = hours_now(&self.person_id, &self.studio_id, repos)?;
        let rules = rules_now(&self.person_id, repos)?;
        Ok(BookableHours {
            hours_version: version_of(&hours)?,
            hours,
            rules_version: version_of(&rules)?,
            rules,
        })
    }
}

fn read_line(form: &mut Form, said: &OpenHours) -> Option<OpenLine> {
    let on = match &said.on {
        OnDays::Every { weekday } => {
            // To close on every Monday is to have no hours on Mondays.
            form.check("hours.open", said.open);
            Ok(OpenOn::Every(*weekday))
        }
        OnDays::Only { day } => form.read::<Date>("hours.on", day).map(OpenOn::Only),
    };
    let from: Result<Time, _> = form.read("hours.from", &said.from);
    let until: Result<Time, _> = form.read("hours.until", &said.until);
    let hours = Hours::new(from.ok()?, until.ok()?);
    form.check("hours.until", hours.is_ok());
    Some(OpenLine {
        on: on.ok()?,
        hours: hours.ok()?,
        opening: if said.open {
            Opening::Open
        } else {
            Opening::Closed
        },
    })
}

fn note(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let person = person.clone();
    let event = DomainEvent::BookableTimesChanged { person };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

impl Command for SetBookableHours {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_bookable_hours",
        path: "/api/v1/appointments/hours/set",
        title: "Set when someone can be booked",
        description: "Replaces the hours in which one person gives private sessions in a studio. A single day can add hours or take some out, such as for a holiday. What is booked already stays.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        let hours = OpenHours {
            on: OnDays::Every {
                weekday: Day::Tuesday,
            },
            from: "09:00".to_owned(),
            until: "17:00".to_owned(),
            open: true,
        };
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            hours: vec![hours],
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        own_or_planner(&self.studio_id, &self.person_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let today = setting(&self.studio_id, repos, ask)?.today;
        check_works_there(&self.studio_id, &self.person_id, repos)?;
        let mut form = Form::default();
        form.check("hours", self.hours.len() <= MOST_LINES);
        let said = self.hours.iter().take(MOST_LINES);
        let lines = said.filter_map(|said| read_line(&mut form, said));
        // A single day that is over is of no use any more.
        let lines = lines.filter(|line| match line.on {
            OpenOn::Every(_) => true,
            OpenOn::Only(day) => day >= today,
        });
        let hours = OpenTimes(lines.collect());
        form.finish()?;
        let now = hours_now(&self.person_id, &self.studio_id, repos)?;
        check_unchanged(&now, self.version)?;
        repos
            .appointments()
            .set_hours(&self.person_id, &self.studio_id, &hours)?;
        note(&self.person_id, repos, ask)
    }
}

impl Command for SetTimeRules {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_time_rules",
        path: "/api/v1/appointments/rules/set",
        title: "Set how someone is booked",
        description: "Replaces how one person wants to be booked for private sessions: how long before, how far ahead, how many a day, the time in between, and what happens with new clients.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            rules: TimeRules::default(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        own_or_planner(&self.studio_id, &self.person_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        check_works_there(&self.studio_id, &self.person_id, repos)?;
        if let Some(field) = self.rules.wrong_field() {
            return Err(Refusal::wrong(&format!("rules.{field}")).into());
        }
        check_unchanged(&rules_now(&self.person_id, repos)?, self.version)?;
        repos
            .appointments()
            .set_time_rules(&self.person_id, &self.rules)?;
        note(&self.person_id, repos, ask)
    }
}
