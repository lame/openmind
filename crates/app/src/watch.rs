//! How the installation itself does: for the health page, and for whoever gets the alerts.

use std::fmt;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::health::{Health, UnsentHealth, WorkHealth};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::ledger::{COPY_EVERY, SIGN_OF_LIFE};
use openmind_core::sign_in::after;
use openmind_core::telemetry::{Gauge, Plain};
use openmind_core::watch::{
    FAILED_TRIES, LATE_CARE, LATE_WORK, LedgerSeen, MANY_TRIES, Seen, Trouble, percent_full,
    troubles,
};
use openmind_ports::database::DbFault;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::watch::{JobLook, LedgerLook, SendingLook, Unsent};
use openmind_ports::repos::{Repos, Store};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) mod telling;

use crate::action::{Ask, CalledFrom, Facts, Query, Stop};

const SAYS_IT_IS_OFF: SignedDuration = SignedDuration::from_hours(30 * 24);
const A_DAY_AGO: SignedDuration = SignedDuration::from_hours(-24);

/// Everything that the page and the alerts need, read at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Looked {
    pub seen: Seen,
    pub jobs: Vec<JobLook>,
    pub sending: SendingLook,
    pub backup_at: Option<Timestamp>,
    pub ledger: Option<LedgerLook>,
}

/// How long ago something was due. Nothing if it is not due yet.
pub fn late_by(due: Timestamp, now: Timestamp) -> SignedDuration {
    now.duration_since(due).max(SignedDuration::ZERO)
}

/// After a month whoever turned it off on purpose has heard it often enough.
fn is_lately_off(look: &LedgerLook, now: Timestamp) -> bool {
    look.off_at
        .is_some_and(|at| now < after(at, SAYS_IT_IS_OFF))
}

fn ledger_seen(look: &LedgerLook, now: Timestamp) -> LedgerSeen {
    // While it is off, nothing is to come.
    if look.off_at.is_some() {
        return LedgerSeen {
            late: SignedDuration::ZERO,
            copy_late: SignedDuration::ZERO,
            has_copy: look.copied_at.is_some(),
            proof_age: SignedDuration::ZERO,
            is_unfit: false,
            is_off: look.is_wrong || is_lately_off(look, now),
        };
    }
    let sign_due = after(look.arrived_at.unwrap_or(look.begun_at), SIGN_OF_LIFE);
    let change_due = look.waits_since.unwrap_or(Timestamp::MAX);
    let copy_due = look.copied_at.map(|at| after(at, COPY_EVERY));
    LedgerSeen {
        late: late_by(sign_due.min(change_due), now),
        copy_late: late_by(copy_due.unwrap_or(look.begun_at), now),
        has_copy: look.copied_at.is_some(),
        proof_age: look
            .proven_at
            .map_or(SignedDuration::ZERO, |at| late_by(at, now)),
        is_unfit: look.is_unfit
            || look
                .stuck_since
                .is_some_and(|since| late_by(since, now) > LATE_CARE),
        is_off: look.is_wrong,
    }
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
    let good = backups.iter().find(|row| row.is_of_its_day());
    let backup_at = good.map(|row| row.started_at);
    let latest = |all: &mut dyn Iterator<Item = Timestamp>| {
        all.map(|due| late_by(due, now))
            .max()
            .unwrap_or(SignedDuration::ZERO)
    };
    let ledger = watch.ledger()?;
    let seen = Seen {
        ledger: ledger.as_ref().map(|look| ledger_seen(look, now)),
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
        ledger,
    }))
}

/// What did not go out, by its kind, and what matters most first.
pub(crate) fn unsent(repos: &dyn Repos, now: Timestamp) -> Result<Vec<Unsent>, DbFault> {
    let late = after(now, -LATE_WORK);
    let mut all = repos
        .watch()
        .unsent(late, MANY_TRIES, after(now, A_DAY_AGO))?;
    all.sort_unstable_by_key(|one| one.what);
    Ok(all)
}

/// Whether changes wait to be sent to the ledger.
pub fn ledger_waits(store: &dyn Store) -> Result<bool, DbFault> {
    let mut waits = false;
    store.look(&mut |repos| {
        waits = repos.watch().ledger()?.is_some_and(|look| look.waits > 0);
        Ok(())
    })?;
    Ok(waits)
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
        ledger,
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
    if let (Some(look), Some(seen)) = (ledger, seen.ledger) {
        all.extend([
            Gauge::new("openmind.ledger.waits", "", look.waits),
            Gauge::new("openmind.ledger.late", "s", seconds(&seen.late)),
            Gauge::new("openmind.ledger.copy_late", "s", seconds(&seen.copy_late)),
            Gauge::new("openmind.ledger.proof_age", "s", seconds(&seen.proof_age)),
        ]);
    }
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
            ledger,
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
        let unsent = unsent(repos, ask.now)?.into_iter();
        let unsent = unsent.map(|one| UnsentHealth {
            what: one.what,
            waits: one.waits,
            given_up: one.given_up,
            given_up_at: one.given_up_at,
        });
        Ok(Health {
            unsent: unsent.collect(),
            troubles: troubles(&seen),
            backup_at,
            ledger_at: ledger.and_then(|look| look.arrived_at),
            work: work.collect(),
            sending_waits: sending.due,
            sending_late_minutes: minutes(seen.sending_late),
            sending_failed: sending.failed.saturating_add(sending.needs_person),
            database_bytes: seen.database_bytes,
            database_percent: percent_full(seen.database_bytes),
        })
    }
}
