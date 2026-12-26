//! Courses as staff see them, and as everyone does.

use openmind_contract::courses::{
    CoursePeople, CoursePerson, CourseRunInfo, CourseRuns, CourseSession, Courses,
    ListCoursePeople, ListCourseRuns, ListCourses, PublicCourse, PublicCourseSession,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::Id;
use openmind_core::schedule::SessionState;
use openmind_core::studio::StudioState;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::courses::RunRow;
use openmind_ports::repos::schedule::SessionRow;

use super::{coming, places_of, run_in};
use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::booking::works_the_desk;
use crate::plan::{setting, when};

const MOST_RUNS: u32 = 200;

fn office(run: RunRow, repos: &dyn Repos) -> Result<CourseRunInfo, DbFault> {
    let sessions = repos.schedule().sessions_of_course(&run.id)?.into_iter();
    Ok(CourseRunInfo {
        joined: repos.courses().enrolled(&run.id)?,
        sessions: sessions
            .map(|row| CourseSession {
                when: when(&row.slot),
                session_id: row.id,
                state: row.state,
            })
            .collect(),
        course_run_id: run.id,
        service_id: run.service,
        state: run.state,
        places: run.capacity,
        join_until: run.join_until,
        single_visits: run.drop_in,
        version: run.version,
    })
}

impl Query for ListCourseRuns {
    type Answer = CourseRuns;
    const FACTS: Facts = Facts {
        name: "list_course_runs",
        path: "/api/v1/courses/office",
        title: "The courses for staff",
        description: "The courses of a studio with their sessions, also drafts and those that are over, the newest first.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Can(
            Permission::ScheduleView,
            Scope::Studio(self.studio_id.clone()),
        )
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CourseRuns, Stop> {
        let studio = setting(&self.studio_id, repos, ask)?.studio;
        let runs = repos.courses().runs_of(&studio.id, MOST_RUNS)?.into_iter();
        let items = runs.map(|run| office(run, repos));
        Ok(CourseRuns {
            items: items.collect::<Result<_, _>>()?,
        })
    }
}

impl Query for ListCoursePeople {
    type Answer = CoursePeople;
    const FACTS: Facts = Facts {
        name: "list_course_people",
        path: "/api/v1/courses/people",
        title: "Who joined a course",
        description: "Everyone who joined a course, also those who left it, with the order they paid.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            course_run_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        works_the_desk(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<CoursePeople, Stop> {
        let run = run_in(&self.course_run_id, &self.studio_id, repos)?;
        let rows = repos.courses().joined(&run.id)?.into_iter();
        let items = rows.map(|row| CoursePerson {
            person_id: row.person,
            given_name: row.name.given,
            family_name: row.name.family,
            left: row.has_left,
            order_id: row.order,
            pass_id: row.pass,
        });
        Ok(CoursePeople {
            items: items.collect(),
        })
    }
}

/// How many can still join. Single visits take places too, so the fullest session decides.
fn places_left(
    run: &RunRow,
    coming: &[SessionRow],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<u32, DbFault> {
    let days = coming.first().zip(coming.last());
    let Some((first, last)) = days.filter(|_| run.join_until > ask.now) else {
        return Ok(0);
    };
    let days = (first.slot.day, last.slot.day);
    let filled = repos.bookings();
    let filled = filled.filled_between(&run.studio, days, ask.now)?;
    let left = coming.iter().map(|row| {
        let taken = filled.get(&row.id).copied().unwrap_or_default().taken;
        let taken = if row.staging.capacity > 0 {
            taken.in_person
        } else {
            taken.online
        };
        places_of(&row.staging).saturating_sub(taken)
    });
    let left = left.min().unwrap_or_default();
    let joined = repos.courses().enrolled(&run.id)?;
    Ok(left.min(run.capacity.saturating_sub(joined)))
}

/// `None` once every session of it has begun.
fn public(run: RunRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Option<PublicCourse>, DbFault> {
    let coming = coming(&run.id, repos, ask.now)?;
    if coming.is_empty() {
        return Ok(None);
    }
    let sessions = repos.schedule().sessions_of_course(&run.id)?.into_iter();
    Ok(Some(PublicCourse {
        places_left: places_left(&run, &coming, repos, ask)?,
        course_run_id: run.id,
        service_id: run.service,
        join_until: run.join_until,
        single_visits: run.drop_in,
        sessions: sessions
            .map(|row| PublicCourseSession {
                when: when(&row.slot),
                session_id: row.id,
                cancelled: row.state == SessionState::Cancelled,
            })
            .collect(),
    }))
}

impl Query for ListCourses {
    type Answer = Courses;
    const FACTS: Facts = Facts {
        name: "list_courses",
        path: "/api/v1/courses",
        title: "The courses",
        description: "The courses and workshops of a studio that have sessions to come, with how many can still join. `list_for_sale` says what they cost.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Courses, Stop> {
        let studio = setting(&self.studio_id, repos, ask)?.studio;
        if studio.state != StudioState::Open {
            return Err(ProblemCode::NotFound.into());
        }
        let mut items = Vec::new();
        for run in repos.courses().open_runs(&studio.id)? {
            items.extend(public(run, repos, ask)?);
        }
        items.sort_by_key(|one| one.sessions.first().map(|one| one.when.starts_at));
        Ok(Courses {
            time_zone: studio.time_zone.name().to_owned(),
            items,
        })
    }
}
