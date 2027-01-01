//! The new instance pulls all of a studio from the old one, a step at a time, from its alarm.

mod backup;
mod files;

use std::rc::Rc;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::moving::{MoveState, OldOrNew};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::Actor;
use openmind_core::id::{EffectRow, Id, Kind};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::moving::{
    MoveFault, NewSide, NewState, OldState, Question, check_other, word_of_reason,
};
use openmind_core::sign_in::after;
use openmind_ports::ambient::{Clock, Entropy, IdSource};
use openmind_ports::backups::Shape;
use openmind_ports::backups::{Archive, Breath, BucketObjects, Copier, Replacer, TrialRestore};
use openmind_ports::database::DbFault;
use openmind_ports::moving::{OldFault, OldInstance, OldInstances, OldRefusal};
use openmind_ports::repos::moves::KeptNo;
use openmind_ports::repos::{Repos, Store};
use openmind_ports::service::ServiceFault;

use super::noes;

const FIVE_MINUTES: SignedDuration = SignedDuration::from_mins(5);
const STOP_POLL: SignedDuration = SignedDuration::from_secs(2);
const REHEARSAL_LASTS: SignedDuration = SignedDuration::from_hours(1);
const LONGEST_FAULT_WAIT: i64 = 300;
const LONGEST_ARRIVED_WAIT: i64 = 60;

/// What the engine reaches for.
pub struct World<'a> {
    pub store: &'a dyn Store,
    pub copier: &'a dyn Copier,
    pub archive: &'a dyn Archive,
    pub ours: &'a dyn BucketObjects,
    pub trial: &'a dyn TrialRestore,
    pub breath: &'a dyn Breath,
    pub replacer: &'a dyn Replacer,
    pub old_sides: &'a dyn OldInstances,
    pub root: &'a RootKey,
    pub ids: &'a dyn IdSource,
    pub entropy: &'a dyn Entropy,
    pub clock: &'a dyn Clock,
}

impl std::fmt::Debug for World<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("World(..)")
    }
}

/// Why a step did not finish.
pub(crate) enum Stuck {
    Service(ServiceFault),
    Refused(OldRefusal),
    Fault(MoveFault),
    Db(DbFault),
}

impl From<ServiceFault> for Stuck {
    fn from(fault: ServiceFault) -> Self {
        Self::Service(fault)
    }
}

impl From<DbFault> for Stuck {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

impl From<OldFault> for Stuck {
    fn from(fault: OldFault) -> Self {
        match fault {
            OldFault::Refused(refusal) => Self::Refused(refusal),
            OldFault::Service(service) => Self::Service(service),
        }
    }
}

/// Not over what a person said meanwhile, such as to call it off. [`run`] then begins anew.
fn save(world: &World<'_>, side: &NewSide, now: Timestamp) -> Result<(), DbFault> {
    super::door::save(world.store, side, now)
}

fn current(world: &World<'_>) -> Result<Option<NewSide>, DbFault> {
    let mut found = None;
    world.store.look(&mut |repos| {
        found = repos.moves().new_side()?;
        Ok(())
    })?;
    Ok(found)
}

fn old_of(world: &World<'_>, side: &NewSide) -> Result<Rc<dyn OldInstance>, DbFault> {
    let claim = world
        .root
        .open(Purpose::MoveClaim, "", &side.claim_sealed)
        .map_err(|_| DbFault::Corrupt {
            column: "claim_sealed",
        })?;
    Ok(world.old_sides.at(&side.from, &claim))
}

fn fault_wait(tries: u32) -> SignedDuration {
    let doublings = tries.saturating_sub(1).min(6);
    let factor = 1_i64.checked_shl(doublings).unwrap_or(60).max(1);
    let seconds = 5_i64
        .checked_mul(factor)
        .unwrap_or(LONGEST_FAULT_WAIT)
        .min(LONGEST_FAULT_WAIT);
    SignedDuration::from_secs(seconds)
}

fn arrived_wait(tries: u32) -> SignedDuration {
    let doublings = tries.saturating_sub(1).min(5);
    let factor = 1_i64.checked_shl(doublings).unwrap_or(30).max(1);
    let seconds = 2_i64
        .checked_mul(factor)
        .unwrap_or(LONGEST_ARRIVED_WAIT)
        .min(LONGEST_ARRIVED_WAIT);
    SignedDuration::from_secs(seconds)
}

fn deadline_of(side: &NewSide) -> Option<Timestamp> {
    match side.state {
        NewState::Rehearsing => side.phases.rehearsing.map(|at| after(at, REHEARSAL_LASTS)),
        NewState::Going | NewState::Copying => side
            .stop_until
            .map(|until| until.checked_sub(FIVE_MINUTES).unwrap_or(until)),
        NewState::Ready | NewState::Rehearsed | NewState::Arrived => None,
    }
}

fn words_of(refusal: &OldRefusal) -> MoveFault {
    word_of_reason(&refusal.word())
}

async fn owed_now(
    world: &World<'_>,
    old: &dyn OldInstance,
    mut side: NewSide,
    now: Timestamp,
) -> Result<(NewSide, Option<Timestamp>), DbFault> {
    let Some(number) = side.stop_number.clone() else {
        side.let_go_owed = false;
        side.last_seen_at = now;
        save(world, &side, now)?;
        return Ok((side, None));
    };
    let done = |side: &mut NewSide, now: Timestamp| {
        side.let_go_owed = false;
        side.stop_number = None;
        side.stop_until = None;
        side.stopped_at = None;
        side.last_seen_at = now;
    };
    match old.let_go(&number).await {
        Ok(()) | Err(OldFault::Refused(_)) => {
            done(&mut side, now);
            save(world, &side, now)?;
            Ok((side, None))
        }
        Err(OldFault::Service(_)) => {
            if side.stop_until.is_some_and(|until| now >= until) {
                done(&mut side, now);
                save(world, &side, now)?;
                return Ok((side, None));
            }
            let tries = side.tries.saturating_add(1);
            let wait = fault_wait(tries);
            let mut saved = side.touched(now);
            saved.tries = tries;
            save(world, &saved, now)?;
            let next = after(now, wait);
            let next = side.stop_until.map_or(next, |until| next.min(until));
            Ok((saved, Some(next)))
        }
    }
}

async fn give_up(
    world: &World<'_>,
    side: &NewSide,
    fault: MoveFault,
    owes_let_go: bool,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    let next = if owes_let_go {
        side.failed_owing(fault, now)
    } else {
        side.failed(fault, now)
    }
    .map_err(|_| DbFault::Corrupt { column: "state" })?;
    save(world, &next, now)?;
    if !next.let_go_owed {
        return Ok(None);
    }
    let old = old_of(world, &next)?;
    let (_, wait) = owed_now(world, &*old, next, now).await?;
    Ok(wait)
}

async fn wait_again(
    world: &World<'_>,
    side: &NewSide,
    owes_let_go: bool,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    let tries = side.tries.saturating_add(1);
    let wait = fault_wait(tries);
    let mut saved = side.touched(now);
    saved.tries = tries;
    save(world, &saved, now)?;
    let wanted = after(now, wait);
    if let Some(limit) = deadline_of(side) {
        if now >= limit {
            return give_up(world, &saved, MoveFault::OutOfTime, owes_let_go, now).await;
        }
        return Ok(Some(wanted.min(limit)));
    }
    Ok(Some(wanted))
}

async fn handle_stuck(
    world: &World<'_>,
    side: &NewSide,
    stuck: Stuck,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    let owes = matches!(side.state, NewState::Going | NewState::Copying);
    match stuck {
        Stuck::Db(fault) => Err(fault),
        Stuck::Service(_fault) => wait_again(world, side, owes, now).await,
        Stuck::Fault(fault) => give_up(world, side, fault, owes, now).await,
        Stuck::Refused(refusal) => {
            let fault = words_of(&refusal);
            give_up(world, side, fault, owes, now).await
        }
    }
}

async fn checked_state(world: &World<'_>, old: &dyn OldInstance) -> Result<MoveState, Stuck> {
    let state = old.state().await.map_err(Stuck::from)?;
    let own_name = world.root.name();
    if state.root_key_name.as_deref() != Some(own_name.as_str()) {
        return Err(Stuck::Fault(MoveFault::WrongRootKey));
    }
    if state.migrations > world.copier.knows_steps() {
        return Err(Stuck::Fault(MoveFault::NeedsNewerRelease));
    }
    if state.state != OldState::Taken {
        return Err(Stuck::Fault(MoveFault::NotTaken));
    }
    Ok(state)
}

async fn settle_stuck(
    world: &World<'_>,
    turn: u32,
    result: Result<Option<Timestamp>, Stuck>,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    match result {
        Ok(done) => Ok(done),
        Err(Stuck::Db(fault)) => Err(fault),
        Err(stuck) => {
            let side = current(world)?.ok_or(DbFault::Corrupt { column: "state" })?;
            // What went wrong belongs to a move that somebody turned meanwhile.
            if side.turn != turn {
                return Ok(Some(now));
            }
            handle_stuck(world, &side, stuck, now).await
        }
    }
}

async fn files_here(
    world: &World<'_>,
    old: &dyn OldInstance,
    side: &NewSide,
    is_last: bool,
    now: Timestamp,
) -> Result<(NewSide, Option<Timestamp>), Stuck> {
    match files::sync(world, side, old, is_last, now).await {
        Ok(files::FilesStep::Complete(next)) => Ok((next, None)),
        Ok(files::FilesStep::TimeUp(next)) => Ok((next, Some(now))),
        Err(stuck) => Err(stuck),
    }
}

async fn backup_wait_here(
    world: &World<'_>,
    old: &dyn OldInstance,
    side: &NewSide,
    since: backup::Since,
    now: Timestamp,
) -> Result<(NewSide, Option<Timestamp>), Stuck> {
    match backup::wait(world, old, side.clone(), since, now).await {
        Ok(backup::WaitOutcome::Found(next)) => Ok((next, None)),
        Ok(backup::WaitOutcome::Wait(next, at)) => Ok((next, Some(at))),
        Err(stuck) => Err(stuck),
    }
}

async fn rehearsal_try(
    world: &World<'_>,
    old: &dyn OldInstance,
    mut side: NewSide,
    now: Timestamp,
) -> Result<Option<Timestamp>, Stuck> {
    let old_state = checked_state(world, old).await?;
    if !side.is_files_complete {
        let (next, wait) = files_here(world, old, &side, false, now).await?;
        side = next;
        save(world, &side, now)?;
        if let Some(at) = wait {
            return Ok(Some(at));
        }
    }
    if side.backup.is_none() {
        let (next, wait) = backup_wait_here(world, old, &side, backup::Since::Asked, now).await?;
        side = next;
        save(world, &side, now)?;
        if let Some(at) = wait {
            return Ok(Some(at));
        }
    }
    let copied = backup::copy(world, old, &side).await?;
    let (tried, _) = backup::trial(world, &side, &copied.manifest, now).await?;
    let report = backup::report_of(&tried, &copied.manifest, &old_state);
    let next = tried
        .rehearsed(report, now)
        .map_err(|_| DbFault::Corrupt { column: "state" })?;
    backup::remove_one(world, &copied.manifest.backup_id).await?;
    save(world, &next, now)?;
    Ok(None)
}

async fn rehearsal_step(
    world: &World<'_>,
    old: &dyn OldInstance,
    side: NewSide,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    let turn = side.turn;
    let result = rehearsal_try(world, old, side, now).await;
    settle_stuck(world, turn, result, now).await
}

async fn send_stop(
    world: &World<'_>,
    old: &dyn OldInstance,
    side: &NewSide,
    number: &str,
    now: Timestamp,
) -> Result<NewSide, Stuck> {
    if side.stop_until.is_some() {
        return Ok(side.clone());
    }
    let stopped = old.stop_work(number).await.map_err(Stuck::from)?;
    let mut next = side.clone();
    next.stop_until = Some(stopped.until);
    next.stopped_at = stopped.stopped_at;
    next.last_seen_at = now;
    save(world, &next, now)?;
    Ok(next)
}

fn going_fault(state: &MoveState, number: &str) -> Option<MoveFault> {
    match state.state {
        OldState::Stopping | OldState::Stopped => {
            let is_ours = state
                .stop
                .as_ref()
                .is_some_and(|stop| stop.number == number);
            (!is_ours).then_some(MoveFault::Taken)
        }
        OldState::Open => Some(MoveFault::NotThere),
        OldState::Taken => Some(MoveFault::StopEnded),
        OldState::Moved => Some(MoveFault::Moved),
    }
}

async fn going_try(
    world: &World<'_>,
    old: &dyn OldInstance,
    mut side: NewSide,
    now: Timestamp,
) -> Result<Option<Timestamp>, Stuck> {
    let number = side.stop_number.clone().ok_or(DbFault::Corrupt {
        column: "stop_number",
    })?;
    side = send_stop(world, old, &side, &number, now).await?;
    if let Some(limit) = deadline_of(&side)
        && now >= limit
    {
        return give_up(world, &side, MoveFault::OutOfTime, true, now)
            .await
            .map_err(Stuck::Db);
    }
    let state = old.state().await.map_err(Stuck::from)?;
    if let Some(fault) = going_fault(&state, &number) {
        return Err(Stuck::Fault(fault));
    }
    if state.state == OldState::Stopped {
        let at = state
            .stop
            .and_then(|stop| stop.stopped_at)
            .or(side.stopped_at)
            .unwrap_or(now);
        let mut next = side
            .stopped(now)
            .map_err(|_| DbFault::Corrupt { column: "state" })?;
        next.stopped_at = Some(at);
        save(world, &next, now)?;
        return Ok(Some(now));
    }
    save(world, &side.touched(now), now)?;
    Ok(Some(after(now, STOP_POLL)))
}

async fn going_step(
    world: &World<'_>,
    old: &dyn OldInstance,
    side: NewSide,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    let turn = side.turn;
    let result = going_try(world, old, side, now).await;
    settle_stuck(world, turn, result, now).await
}

async fn copying_try(
    world: &World<'_>,
    old: &dyn OldInstance,
    mut side: NewSide,
    now: Timestamp,
) -> Result<Option<Timestamp>, Stuck> {
    if side.backup.is_none() {
        let threshold = side.stopped_at.unwrap_or(now);
        let (next, wait) =
            backup_wait_here(world, old, &side, backup::Since::At(threshold), now).await?;
        side = next;
        save(world, &side, now)?;
        if let Some(at) = wait {
            return Ok(Some(at));
        }
    }
    if !side.is_files_complete {
        let (next, wait) = files_here(world, old, &side, true, now).await?;
        side = next;
        save(world, &side, now)?;
        if let Some(at) = wait {
            return Ok(Some(at));
        }
    }
    let copied = backup::copy(world, old, &side).await?;
    let (tried, shape) = backup::trial(world, &side, &copied.manifest, now).await?;
    finish_copying(world, &tried, (&copied, &shape), &side, now).await?;
    Ok(Some(now))
}

async fn copying_step(
    world: &World<'_>,
    old: &dyn OldInstance,
    side: NewSide,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    let turn = side.turn;
    let result = copying_try(world, old, side, now).await;
    settle_stuck(world, turn, result, now).await
}

async fn arrived_step(
    world: &World<'_>,
    old: &dyn OldInstance,
    side: NewSide,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    let number = side.stop_number.clone().ok_or(DbFault::Corrupt {
        column: "stop_number",
    })?;
    let backup = side
        .backup
        .clone()
        .ok_or(DbFault::Corrupt { column: "backup" })?;
    match old.give_over(&number, &backup).await {
        Ok(given) => {
            let noes = noes::kept_from_given(&given)?;
            let mut new_id = || -> Result<Id<EffectRow>, DbFault> {
                let text = world.ids.next(EffectRow::PREFIX);
                text.parse().map_err(|_| DbFault::Corrupt { column: "id" })
            };
            let mut carry =
                |repos: &dyn Repos,
                 list: &[KeptNo],
                 by: &Actor,
                 at: Timestamp|
                 -> Result<(), DbFault> { noes::carry_out(repos, list, (by, at)) };
            world.replacer.start(now, &noes, &mut new_id, &mut carry)?;
            Ok(None)
        }
        Err(OldFault::Service(_)) => retry_arrived(world, &side, now),
        Err(OldFault::Refused(refusal)) => arrived_refused(world, old, side, refusal, now).await,
    }
}

async fn arrived_refused(
    world: &World<'_>,
    old: &dyn OldInstance,
    mut side: NewSide,
    refusal: OldRefusal,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    let fault = words_of(&refusal);
    if refusal.code != ProblemCode::WrongMoment || fault == MoveFault::Refused {
        return ask_works(world, old, side, now).await;
    }
    if fault == MoveFault::Moved {
        return retry_arrived(world, &side, now);
    }
    // It said clearly that it did not give over. If its hour still runs, it need not wait for it.
    side = side
        .failed_owing(fault, now)
        .map_err(|_| DbFault::Corrupt { column: "state" })?;
    world.replacer.throw_away(now, &side)?;
    Ok(Some(now))
}

async fn ask_works(
    world: &World<'_>,
    old: &dyn OldInstance,
    mut side: NewSide,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    let mut bytes = [0_u8; 32];
    world.entropy.fill(&mut bytes);
    let question = Question::new(bytes, side.address.clone(), side.from.clone());
    let is_works = match old.other(&question.text(), &side.address).await {
        Ok(answer) => {
            check_other(
                world.root,
                &question,
                &side.from,
                answer.stands.as_str(),
                &answer.proof,
            ) && answer.stands == OldOrNew::Works
        }
        Err(_) => false,
    };
    if !is_works {
        return retry_arrived(world, &side, now);
    }
    side = side
        .failed(MoveFault::NotThere, now)
        .map_err(|_| DbFault::Corrupt { column: "state" })?;
    world.replacer.throw_away(now, &side)?;
    Ok(None)
}

fn retry_arrived(
    world: &World<'_>,
    side: &NewSide,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    let tries = side.tries.saturating_add(1);
    let wait = arrived_wait(tries);
    let mut saved = side.touched(now);
    saved.tries = tries;
    save(world, &saved, now)?;
    Ok(Some(after(now, wait)))
}

async fn finish_copying(
    world: &World<'_>,
    tried: &NewSide,
    (copied, shape): (&backup::Copied, &Shape),
    side: &NewSide,
    now: Timestamp,
) -> Result<(), Stuck> {
    let report = side
        .report
        .clone()
        .unwrap_or_else(|| backup::report_of_parts(tried, &copied.manifest, Vec::new(), 0));
    let report = backup::with_tables(report, tried, &copied.manifest);
    let mut arrived = tried
        .arrived(copied.manifest.backup_id.clone(), now)
        .map_err(|_| DbFault::Corrupt { column: "state" })?;
    arrived.report = Some(report);
    let keep = copied.manifest.backup_id.clone();
    backup::remove_other_backups(world, &keep).await?;
    backup::replace_move(world, &arrived, (&copied.manifest, shape), now).await?;
    Ok(())
}

async fn run_side(
    world: &World<'_>,
    old: &dyn OldInstance,
    side: NewSide,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    match side.state {
        NewState::Ready | NewState::Rehearsed => Ok(None),
        NewState::Rehearsing => rehearsal_step(world, old, side, now).await,
        NewState::Going => going_step(world, old, side, now).await,
        NewState::Copying => copying_step(world, old, side, now).await,
        NewState::Arrived => arrived_step(world, old, side, now).await,
    }
}

/// Goes on from where the move stands, and answers when to come again. `None` when a person has to
/// say something.
pub async fn run(world: &World<'_>, now: Timestamp) -> Result<Option<Timestamp>, DbFault> {
    let Some(side) = current(world)? else {
        return Ok(None);
    };
    let turn = side.turn;
    match go_on(world, side, now).await {
        // Someone turned the move while this was under way, so what it wanted to save is of no use.
        Err(_) if current(world)?.is_some_and(|side| side.turn != turn) => Ok(Some(now)),
        done => done,
    }
}

async fn go_on(
    world: &World<'_>,
    mut side: NewSide,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    let old = old_of(world, &side)?;
    if side.let_go_owed {
        let (next, wait) = owed_now(world, &*old, side, now).await?;
        side = next;
        if let Some(at) = wait {
            return Ok(Some(at));
        }
        if matches!(side.state, NewState::Ready | NewState::Rehearsed) {
            return Ok(None);
        }
    }
    if let Some(limit) = deadline_of(&side)
        && now >= limit
    {
        let owes = matches!(side.state, NewState::Going | NewState::Copying);
        return give_up(world, &side, MoveFault::OutOfTime, owes, now).await;
    }
    run_side(world, &*old, side, now).await
}
