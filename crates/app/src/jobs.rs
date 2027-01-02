//! Our own timed work. Each job starts again from what the database holds, so one that was cut short
//! does the rest next time.

use std::collections::BTreeSet;

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use openmind_core::auto_email::next_morning;
use openmind_core::id::{Id, Merchant, Pass, Session};
use openmind_core::sign_in::after;
use openmind_core::zone::Zone;
use openmind_ports::apart::AsksCopy;
use openmind_ports::database::DbFault;
use openmind_ports::repos::jobs::{JobName, JobRow};
use openmind_ports::repos::schedule::SeriesRow;
use openmind_ports::repos::{DomainEvent, Ending, Repos, Store};

use crate::action::{Ask, Stop};
use crate::appointments::standing::keep;
use crate::board;
use crate::booking::Place;
use crate::booking::later::pay_due;
use crate::booking::settle::settle;
use crate::booking::waitlist::fill;
use crate::books::{keep_checks, next_to_check};
use crate::checkout::balance::read_all;
use crate::checkout::in_box;
use crate::fees::make_due;
use crate::flags::{plans, watching};
use crate::forms::signing::ANSWERS_KEPT;
use crate::gift_cards;
use crate::linked::catch_up::compare;
use crate::marketing::{auto_sending, moving, referrals, results};
use crate::memberships::job::{bill_some, earn_all};
use crate::passes::worth;
use crate::pieces::at_once;
use crate::plan::check_free;
use crate::reports::questions::{self, Books, Compared};
use crate::series::{horizon, on_day};
use crate::sites::builds;
use crate::substitutes;
use crate::telling::reminders::plan_reminders;

/// In one go, so a request never waits long for a job.
const SERIES_AT_ONCE: u32 = 5;
const PAID_AT_ONCE: u32 = 50;
const SESSIONS_AT_ONCE: u32 = 200;
const HOLDS_AT_ONCE: u32 = 50;
const LINES_AT_ONCE: u32 = 200;
const SETTLED_AT_ONCE: u32 = 20;
const BILLED_AT_ONCE: u32 = 20;
const EARNED_AT_ONCE: u32 = 200;
/// Each takes long: its use, its day and its books.
const PASSES_AT_ONCE: u32 = 50;
const ANSWERS_AT_ONCE: u32 = 200;
const REWARDED_AT_ONCE: u32 = 50;
const REMINDED_AT_ONCE: u32 = 200;
/// All that decides about one client is read as fast as so many sessions.
const ONE_CLIENT: u32 = 8;
/// Between two parts of a longer job.
const PAUSE: SignedDuration = SignedDuration::from_secs(5);
const HOUR: SignedDuration = SignedDuration::from_hours(1);
/// Of a day.
const QUARTER: SignedDuration = SignedDuration::from_hours(6);
/// Until the copy for reports is asked again.
const COPY_WAITS: SignedDuration = SignedDuration::from_mins(10);
const DAY: SignedDuration = SignedDuration::from_hours(24);
/// Then once a day is enough, because time alone will not repair it.
const QUICK_TRIES: u32 = 5;
/// Answers to commands can name people, so they are not kept for long.
const RECEIPTS_KEPT: SignedDuration = SignedDuration::from_hours(24 * 30);

/// Runs what is due, and answers when to come back. After each job it lets others in with `breathe`,
/// which takes when the job began and answers what time it is now.
pub async fn run_due(
    store: &dyn Store,
    ask: &Ask<'_>,
    among: &[JobName],
    copy: Option<&dyn AsksCopy>,
    breathe: impl AsyncFn(Timestamp) -> Timestamp,
) -> Result<Timestamp, DbFault> {
    let mut due = Vec::new();
    store.look(&mut |repos| {
        due = repos.jobs().due(among, ask.now)?;
        Ok(())
    })?;
    let mut ask = *ask;
    let mut went = Ok(());
    for job in due {
        // A move or a restore can come while the others are let in, and both make work stand still.
        let Some(job) = still_due(store, job.name, ask.now)? else {
            continue;
        };
        // One that cannot even be noted as failed does not stop the others.
        let ran = if job.name == JobName::CheckBooks {
            check_books(job, store, &ask, copy).await
        } else {
            run(job, store, &ask)
        };
        went = went.and(ran);
        ask.now = breathe(ask.now).await;
    }
    went?;
    // Also of those that were not due, such as an offer that is over in some minutes.
    Ok(next(store, among, ask.now)?.min(after(ask.now, HOUR)))
}

/// The same without letting anyone in.
#[cfg(test)]
pub fn run_at_once(store: &dyn Store, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    let done = run_due(store, ask, &JobName::INSIDE, None, async |now| now);
    futures_util::FutureExt::now_or_never(done).unwrap_or(Err(DbFault::Unavailable))
}

fn still_due(store: &dyn Store, job: JobName, now: Timestamp) -> Result<Option<JobRow>, DbFault> {
    let mut due = None;
    store.look(&mut |repos| {
        if !crate::moving::old::is_shut(repos)? {
            due = repos.jobs().due(&[job], now)?.pop();
        }
        Ok(())
    })?;
    Ok(due)
}

/// Its work and its next time are kept together.
fn run(job: JobRow, store: &dyn Store, ask: &Ask<'_>) -> Result<(), DbFault> {
    // Each membership is kept by itself, so one that cannot be billed does not stop the others.
    let billed = if job.name == JobName::BillMemberships {
        bill_some(BILLED_AT_ONCE, store, ask)
    } else {
        Ok(false)
    };
    let went = billed.and_then(|more_to_bill| {
        store.change(&mut |repos| {
            let next = match job.name {
                JobName::MakeSessions => again(make_sessions(repos, ask)?, ask),
                JobName::FinishSessions => again(finish_sessions(repos, ask)?, ask),
                JobName::MoveWaitlists => move_waitlists(repos, ask)?,
                JobName::SettleVisits => again(settle_visits(repos, ask).map_err(fault)?, ask),
                JobName::KeepStandingTimes => again(keep(repos, ask).map_err(fault)?, ask),
                JobName::PayStandingTimes => {
                    again(pay_due(repos, ask, PAID_AT_ONCE).map_err(fault)?, ask)
                }
                JobName::EndPasses => end_passes(repos, ask)?,
                JobName::ForgetArrivals => forget_arrivals(repos, ask)?,
                JobName::RewardFriends => again(reward(repos, ask)?, ask),
                JobName::WriteToClients => {
                    let more = auto_sending::plan(at_once(ask.pieces) / ONE_CLIENT, repos, ask)?;
                    next_look(more, repos, ask)?
                }
                JobName::MoveShares => {
                    moving::move_all(repos, ask)?;
                    after(ask.now, DAY)
                }
                JobName::SeekSubstitutes => substitutes::seek(repos, ask).map_err(fault)?,
                JobName::ForgetAnswers => forget_answers(repos, ask)?,
                JobName::PlanReminders => again(plan_reminders(REMINDED_AT_ONCE, repos, ask)?, ask),
                JobName::PlanNumbers => plan_numbers(repos, ask)?,
                JobName::PlanBoardEmails => board::emails::plan(repos, ask)?,
                JobName::ReadBalances => {
                    read_all(repos, ask)?;
                    after(ask.now, QUARTER)
                }
                JobName::ChangeFlags => plans::make_due(repos, ask)?,
                JobName::WatchForSites => builds::watch(repos, ask)?,
                JobName::WatchFlagTests => watching::watch_all(repos, ask)?,
                JobName::CompareApps => compare(repos, ask)?,
                JobName::WatchHealth => crate::watch::telling::watch(repos, ask)?,
                JobName::BillMemberships => again(more_to_bill, ask),
                JobName::EarnMemberships => again(earn_all(EARNED_AT_ONCE, repos, ask)?, ask),
                // Not among those asked for: they wait for others, which no transaction may.
                JobName::CheckBooks
                | JobName::NoteErased
                | JobName::BackUp
                | JobName::TryBackup
                | JobName::BringOver
                | JobName::TendReports => after(ask.now, HOUR),
            };
            repos.jobs().went_well(job.name, ask.now, next)?;
            Ok(Ending::Keep)
        })
    });
    went.or_else(|fault| note_fault(job, &fault, store, ask))
}

fn note_fault(
    job: JobRow,
    fault: &DbFault,
    store: &dyn Store,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let next = after(ask.now, wait(job.faults_in_a_row));
    store.change(&mut |repos| {
        repos.jobs().failed(job.name, fault, next)?;
        Ok(Ending::Keep)
    })
}

/// Bookings that are over, and the fees of those who missed them. Whether there are more.
fn settle_visits(repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, Stop> {
    let more = settle(repos, ask, SETTLED_AT_ONCE)?;
    let more_fees = make_due(SETTLED_AT_ONCE, repos, ask)?;
    Ok(more || more_fees)
}

fn reward(repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    referrals::reward(REWARDED_AT_ONCE, repos, ask).map_err(fault)
}

fn forget_arrivals(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    let before = ask.now.checked_sub(RECEIPTS_KEPT).unwrap_or(ask.now);
    let most = at_once(ask.pieces);
    if repos.receipts().forget(before, most)? >= u64::from(most) {
        // The rest is done once a day, after the last of them.
        return Ok(after(ask.now, PAUSE));
    }
    results::forget_old(repos, ask.now)?;
    in_box::forget_old(repos, ask)?;
    repos.consents().forget_returned()?;
    crate::erasing::plan_errands(repos, ask)?;
    Ok(after(ask.now, DAY))
}

fn plan_numbers(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    crate::reports::email::plan(repos, ask)?;
    Ok(after(ask.now, HOUR))
}

/// Soon if there is more to do.
fn again(more: bool, ask: &Ask<'_>) -> Timestamp {
    after(ask.now, if more { PAUSE } else { HOUR })
}

/// A job asks for nothing that can be refused, so a refusal means that what is stored is wrong.
pub fn fault(stop: Stop) -> DbFault {
    match stop {
        Stop::Db(fault) => fault,
        Stop::Refused(_) | Stop::RefusedAndNoted(_) => DbFault::Corrupt { column: "bookings" },
    }
}

/// When the first of them has to run. Right away if one never did.
pub fn next(store: &dyn Store, among: &[JobName], now: Timestamp) -> Result<Timestamp, DbFault> {
    let mut next = None;
    store.look(&mut |repos| {
        next = repos.jobs().next(among)?;
        Ok(())
    })?;
    Ok(next.unwrap_or(now))
}

/// The next sessions with a line, from where the last run stopped. After the last one it starts over.
fn some_lines(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Vec<Id<Session>>, DbFault> {
    let job = JobName::MoveWaitlists;
    let stopped_at = repos.jobs().cursor(job)?.and_then(|id| id.parse().ok());
    let lines = repos
        .bookings()
        .with_line(stopped_at.as_ref(), ask.now, LINES_AT_ONCE)?;
    let is_full = lines.len() >= usize::try_from(LINES_AT_ONCE).unwrap_or(usize::MAX);
    let last = lines.last().filter(|_| is_full);
    repos
        .jobs()
        .set_cursor(job, last.map_or("", Id::as_str), ask.now)?;
    Ok(lines)
}

/// Ends the holds and offers that ran out, and gives their places to those who wait.
fn move_waitlists(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    let over = repos.bookings().run_out(None, ask.now, HOLDS_AT_ONCE)?;
    let mut sessions: BTreeSet<_> = over.into_iter().map(|row| row.session).collect();
    // Also where nothing ran out: the rules may have changed.
    let lines = some_lines(repos, ask)?;
    let more = lines.len() >= usize::try_from(LINES_AT_ONCE).unwrap_or(usize::MAX);
    sessions.extend(lines);
    for session in &sessions {
        let place = Place::read(session, repos).map_err(fault)?;
        fill(&place, repos, ask).map_err(fault)?;
    }
    let next = repos.bookings().next_run_out()?;
    let later = again(more, ask);
    Ok(next.map_or(later, |next| {
        next.clamp(after(ask.now, SignedDuration::from_secs(1)), later)
    }))
}

/// Nobody can use a pass or a gift card after its last day anyway, so this only keeps the books
/// right.
fn end_passes(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    let job = JobName::EndPasses;
    let column = "cursor_json";
    let cursor = repos.jobs().cursor(job)?;
    let read = |text: String| serde_json::from_str(&text).map_err(|_| DbFault::Corrupt { column });
    let after_this: Option<Id<Pass>> = cursor.map(read).transpose()?.flatten();
    let reached = worth::end_passes(after_this.as_ref(), PASSES_AT_ONCE, repos, ask)?;
    let cursor = serde_json::to_string(&reached).map_err(|_| DbFault::TooLarge)?;
    repos.jobs().set_cursor(job, &cursor, ask.now)?;
    let more_cards = gift_cards::end_old(repos, ask)?;
    let pause = if reached.is_some() || more_cards {
        PAUSE
    } else {
        QUARTER
    };
    Ok(after(ask.now, pause))
}

/// The next morning, because what decides changes by the day.
fn next_look(more: bool, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    if more {
        return Ok(after(ask.now, PAUSE));
    }
    let company = repos.company().get()?;
    let zone = company.map(|_| repos.company().time_zone()).transpose()?;
    let morning = zone.and_then(|zone| next_morning(&zone, ask.now));
    Ok(morning.unwrap_or_else(|| after(ask.now, DAY)))
}

/// Merchant by merchant, and again the next night.
async fn check_books(
    job: JobRow,
    store: &dyn Store,
    ask: &Ask<'_>,
    copy: Option<&dyn AsksCopy>,
) -> Result<(), DbFault> {
    let went = check_next(store, ask, copy).await;
    went.or_else(|fault| note_fault(job, &fault, store, ask))
}

/// It reads all the books, so the copy does it. While that one cannot, it has to wait.
async fn check_next(
    store: &dyn Store,
    ask: &Ask<'_>,
    copy: Option<&dyn AsksCopy>,
) -> Result<(), DbFault> {
    let job = JobName::CheckBooks;
    let mut next = None;
    store.look(&mut |repos| {
        let last = repos.jobs().cursor(job)?.filter(|last| !last.is_empty());
        next = next_to_check(last.as_deref(), repos)?;
        Ok(())
    })?;
    let compared = match (&next, copy) {
        (Some((merchant, _)), Some(copy)) => {
            let merchant = merchant.clone();
            questions::ask_copy(&Books { merchant }, copy).await?
        }
        (Some((merchant, _)), None) => Some(count_here(merchant, store)?),
        (None, _) => None,
    };
    let has_to_wait = next.is_some() && compared.is_none();
    store.change(&mut |repos| {
        if has_to_wait {
            // Once may be because it is filled just now. If it goes on, someone has to hear of it.
            let later = after(ask.now, COPY_WAITS);
            repos.jobs().failed(job, &DbFault::Unavailable, later)?;
            return Ok(Ending::Keep);
        }
        if let Some(((merchant, _), compared)) = next.as_ref().zip(compared.as_ref()) {
            keep_checks(merchant, compared, repos, ask.now)?;
        }
        let more = next.as_ref().filter(|(_, more)| *more);
        let cursor = more.map_or("", |(merchant, _)| merchant.as_str());
        repos.jobs().set_cursor(job, cursor, ask.now)?;
        let at = if more.is_some() {
            after(ask.now, PAUSE)
        } else {
            tonight(repos, ask)?
        };
        repos.jobs().went_well(job, ask.now, at)?;
        Ok(Ending::Keep)
    })
}

fn count_here(merchant: &Id<Merchant>, store: &dyn Store) -> Result<Compared, DbFault> {
    let mut checks = Vec::new();
    store.look(&mut |repos| {
        checks = repos.books().compare(merchant)?;
        Ok(())
    })?;
    let stood_at = None;
    Ok(Compared { checks, stood_at })
}

fn tonight(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    let company = repos.company().get()?;
    let zone = company.map(|_| repos.company().time_zone()).transpose()?;
    let night = zone.and_then(|zone| zone.next_night(ask.now));
    Ok(night.unwrap_or_else(|| after(ask.now, DAY)))
}

/// Nobody's health is kept on file for longer than it is of use to them.
fn forget_answers(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    crate::started::forget_old(repos, ask)?;
    let before = ask.now.checked_sub(ANSWERS_KEPT).unwrap_or(ask.now);
    let forgotten = repos
        .forms()
        .forget_answers(before, ask.now, ANSWERS_AT_ONCE)?;
    let more = forgotten >= u64::from(ANSWERS_AT_ONCE);
    Ok(after(ask.now, if more { PAUSE } else { DAY }))
}

/// One minute, two, four and so on.
pub(crate) fn wait(faults_before: u32) -> SignedDuration {
    if faults_before >= QUICK_TRIES {
        return DAY;
    }
    SignedDuration::from_mins(1_i64.checked_shl(faults_before).unwrap_or(1))
}

fn finish_sessions(repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let finished = repos.schedule().finish(ask.now, SESSIONS_AT_ONCE)?;
    repos.courses().finish_runs(ask.now)?;
    Ok(finished >= u64::from(SESSIONS_AT_ONCE))
}

/// Keeps every series planned up to the horizon.
fn make_sessions(repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let studios = repos.places().studios()?;
    if studios.is_empty() {
        return Ok(false);
    }
    let until = horizon(repos.company().time_zone()?.day(ask.now));
    let due = repos.schedule().series_to_make(until, SERIES_AT_ONCE)?;
    for series in &due {
        if let Some(studio) = studios.iter().find(|studio| studio.id == series.studio) {
            let days = series.rule.days_between(tomorrow(series.made_until), until);
            for day in days {
                make(series, day, &studio.time_zone, repos, ask)?;
            }
        }
        repos.schedule().set_made_until(&series.id, until)?;
    }
    Ok(!due.is_empty())
}

fn tomorrow(day: Date) -> Date {
    day.tomorrow().unwrap_or(day)
}

/// A day whose room or instructor is taken is left out, and staff hear of it.
fn make(
    series: &SeriesRow,
    day: Date,
    zone: &Zone,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let planned = on_day(series, day, zone, ask).and_then(|session| {
        // Not also what standing times will need: one that is planned now is refused then, and a series
        // that was there before stays.
        check_free(&session, repos, ask.now)?;
        Ok(session)
    });
    match planned {
        Ok(session) => repos.schedule().add_session(&session),
        Err(Stop::Db(fault)) => Err(fault),
        Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => {
            let series = series.id.clone();
            let event = DomainEvent::SessionNotMade { series, day };
            repos.events().add(&event, ask.actor, ask.now)
        }
    }
}
