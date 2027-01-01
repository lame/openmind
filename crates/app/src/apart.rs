//! Keeps the copy for reports filled and current, and asks it (`docs/design/32-slow-work.md`).
//!
//! The live database tells the copy what changed, and not the other way round. So the copy needs no
//! way to anyone. Where it stands is asked of the copy itself, and the live database says whether that
//! is a place of its own. If it is not, because one of the two went back in time or was replaced, the
//! copy is filled anew.

use std::fmt;

use futures_util::lock::{Mutex, MutexGuard};
use jiff::{SignedDuration, Timestamp};
use openmind_core::sign_in::after;
use openmind_core::telemetry::Plain;
use openmind_ports::ambient::Clock;
use openmind_ports::apart::{
    Filling, Next, Original, Question, Range, ReportsCopy, Said, Stands, Told,
};
use openmind_ports::backups::Breath;
use openmind_ports::database::DbFault;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{Ending, Repos, Store};
use openmind_ports::service::ServiceFault;
use serde::{Deserialize, Serialize};

use crate::jobs::wait;

/// Whoever opens a report waits no longer than this for the newest changes.
const CATCH_UP_FOR: SignedDuration = SignedDuration::from_secs(2);
/// Then the rest is done in another run, so that one that is stopped loses little.
const TEND_FOR: SignedDuration = SignedDuration::from_secs(20);
/// Between two such runs.
const PAUSE: SignedDuration = SignedDuration::from_secs(1);
/// While a long question is counted, the copy takes nothing new.
const WHILE_BUSY: SignedDuration = SignedDuration::from_secs(30);
/// While there is something new.
const OFTEN: SignedDuration = SignedDuration::from_mins(5);
const SELDOM: SignedDuration = SignedDuration::from_hours(1);
/// Tries in a row, in about half an hour. Then nothing is kept for the copy any more.
const MOST_FAULTS: u32 = 5;
const DAY: SignedDuration = SignedDuration::from_hours(24);
/// Lines in the ledger. To fill the copy anew is quicker than to read more of them, and they would only
/// fill up the live database.
const MOST_WAITING: i64 = 100_000;
/// Rows that are compared at once.
const COMPARED: u32 = 1_000;
/// The copy may have taken something new between two looks at it.
const TRIES: u8 = 3;

/// Why the copy is not current, or has no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Behind {
    Db(DbFault),
    Copy(ServiceFault),
    /// A table did not hold the same as the live one. The copy is filled anew then.
    Differs(String),
}

impl From<DbFault> for Behind {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

impl From<ServiceFault> for Behind {
    fn from(fault: ServiceFault) -> Self {
        Self::Copy(fault)
    }
}

impl fmt::Display for Behind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Db(fault) => fault.fmt(f),
            Self::Copy(fault) => fault.fmt(f),
            Self::Differs(table) => write!(f, "the copy for reports had other rows in {table}"),
        }
    }
}

impl Plain for Behind {
    fn words(&self) -> String {
        match self {
            Self::Copy(fault) => fault.words(),
            Self::Db(_) | Self::Differs(_) => self.to_string(),
        }
    }
}

/// Where the copy stood when it was last heard. `None`: it has to be asked. Two who bring it up to date
/// at once would send it everything twice.
#[derive(Debug, Default)]
pub struct Heard(Mutex<Option<Stands>>);

/// What looks after the copy.
#[derive(Clone, Copy)]
pub struct Tender<'a> {
    pub original: &'a dyn Original,
    pub copy: &'a dyn ReportsCopy,
    pub heard: &'a Heard,
    pub clock: &'a dyn Clock,
    pub breath: &'a dyn Breath,
}

impl fmt::Debug for Tender<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Tender(..)")
    }
}

/// What one step came to.
enum Step {
    /// The copy has all that the live database has.
    Current(Stands),
    /// Whether that was about something reports count. Much of what changes is not.
    Further(Stands, bool),
    /// It counts for someone, and takes nothing meanwhile.
    Busy(Stands),
    /// There is no copy that can go on.
    Nowhere,
}

impl Tender<'_> {
    /// Where the copy is, if it can go on from there.
    async fn stands(
        &self,
        heard: &mut MutexGuard<'_, Option<Stands>>,
    ) -> Result<Option<Stands>, Behind> {
        // Whoever is stopped halfway leaves nothing behind that may be wrong.
        let stands = match heard.take() {
            Some(stands) => Some(stands),
            None => self.copy.stands().await?,
        };
        let Some(stands) = stands else {
            return Ok(None);
        };
        let goes_on = self.original.goes_on_from(&stands.place)?;
        Ok(goes_on.then_some(stands))
    }

    /// Sends the copy what comes next.
    async fn step(&self) -> Result<Step, Behind> {
        let mut heard = self.heard.0.lock().await;
        let Some(stands) = self.stands(&mut heard).await? else {
            return Ok(Step::Nowhere);
        };
        let batch = match self.original.next(&stands)? {
            Next::BeginAnew => return Ok(Step::Nowhere),
            Next::Nothing => {
                *heard = Some(stands.clone());
                return Ok(Step::Current(stands));
            }
            Next::Batch(batch) => batch,
        };
        let Some(now) = self.copy.take(&batch).await? else {
            return Ok(Step::Nowhere);
        };
        if now == stands {
            *heard = Some(now.clone());
            return Ok(Step::Busy(now));
        }
        if now.place == batch.until {
            self.original.has_read(&now.place)?;
            *heard = Some(now.clone());
        }
        let is_news = !batch.changes.is_empty() || batch.rows.is_some();
        Ok(Step::Further(now, is_news))
    }

    async fn begin(&self) -> Result<(), Behind> {
        let mut heard = self.heard.0.lock().await;
        *heard = None;
        let place = self.original.begin()?;
        let now = self.clock.now();
        *heard = Some(self.copy.begin(&place, now).await?);
        Ok(())
    }

    /// All of it at once.
    #[cfg(test)]
    pub(crate) async fn fill(&self) -> Result<(), Behind> {
        loop {
            match self.step().await? {
                Step::Current(_) => return Ok(()),
                Step::Nowhere => self.begin().await?,
                Step::Further(..) | Step::Busy(_) => {}
            }
        }
    }

    /// Brings the copy up to date if that takes no longer than a moment, and asks it. `None`: it cannot
    /// be asked now.
    pub async fn ask(&self, question: &Question) -> Result<Option<Said>, Behind> {
        for _ in 0..TRIES {
            let Some((stands, until)) = self.near().await? else {
                return Ok(None);
            };
            match self.copy.ask(&stands.place, question).await? {
                Told::Answer(answer) => return Ok(Some(Said { answer, until })),
                Told::NotNow => *self.heard.0.lock().await = None,
            }
        }
        Ok(None)
    }

    /// Where a copy is that is full, and until when it has everything.
    async fn near(&self) -> Result<Option<(Stands, Timestamp)>, Behind> {
        let since = self.clock.now();
        loop {
            let (stands, is_enough) = match self.step().await? {
                Step::Nowhere => return Ok(None),
                Step::Current(stands) => return Ok(Some((stands, self.clock.now()))),
                Step::Busy(stands) => (stands, true),
                Step::Further(stands, _) => (stands, false),
            };
            if stands.filling.is_some() {
                return Ok(None);
            }
            let has_waited = self.clock.now().duration_since(since) >= CATCH_UP_FOR;
            if is_enough || has_waited {
                let at = stands.at;
                return Ok(Some((stands, at)));
            }
        }
    }

    /// Does what there is to do, for a while. Answers when to come back.
    async fn tend(&self, tended: &mut Tended, night: Timestamp) -> Result<Timestamp, Behind> {
        let since = self.clock.now();
        let waiting = self.original.waiting()?;
        if waiting.is_some_and(|waiting| waiting > MOST_WAITING) {
            self.give_up(tended)?;
        }
        while self.original.tidy()? {
            self.breath.take().await;
        }
        let mut had_news = false;
        loop {
            let now = self.clock.now();
            let mut has_more = true;
            match self.step().await? {
                Step::Nowhere => {
                    self.give_up(tended)?;
                    self.begin().await?;
                }
                Step::Busy(_) => return Ok(after(now, WHILE_BUSY)),
                Step::Further(_, is_news) => had_news |= is_news,
                Step::Current(stands) => {
                    tended.current_at = Some(self.clock.now().as_millisecond());
                    has_more = self.compare(tended, &stands, night).await?;
                }
            }
            if !has_more {
                break;
            }
            self.breath.take().await;
            if self.clock.now().duration_since(since) >= TEND_FOR {
                return Ok(after(self.clock.now(), PAUSE));
            }
        }
        let pause = if had_news { OFTEN } else { SELDOM };
        Ok(after(self.clock.now(), pause))
    }

    /// Without a reader the copy cannot go on. What it holds may be wrong, and someone who was erased may
    /// still be in it.
    fn give_up(&self, tended: &mut Tended) -> Result<(), DbFault> {
        tended.comparing = None;
        tended.current_at = None;
        self.original.leave()
    }

    /// Compares some rows, every night all of them little by little. Whether there are more. The copy
    /// has to be current, so nothing may be waited for before the live rows are counted.
    async fn compare(
        &self,
        tended: &mut Tended,
        stands: &Stands,
        night: Timestamp,
    ) -> Result<bool, Behind> {
        let now = self.clock.now();
        let Some(Filling { table, after }) = tended.next(now, self.original) else {
            return Ok(false);
        };
        let range = Range {
            table,
            after,
            at_most: COMPARED,
        };
        let here = self.original.count(&range)?;
        let Some(there) = self.copy.count(&stands.place, &range).await? else {
            // It has moved on meanwhile, or went back.
            *self.heard.0.lock().await = None;
            return Ok(true);
        };
        if here != there {
            *self.heard.0.lock().await = None;
            // The next run fills it anew.
            self.give_up(tended)?;
            return Err(Behind::Differs(range.table));
        }
        tended.went_on((range.table, here.until), self.original, night);
        Ok(true)
    }
}

/// How far the work has come, kept with the job.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Tended {
    /// When the copy last had everything. The erased clients of before are gone from it. Read by the
    /// list of them, in SQL.
    current_at: Option<i64>,
    comparing: Option<Filling>,
    /// How many clients were erased. Each of them makes it look again whether the copy has everything.
    #[serde(default)]
    erased: u32,
    /// When the next comparison begins.
    compare_at: Option<Timestamp>,
}

impl Tended {
    /// What an older release wrote begins anew.
    fn kept(repos: &dyn Repos) -> Result<Self, DbFault> {
        let kept = repos.jobs().cursor(JobName::TendReports)?;
        Ok(kept
            .and_then(|kept| serde_json::from_str(&kept).ok())
            .unwrap_or_default())
    }

    fn keep(&self, repos: &dyn Repos, now: Timestamp) -> Result<(), DbFault> {
        let cursor = serde_json::to_string(self).map_err(|_| DbFault::TooLarge)?;
        repos.jobs().set_cursor(JobName::TendReports, &cursor, now)
    }

    /// What to compare now.
    fn next(&mut self, now: Timestamp, original: &dyn Original) -> Option<Filling> {
        if self.comparing.is_none() {
            // A copy that was just filled has until the night.
            let at = *self.compare_at.get_or_insert_with(|| after(now, DAY));
            if at > now {
                return None;
            }
            self.comparing = first_of(original.tables().first());
        }
        self.comparing.clone()
    }

    fn went_on(
        &mut self,
        (table, until): (String, Option<String>),
        original: &dyn Original,
        night: Timestamp,
    ) {
        if until.is_some() {
            let after = until;
            self.comparing = Some(Filling { table, after });
            return;
        }
        let tables = original.tables();
        let mut left = tables.iter().skip_while(|name| **name != table);
        self.comparing = first_of(left.nth(1));
        if self.comparing.is_none() {
            self.compare_at = Some(night);
        }
    }
}

fn first_of(table: Option<&&str>) -> Option<Filling> {
    table.map(|table| Filling {
        table: (*table).to_owned(),
        after: None,
    })
}

/// Looks after the copy if it is time. Answers when to come back.
pub async fn run_due(tender: Tender<'_>, store: &dyn Store) -> Result<Timestamp, DbFault> {
    let job = JobName::TendReports;
    let now = tender.clock.now();
    let mut due = Vec::new();
    let mut done_so_far = Tended::default();
    let mut night = after(now, DAY);
    store.look(&mut |repos| {
        due = repos.jobs().due(&[job], now)?;
        done_so_far = Tended::kept(repos)?;
        if repos.company().get()?.is_some() {
            let zone = repos.company().time_zone()?;
            night = zone.next_night(now).unwrap_or(night);
        }
        Ok(())
    })?;
    if let Some(row) = due.first() {
        // A run that is stopped counts as a fault of its own.
        let pause = after(now, wait(row.faults_in_a_row).min(SELDOM));
        keep(store, |repos| repos.jobs().begin(job, pause))?;
        let went = tender.tend(&mut done_so_far, night).await;
        if went.is_err() && row.faults_in_a_row >= MOST_FAULTS {
            // What waits for it names people, and it may be away for long.
            tender.give_up(&mut done_so_far)?;
            while tender.original.tidy()? {
                tender.breath.take().await;
            }
        }
        let now = tender.clock.now();
        keep(store, |repos| {
            let erased = Tended::kept(repos)?.erased;
            let mut done = done_so_far.clone();
            if erased != done.erased {
                // Somebody was erased meanwhile, so it may not have been current since.
                done.erased = erased;
                done.current_at = None;
            }
            done.keep(repos, now)?;
            match &went {
                Ok(next) => repos.jobs().went_well(job, now, *next),
                Err(behind) => repos.jobs().failed(job, behind, pause),
            }
        })?;
    }
    let mut next = None;
    store.look(&mut |repos| {
        next = repos.jobs().next(&[job])?;
        Ok(())
    })?;
    Ok(next.unwrap_or(now))
}

/// A client was erased. Until the copy has come past that, the list of them says so.
pub(crate) fn note_erased(repos: &dyn Repos, now: Timestamp) -> Result<(), DbFault> {
    if repos.jobs().cursor(JobName::TendReports)?.is_none() {
        // There never was a copy.
        return Ok(());
    }
    let mut tended = Tended::kept(repos)?;
    tended.erased = tended.erased.wrapping_add(1);
    tended.current_at = None;
    tended.keep(repos, now)?;
    repos.jobs().hurry(JobName::TendReports, now)
}

/// Where there is no copy, nobody looks after one, and nothing is kept for it.
pub fn no_copy(
    original: &dyn Original,
    store: &dyn Store,
    clock: &dyn Clock,
) -> Result<Timestamp, DbFault> {
    original.leave()?;
    while original.tidy()? {}
    let tomorrow = after(clock.now(), DAY);
    keep(store, |repos| {
        repos.jobs().hurry(JobName::TendReports, tomorrow)
    })?;
    Ok(tomorrow)
}

fn keep(
    store: &dyn Store,
    write: impl Fn(&dyn Repos) -> Result<(), DbFault>,
) -> Result<(), DbFault> {
    store.change(&mut |repos| {
        write(repos)?;
        Ok(Ending::Keep)
    })
}
