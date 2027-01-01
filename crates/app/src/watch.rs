//! How the installation itself does: for the health page, and for whoever gets the alerts.

use std::fmt;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::health::{Health, WorkHealth};
use openmind_contract::upkeep::BackupState;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::sign_in::after;
use openmind_core::telemetry::{Gauge, Plain};
use openmind_core::watch::{
    FAILED_TRIES, LATE_WORK, MANY_TRIES, Seen, Trouble, percent_full, troubles,
};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::watch::{JobLook, SendingLook};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) mod telling;

use crate::action::{Ask, CalledFrom, Facts, Query, Stop};

const A_DAY_AGO: SignedDuration = SignedDuration::from_hours(-24);

/// Everything that the page and the alerts need, read at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Looked {
    pub seen: Seen,
    pub jobs: Vec<JobLook>,
    pub sending: SendingLook,
    pub backup_at: Option<Timestamp>,
}

/// How long ago something was due. Nothing if it is not due yet.
pub fn late_by(due: Timestamp, now: Timestamp) -> SignedDuration {
    now.duration_since(due).max(SignedDuration::ZERO)
}

/// `None` before the set-up, when nothing is expected yet.
pub fn look(repos: &dyn Repos, now: Timestamp) -> Result<Option<Looked>, DbFault> {
    let watch = repos.watch();
    let Some(set_up_at) = watch.set_up_at()? else {
        return Ok(None);
    };
    let jobs = watch.jobs_now()?;
    let sending = watch.sending_now(now, MANY_TRIES, after(now, A_DAY_AGO))?;
    let backups = repos.backups().backups()?;
    let good = backups.iter().find(|row| row.state == BackupState::Checked);
    let backup_at = good.map(|row| row.started_at);
    let latest = |all: &mut dyn Iterator<Item = Timestamp>| {
        all.map(|due| late_by(due, now))
            .max()
            .unwrap_or(SignedDuration::ZERO)
    };
    let seen = Seen {
        backup_age: late_by(backup_at.unwrap_or(set_up_at), now),
        work_late: latest(&mut jobs.iter().map(|job| job.next_at)),
        most_faults: jobs
            .iter()
            .map(|job| job.faults_in_a_row)
            .max()
            .unwrap_or(0),
        sending_late: latest(&mut sending.oldest.into_iter()),
        many_tries: sending.many_tries,
        failed: sending.failed,
        needs_person: sending.needs_person,
        database_bytes: watch.size_bytes()?,
        work_held: jobs.iter().any(|job| job.stands_still),
    };
    Ok(Some(Looked {
        seen,
        jobs,
        sending,
        backup_at,
    }))
}

/// The name that the logs and the database have for it.
pub fn job_name(job: JobName) -> String {
    let word = serde_json::to_value(job).ok();
    let word = word.as_ref().and_then(|word| word.as_str());
    word.unwrap_or("unknown").to_owned()
}

/// What the alerts and the dashboards go by: docs/design/33-monitoring.md has the list.
pub fn gauges(looked: &Looked, now: Timestamp) -> Vec<Gauge> {
    let Looked {
        seen,
        jobs,
        sending,
        ..
    } = looked;
    let seconds = SignedDuration::as_secs;
    let mut all = vec![
        Gauge::new("openmind.backup.age", "s", seconds(&seen.backup_age)),
        Gauge::new("openmind.database.size", "By", seen.database_bytes),
        Gauge::new(
            "openmind.database.full",
            "%",
            percent_full(seen.database_bytes),
        ),
        Gauge::new("openmind.sending.due", "", sending.due),
        Gauge::new("openmind.sending.late", "s", seconds(&seen.sending_late)),
        Gauge::new("openmind.sending.many_tries", "", sending.many_tries),
        Gauge::new("openmind.sending.failed", "", sending.failed),
        Gauge::new("openmind.sending.needs_person", "", sending.needs_person),
    ];
    let here = troubles(seen);
    all.extend(Trouble::ALL.into_iter().map(|trouble| Gauge {
        of: Some(("trouble", trouble.as_str().to_owned())),
        ..Gauge::new("openmind.trouble", "", i64::from(here.contains(&trouble)))
    }));
    for job in jobs {
        // Not `job`: Prometheus has that name for the program it hears from.
        let of = Some(("work", job_name(job.name)));
        let late = seconds(&late_by(job.next_at, now));
        all.push(Gauge {
            of: of.clone(),
            ..Gauge::new("openmind.job.late", "s", late)
        });
        all.push(Gauge {
            of,
            ..Gauge::new("openmind.job.faults", "", job.faults_in_a_row)
        });
    }
    all
}

/// Timed work that failed the last time, and why.
#[derive(Debug)]
pub struct FailedJob<'a>(&'a JobLook);

impl fmt::Display for FailedJob<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} failed", job_name(self.0.name))?;
        let mut fault = self.0.last_fault.iter();
        fault.try_for_each(|fault| write!(f, ": {fault}"))
    }
}

impl Plain for FailedJob<'_> {}

impl Looked {
    pub fn failed_jobs(&self) -> impl Iterator<Item = FailedJob<'_>> {
        let jobs = self.jobs.iter().filter(|job| job.faults_in_a_row > 0);
        jobs.map(FailedJob)
    }
}

fn minutes(time: SignedDuration) -> u64 {
    u64::try_from(time.as_mins()).unwrap_or(0)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetHealth {}

impl Query for GetHealth {
    type Answer = Health;
    const FACTS: Facts = Facts {
        name: "get_health",
        path: "/api/v1/upkeep/health",
        title: "How the installation does",
        description: "Backups, timed work, outgoing messages and payments, and the size of the database, with what needs a person.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::UpkeepAct, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Health, Stop> {
        let looked = look(repos, ask.now)?;
        let Some(Looked {
            seen,
            jobs,
            sending,
            backup_at,
        }) = looked
        else {
            return Err(openmind_contract::problem::ProblemCode::NotSetUp.into());
        };
        let is_ill = |job: &JobLook| {
            job.faults_in_a_row >= FAILED_TRIES || late_by(job.next_at, ask.now) > LATE_WORK
        };
        let work = jobs.into_iter().filter(is_ill).map(|job| WorkHealth {
            name: job_name(job.name),
            late_minutes: minutes(late_by(job.next_at, ask.now)),
            faults_in_a_row: job.faults_in_a_row,
        });
        Ok(Health {
            troubles: troubles(&seen),
            backup_at,
            work: work.collect(),
            sending_waits: sending.due,
            sending_late_minutes: minutes(seen.sending_late),
            sending_failed: sending.failed.saturating_add(sending.needs_person),
            database_bytes: seen.database_bytes,
            database_percent: percent_full(seen.database_bytes),
        })
    }
}
