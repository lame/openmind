//! What the old instance decides for a move: where it stands, its ticket, and the requests of the
//! new side.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_contract::moving::{
    MoveAsksOther, MoveBackedUp, MoveGivenOver, MoveNames, MoveObject, MoveOtherAnswer, MoveState,
    MoveStop, MoveStopped, MoveTake, MoveTaken, OldOrNew,
};
use openmind_contract::problem::{Param, ProblemCode};
use openmind_contract::upkeep::{BackupAsked, BackupState, MovingInfo};
use openmind_core::access::{Actor, HeldRole, OwnWork, Role, RoleAt, Scope};
use openmind_core::id::Id;
use openmind_core::keys::{RootKey, same, token_hash};
use openmind_core::moving::{
    CLAIM_LASTS, No, OldSide, OldState, Question, TICKET_LASTS, is_good_origin, prove_other,
};
use openmind_core::sign_in::after;
use openmind_core::variable::{Place, Values, Variable};
use openmind_ports::backups::{BucketObject, BucketObjects};
use openmind_ports::database::DbFault;
use openmind_ports::effects::Notice;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::moves::{MoveNow, MoveStood};
use openmind_ports::repos::{DomainEvent, Ending, Repos, Store};

use super::noes;
use crate::action::{Ask, Refusal, Stop};
use crate::backups::REBUILT;
use crate::rebuild::BETWEEN;
use crate::sign_in::{may_sign_in, tell};

/// The most names that one page of the bucket looks at.
const NAMES_PER_PAGE: u32 = 500;

/// What the instance was given, for the facts of [`MoveState`].
#[derive(Clone, Debug, Default)]
pub struct World {
    pub release: Option<String>,
    pub email_from: Option<String>,
    pub given: Values,
    pub root_key_name: Option<String>,
}

/// Where an instance stands, after the passage of time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    Run,
    New,
    Shut(Box<OldSide>),
    Moved(Box<OldSide>),
}

/// What a look found. An hour that just passed asks the other side first.
#[derive(Debug)]
pub enum Looked {
    Standing(Standing),
    HourOver(Box<OldSide>),
}

/// A refusal that names its reason in one word.
pub fn reason(word: &str) -> Refusal {
    let param = Param::Text(word.to_owned());
    Refusal {
        code: ProblemCode::WrongMoment,
        params: BTreeMap::from([("reason".to_owned(), param)]),
        fields: Vec::new(),
    }
}

pub fn no_word(no: No) -> &'static str {
    match no {
        No::NotThere => "not_there",
        No::Taken => "taken",
        No::Over => "over",
        No::WrongPlace => "wrong_place",
        No::StopEnded => "stop_ended",
        No::TooLate => "too_late",
        No::NotStopped => "not_stopped",
        No::BackupTooOld => "backup_too_old",
        No::Moved => "moved",
    }
}

pub fn no_stop(no: No) -> Stop {
    if no == No::NotThere {
        return ProblemCode::NotFound.into();
    }
    reason(no_word(no)).into()
}

fn job_actor() -> Actor {
    Actor::Job(OwnWork::TimedJobs)
}

pub(crate) fn note_move(repos: &dyn Repos, by: &Actor, now: Timestamp) -> Result<(), DbFault> {
    let event = DomainEvent::MoveChanged;
    repos.events().add(&event, by, now)
}

fn standing_of(old: OldSide) -> Standing {
    match old.state {
        OldState::Stopping | OldState::Stopped => Standing::Shut(Box::new(old)),
        OldState::Moved => Standing::Moved(Box::new(old)),
        OldState::Open | OldState::Taken => Standing::Run,
    }
}

/// Where this instance stands, with time applied and a stopping side drained when nothing runs.
pub fn look(store: &dyn Store, now: Timestamp, is_idle: bool) -> Result<Looked, DbFault> {
    let mut looked = Looked::Standing(Standing::Run);
    store.change(&mut |repos| {
        looked = match repos.moves().current()? {
            None => Looked::Standing(Standing::Run),
            Some(MoveNow::New(_)) => Looked::Standing(Standing::New),
            Some(MoveNow::Old(old)) => look_old(repos, *old, now, is_idle)?,
        };
        Ok(Ending::Keep)
    })?;
    Ok(looked)
}

fn look_old(
    repos: &dyn Repos,
    old: OldSide,
    now: Timestamp,
    is_idle: bool,
) -> Result<Looked, DbFault> {
    let is_hour = matches!(old.state, OldState::Stopping | OldState::Stopped)
        && old.stop_until.is_some_and(|until| now >= until);
    if is_hour {
        return Ok(Looked::HourOver(Box::new(old)));
    }
    let settled = old
        .settle(now)
        .map_err(|_| DbFault::Corrupt { column: "state" })?;
    let Some(mut side) = settled else {
        repos.moves().set_old(None, now)?;
        note_move(repos, &job_actor(), now)?;
        return Ok(Looked::Standing(Standing::Run));
    };
    let mut changed = side != old;
    if side.state == OldState::Stopping && is_idle && repos.effects().how_many_run(now)? == 0 {
        side = side
            .drained(now)
            .map_err(|_| DbFault::Corrupt { column: "state" })?;
        changed = true;
    }
    if changed {
        repos.moves().set_old(Some(&side), now)?;
        note_move(repos, &job_actor(), now)?;
    }
    Ok(Looked::Standing(standing_of(side)))
}

/// After the hour: go on, or become moved when the other side proved that it works.
pub fn after_hour(store: &dyn Store, now: Timestamp, is_works: bool) -> Result<Standing, DbFault> {
    let mut standing = Standing::Run;
    store.change(&mut |repos| {
        standing = match repos.moves().current()? {
            None => Standing::Run,
            Some(MoveNow::New(_)) => Standing::New,
            Some(MoveNow::Old(old)) => after_hour_old(repos, *old, now, is_works)?,
        };
        Ok(Ending::Keep)
    })?;
    Ok(standing)
}

fn after_hour_old(
    repos: &dyn Repos,
    old: OldSide,
    now: Timestamp,
    is_works: bool,
) -> Result<Standing, DbFault> {
    let is_due = matches!(old.state, OldState::Stopping | OldState::Stopped)
        && old.stop_until.is_some_and(|until| now >= until);
    if !is_due {
        return Ok(standing_of(old));
    }
    if is_works {
        let next = old
            .moved_by_itself(now)
            .map_err(|_| DbFault::Corrupt { column: "state" })?;
        repos.moves().set_old(Some(&next), now)?;
        note_move(repos, &job_actor(), now)?;
        return Ok(Standing::Moved(Box::new(next)));
    }
    let next = old
        .settle(now)
        .map_err(|_| DbFault::Corrupt { column: "state" })?;
    if let Some(next) = next {
        repos.moves().set_old(Some(&next), now)?;
        note_move(repos, &job_actor(), now)?;
        Ok(standing_of(next))
    } else {
        repos.moves().set_old(None, now)?;
        note_move(repos, &job_actor(), now)?;
        Ok(Standing::Run)
    }
}

/// Whether no new work may begin here.
pub fn is_shut(repos: &dyn Repos) -> Result<bool, DbFault> {
    Ok(match repos.moves().current()? {
        None => false,
        Some(MoveNow::New(_)) => true,
        Some(MoveNow::Old(old)) => old.is_shut(),
    })
}

pub fn is_shut_store(store: &dyn Store) -> Result<bool, DbFault> {
    let mut shut = false;
    store.look(&mut |repos| {
        shut = is_shut(repos)?;
        Ok(())
    })?;
    Ok(shut)
}

/// When the stop ends by itself, while there is one.
pub fn stop_ends(store: &dyn Store) -> Result<Option<Timestamp>, DbFault> {
    let mut until = None;
    store.look(&mut |repos| {
        until = match repos.moves().current()? {
            Some(MoveNow::Old(old)) if is_standing_still(&old) => old.stop_until,
            _ => None,
        };
        Ok(())
    })?;
    Ok(until)
}

fn is_standing_still(old: &OldSide) -> bool {
    matches!(old.state, OldState::Stopping | OldState::Stopped)
}

/// What a restore may do here, and whether it must ask the other side first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestorePlace {
    Allowed,
    Moving,
    /// Only with the words that the other side is gone, after asking it.
    OtherSide {
        own: String,
        other: String,
    },
}

/// What a restore may do here, and how the move stood at the same moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestoreMoment {
    pub place: RestorePlace,
    pub stood: MoveStood,
}

pub fn restore_moment(store: &dyn Store) -> Result<RestoreMoment, DbFault> {
    let mut moment = RestoreMoment {
        place: RestorePlace::Allowed,
        stood: MoveStood::Works,
    };
    store.look(&mut |repos| {
        let current = repos.moves().current()?;
        moment.stood = MoveStood::of(current.as_ref());
        moment.place = match current {
            None => RestorePlace::Allowed,
            Some(MoveNow::Old(old)) => place_of_old(&old),
            Some(MoveNow::New(new)) if new.state == openmind_core::moving::NewState::Arrived => {
                RestorePlace::OtherSide {
                    own: new.address.clone(),
                    other: new.from.clone(),
                }
            }
            Some(MoveNow::New(_)) => RestorePlace::Moving,
        };
        Ok(())
    })?;
    Ok(moment)
}

fn place_of_old(old: &OldSide) -> RestorePlace {
    if !old.is_shut() {
        return RestorePlace::Allowed;
    }
    match (old.address.is_empty(), old.taken_by.clone()) {
        (false, Some(other)) if !other.is_empty() => RestorePlace::OtherSide {
            own: old.address.clone(),
            other,
        },
        _ => RestorePlace::Moving,
    }
}

/// What the upkeep door says of the move, if there is one.
pub fn upkeep_moving(store: &dyn Store, now: Timestamp) -> Result<Option<MovingInfo>, DbFault> {
    let mut found = None;
    store.change(&mut |repos| {
        found = match repos.moves().current()? {
            None => None,
            Some(MoveNow::New(new)) => Some(MovingInfo {
                side: "new".to_owned(),
                state: new.state.as_str().to_owned(),
                other: Some(new.from.clone()),
                may_be_deleted: !new.let_go_owed
                    && matches!(
                        new.state,
                        openmind_core::moving::NewState::Ready
                            | openmind_core::moving::NewState::Rehearsing
                            | openmind_core::moving::NewState::Rehearsed
                    ),
            }),
            Some(MoveNow::Old(old)) => {
                let settled = old
                    .settle(now)
                    .map_err(|_| DbFault::Corrupt { column: "state" })?;
                let Some(settled) = settled else {
                    repos.moves().set_old(None, now)?;
                    return Ok(Ending::Keep);
                };
                if settled != *old {
                    repos.moves().set_old(Some(&settled), now)?;
                }
                Some(MovingInfo {
                    side: "old".to_owned(),
                    state: settled.state.as_str().to_owned(),
                    other: settled.taken_by.clone(),
                    may_be_deleted: settled.may_be_deleted(),
                })
            }
        };
        Ok(Ending::Keep)
    })?;
    Ok(found)
}

/// As `crates/api/src/settings.rs` reads them. The last is only set for another company than Amazon,
/// and without it the new installation would ask Amazon with the key of that one.
const LEDGER_SETTINGS: [&str; 5] = [
    "LEDGER_BUCKET",
    "LEDGER_REGION",
    "LEDGER_KEY_ID",
    "LEDGER_KEY",
    "LEDGER_ENDPOINT",
];

fn cloudflare_names(repos: &dyn Repos, given: &Values) -> Result<Vec<String>, DbFault> {
    let rows = repos.variables().all()?;
    let names = Variable::ALL.into_iter().filter(|variable| {
        let is_given = given.get(*variable).is_some();
        let is_live = rows
            .iter()
            .any(|row| row.name.as_str() == variable.as_str() && row.place == Place::Live);
        is_given && !is_live
    });
    let mut names: Vec<_> = names.map(|variable| variable.as_str().to_owned()).collect();
    // Without them the new installation would copy nothing to the other company, and not say so.
    let ledger = repos.watch().ledger()?;
    if ledger.is_some_and(|ledger| ledger.off_at.is_none()) {
        names.extend(LEDGER_SETTINGS.map(str::to_owned));
    }
    Ok(names)
}

fn newest_backup(repos: &dyn Repos) -> Result<(Option<MoveBackedUp>, bool), DbFault> {
    let rows = repos.backups().backups()?;
    let is_backing_up = rows.iter().any(|row| row.state == BackupState::Copying);
    let newest = rows
        .into_iter()
        .find(openmind_ports::repos::backups::BackupRow::is_of_its_day);
    let newest = newest.map(|row| MoveBackedUp {
        id: row.id,
        began_at: row.started_at,
    });
    Ok((newest, is_backing_up))
}

fn stop_of(old: &OldSide) -> Option<MoveStopped> {
    let number = old.stop_number.clone()?;
    let until = old.stop_until?;
    Some(MoveStopped {
        number,
        until,
        stopped_at: old.stopped_at,
    })
}

fn ends_at(old: &OldSide) -> Option<Timestamp> {
    match old.state {
        OldState::Open => Some(after(old.made_at, TICKET_LASTS)),
        OldState::Taken | OldState::Stopping | OldState::Stopped => {
            old.taken_at.map(|at| after(at, CLAIM_LASTS))
        }
        OldState::Moved => None,
    }
}

/// The state of the old side, as both the owner and the new side see it.
pub fn state_of(repos: &dyn Repos, old: &OldSide, world: &World) -> Result<MoveState, DbFault> {
    let (newest_backup, is_backing_up) = newest_backup(repos)?;
    let email_to = repos
        .people()
        .mailbox(&old.made_by)?
        .map(|mailbox| mailbox.email.as_str().to_owned());
    let locale = repos
        .company()
        .get()?
        .map(|company| company.default_locale.as_str().to_owned());
    Ok(MoveState {
        state: old.state,
        made_by: Some(old.made_by.clone()),
        made_at: Some(old.made_at),
        email_to,
        email_from: world.email_from.clone(),
        locale,
        taken_by: old.taken_by.clone(),
        taken_at: old.taken_at,
        ends_at: ends_at(old),
        release: world.release.clone(),
        migrations: repos.moves().steps_seen()?,
        root_key_name: world.root_key_name.clone(),
        stop: stop_of(old),
        newest_backup,
        is_backing_up,
        passkey_only_people: repos.moves().passkey_only_people()?,
        heard_live: old.heard_live,
        settings_at_cloudflare: cloudflare_names(repos, &world.given)?,
    })
}

/// Whether whoever made the ticket could still make one. The key goes to whom they gave it.
fn is_still_owner(repos: &dyn Repos, old: &OldSide) -> Result<bool, DbFault> {
    let roles = repos.people().roles(&old.made_by)?;
    let is_owner =
        |held: &RoleAt| held.role == HeldRole::Named(Role::Owner) && held.at == Scope::Company;
    Ok(may_sign_in(&old.made_by, repos)? && roles.iter().any(is_owner))
}

/// The ticket as it stands for whoever uses it. It ends with its time, or with the owner who made it.
fn current_old(repos: &dyn Repos, now: Timestamp) -> Result<Option<OldSide>, DbFault> {
    let Some(MoveNow::Old(old)) = repos.moves().current()? else {
        return Ok(None);
    };
    let old = *old;
    let settled = old
        .settle(now)
        .map_err(|_| DbFault::Corrupt { column: "state" })?;
    let can_end = |old: &OldSide| matches!(old.state, OldState::Open | OldState::Taken);
    let settled = match settled {
        Some(old) if can_end(&old) && !is_still_owner(repos, &old)? => None,
        settled => settled,
    };
    let Some(settled) = settled else {
        repos.moves().set_old(None, now)?;
        note_move(repos, &job_actor(), now)?;
        return Ok(None);
    };
    if settled != old {
        repos.moves().set_old(Some(&settled), now)?;
        note_move(repos, &job_actor(), now)?;
    }
    Ok(Some(settled))
}

/// The old side with the passage of time applied, without writing it down.
pub fn settled_view(repos: &dyn Repos, now: Timestamp) -> Result<Option<OldSide>, DbFault> {
    let Some(MoveNow::Old(old)) = repos.moves().current()? else {
        return Ok(None);
    };
    old.settle(now)
        .map_err(|_| DbFault::Corrupt { column: "state" })
}

/// The old side with the passage of time applied, for the owner's own actions.
pub fn settle_now(store: &dyn Store, now: Timestamp) -> Result<Option<OldSide>, DbFault> {
    let mut found = None;
    store.change(&mut |repos| {
        found = current_old(repos, now)?;
        Ok(Ending::Keep)
    })?;
    Ok(found)
}

fn claimed_old(repos: &dyn Repos, claim: &str, now: Timestamp) -> Result<Option<OldSide>, Stop> {
    let Some(mut old) = current_old(repos, now).map_err(Stop::Db)? else {
        return Ok(None);
    };
    let Some(expected) = old.claim_hash.clone() else {
        return Ok(None);
    };
    let hash = token_hash(claim);
    if !same(hash.as_bytes(), expected.as_bytes()) {
        return Ok(None);
    }
    let used = old.use_claim(now).map_err(no_stop)?;
    if used != old {
        repos.moves().set_old(Some(&used), now)?;
        old = used;
    }
    Ok(Some(old))
}

fn with_claim<T>(
    store: &dyn Store,
    claim: &str,
    by: &Actor,
    now: Timestamp,
    mut work: impl FnMut(&dyn Repos, OldSide) -> Result<(T, Option<OldSide>), Stop>,
) -> Result<T, Stop> {
    let mut answer = None;
    let mut ending = Ending::Keep;
    let done = store.change(&mut |repos| {
        let found = match claimed_old(repos, claim, now) {
            Ok(found) => found,
            Err(stop) => {
                answer = Some(Err(stop));
                return Ok(Ending::Keep);
            }
        };
        let Some(old) = found else {
            answer = Some(Err(ProblemCode::NotFound.into()));
            return Ok(Ending::Keep);
        };
        match work(repos, old.clone()) {
            Ok((value, next)) => {
                if let Some(next) = next.filter(|next| *next != old) {
                    repos.moves().set_old(Some(&next), now)?;
                    note_move(repos, by, now)?;
                }
                answer = Some(Ok(value));
            }
            Err(stop) => {
                if matches!(stop, Stop::Db(_)) {
                    ending = Ending::Undo;
                }
                answer = Some(Err(stop));
            }
        }
        Ok(ending)
    });
    if let Err(fault) = done {
        return Err(Stop::Db(fault));
    }
    answer.unwrap_or(Err(Stop::Db(DbFault::Unavailable)))
}

/// The state of the old side, after the first good use of the claim.
pub fn state(
    store: &dyn Store,
    claim: &str,
    world: &World,
    active_requests: u64,
    now: Timestamp,
) -> Result<MoveState, Stop> {
    let by = Actor::Visitor;
    with_claim(store, claim, &by, now, |repos, old| {
        let mut next = old.clone();
        if old.state == OldState::Stopping
            && active_requests == 0
            && repos.effects().how_many_run(now)? == 0
        {
            next = old.drained(now).map_err(no_stop)?;
        }
        let shown = state_of(repos, &next, world).map_err(Stop::Db)?;
        Ok((shown, Some(next)))
    })
}

/// The ticket was taken by the new side.
pub fn take(store: &dyn Store, body: &MoveTake, ask: &Ask<'_>) -> Result<MoveTaken, Stop> {
    let hash = token_hash(body.take.0.reveal());
    let mut answer = None;
    let mut ending = Ending::Keep;
    let done = store.change(&mut |repos| {
        match take_inside(repos, (body, &hash), ask) {
            Ok(Ok(taken)) => {
                ending = Ending::Keep;
                answer = Some(Ok(taken));
            }
            Ok(Err(stop)) => {
                ending = if matches!(stop, Stop::Db(_)) {
                    Ending::Undo
                } else {
                    Ending::Keep
                };
                answer = Some(Err(stop));
            }
            Err(fault) => {
                ending = Ending::Undo;
                answer = Some(Err(Stop::Db(fault)));
            }
        }
        Ok(ending)
    });
    if let Err(fault) = done {
        return Err(Stop::Db(fault));
    }
    answer.unwrap_or(Err(Stop::Db(DbFault::Unavailable)))
}

fn origin_fits(old: &OldSide, asked: &str, own: &str) -> bool {
    is_good_origin(asked) && asked != own && (old.address.is_empty() || old.address != asked)
}

fn take_inside(
    repos: &dyn Repos,
    (body, hash): (&MoveTake, &str),
    ask: &Ask<'_>,
) -> Result<std::result::Result<MoveTaken, Stop>, DbFault> {
    let Some(mut old) = current_old(repos, ask.now)? else {
        return Ok(Err(ProblemCode::NotFound.into()));
    };
    if !origin_fits(&old, &body.origin, ask.origin) {
        return Ok(Err(ProblemCode::UnreadableRequest.into()));
    }
    let had_address = !old.address.is_empty();
    if !had_address {
        ask.origin.clone_into(&mut old.address);
    }
    let next = match old.take(hash, &body.origin, &body.claim_hash, ask.now) {
        Ok(next) => next,
        Err(no) => {
            if !had_address {
                repos.moves().set_old(Some(&old), ask.now)?;
            }
            return Ok(Err(no_stop(no)));
        }
    };
    let is_first_take = old.state == OldState::Open;
    repos.moves().set_old(Some(&next), ask.now)?;
    note_move(repos, ask.actor, ask.now)?;
    if is_first_take {
        let notice = Notice::MoveTicketTaken {
            address: body.origin.clone(),
        };
        tell_owners(repos, ask, &notice)?;
    }
    let sealed = next.sealed_root.clone().ok_or(DbFault::Corrupt {
        column: "sealed_root",
    })?;
    Ok(Ok(MoveTaken {
        sealed_root: sealed,
        root_key_name: ask.secrets.root.name(),
    }))
}

/// Asks for a backup, as the upkeep door does.
pub fn backup(store: &dyn Store, claim: &str, now: Timestamp) -> Result<BackupAsked, Stop> {
    let by = Actor::Visitor;
    with_claim(store, claim, &by, now, |repos, old| {
        if old.state == OldState::Moved {
            return Err(no_stop(No::Moved));
        }
        if repos.company().get()?.is_none() {
            return Err(ProblemCode::NotSetUp.into());
        }
        repos.jobs().hurry(JobName::BackUp, now)?;
        Ok((BackupAsked { asked_at: now }, None))
    })
}

/// Stops all work, with the number of this stop.
pub fn stop_work(
    store: &dyn Store,
    claim: &str,
    stop: &MoveStop,
    now: Timestamp,
) -> Result<MoveStopped, Stop> {
    let by = Actor::Visitor;
    with_claim(store, claim, &by, now, |_, old| {
        let next = old.stop(&stop.number, now).map_err(no_stop)?;
        let number = next.stop_number.clone().ok_or(DbFault::Corrupt {
            column: "stop_number",
        })?;
        let until = next.stop_until.ok_or(DbFault::Corrupt {
            column: "stop_until",
        })?;
        let shown = MoveStopped {
            number,
            until,
            stopped_at: next.stopped_at,
        };
        Ok((shown, Some(next)))
    })
}

/// Goes on as before.
pub fn let_go(store: &dyn Store, claim: &str, number: &str, now: Timestamp) -> Result<(), Stop> {
    let by = Actor::Visitor;
    with_claim(store, claim, &by, now, |_, old| {
        let next = old.let_go(number, now).map_err(no_stop)?;
        Ok(((), Some(next)))
    })
}

/// The last step, with the backup that began after the stop.
pub fn give_over(
    store: &dyn Store,
    claim: &str,
    asked: &openmind_contract::moving::MoveGiveOver,
    now: Timestamp,
) -> Result<MoveGivenOver, Stop> {
    let by = Actor::Visitor;
    with_claim(store, claim, &by, now, |repos, old| {
        if old.state != OldState::Moved && !is_still_owner(repos, &old)? {
            return Err(ProblemCode::NotFound.into());
        }
        let began = if old.state == OldState::Moved
            && old.stop_number.as_deref() == Some(asked.number.as_str())
        {
            Some(now)
        } else {
            checked_backup(repos, &asked.backup_id)?
        };
        let began = began.ok_or_else(|| Stop::from(reason("backup_not_checked")))?;
        let next = old.give_over(&asked.number, began, now).map_err(no_stop)?;
        let noes = repos.moves().kept_noes()?;
        let given = noes::given_over(&noes).map_err(Stop::Db)?;
        Ok((given, Some(next)))
    })
}

fn checked_backup(
    repos: &dyn Repos,
    id: &Id<openmind_core::id::Backup>,
) -> Result<Option<Timestamp>, Stop> {
    let rows = repos.backups().backups()?;
    let found = rows
        .into_iter()
        .find(|row| row.id == *id && row.is_of_its_day());
    Ok(found.map(|row| row.started_at))
}

/// The new instance works, so this one may be deleted.
pub fn live(store: &dyn Store, claim: &str, now: Timestamp) -> Result<(), Stop> {
    let by = Actor::Visitor;
    with_claim(store, claim, &by, now, |repos, old| {
        let next = old.heard_live(now).map_err(no_stop)?;
        for no in repos.moves().kept_noes()? {
            if !noes::is_for_forward(&no, old.noes_given_at) {
                repos.moves().forget_no(no.kind, &no.about)?;
            }
        }
        Ok(((), Some(next)))
    })
}

/// A page of the bucket, without what is under `upkeep/` or `backups/`.
pub async fn names(
    bucket: &dyn BucketObjects,
    store: &dyn Store,
    claim: &str,
    cursor: Option<&str>,
    now: Timestamp,
) -> Result<MoveNames, Stop> {
    let by = Actor::Visitor;
    with_claim(store, claim, &by, now, |_, old| Ok((old, None)))?;
    let page = bucket
        .page(cursor, NAMES_PER_PAGE)
        .await
        .map_err(|_| Stop::Refused(ProblemCode::ServiceUnavailable.into()))?;
    let items = page
        .items
        .into_iter()
        .filter(|entry| is_carried(&entry.name))
        .map(|entry| MoveObject {
            name: entry.name,
            size_bytes: entry.size_bytes,
            etag: entry.etag,
        })
        .collect();
    Ok(MoveNames {
        items,
        cursor: page.cursor,
    })
}

/// Not what belongs to one instance alone: who may come in from outside, its backups, and where its
/// database was before each upgrade, which no other database understands. And nothing of what was put
/// together from the ledger.
pub fn is_carried(name: &str) -> bool {
    !["upkeep/", "backups/", "upgrades/", REBUILT, BETWEEN]
        .iter()
        .any(|folder| name.starts_with(folder))
}

/// One object of the bucket, if a move may read it.
pub async fn object(
    bucket: &dyn BucketObjects,
    store: &dyn Store,
    claim: &str,
    name: &str,
    now: Timestamp,
) -> Result<BucketObject, Stop> {
    let by = Actor::Visitor;
    let old = with_claim(store, claim, &by, now, |_, old| Ok((old, None)))?;
    if !may_read_object(store, old.taken_at, name)? {
        return Err(ProblemCode::NotFound.into());
    }
    match bucket.object(name).await {
        Ok(Some(found)) => Ok(found),
        Ok(None) => Err(ProblemCode::NotFound.into()),
        Err(_) => Err(ProblemCode::ServiceUnavailable.into()),
    }
}

/// Of the backups those that were made and checked since the ticket was taken. Not only the newest,
/// because another one can be made while this one is read.
fn may_read_object(
    store: &dyn Store,
    taken_at: Option<Timestamp>,
    name: &str,
) -> Result<bool, Stop> {
    if !name.starts_with("backups/") {
        return Ok(is_carried(name));
    }
    let mut allowed = false;
    store.look(&mut |repos| {
        let rows = repos.backups().backups()?;
        allowed = rows
            .iter()
            .filter(|row| row.state == BackupState::Checked)
            .filter(|row| taken_at.is_some_and(|taken_at| row.started_at >= taken_at))
            .any(|row| name.starts_with(&format!("backups/{}/", row.id)));
        Ok(())
    })?;
    Ok(allowed)
}

/// Asks the other side whether it is there, and answers where this side stands.
pub fn other(
    store: &dyn Store,
    (root, own): (&RootKey, &str),
    asked: &MoveAsksOther,
    now: Timestamp,
) -> Result<MoveOtherAnswer, Stop> {
    let question = Question::read(&asked.question).map_err(|_| ProblemCode::NotFound)?;
    let other = match (question.one.as_str() == own, question.two.as_str() == own) {
        (true, false) => question.two.clone(),
        (false, true) => question.one.clone(),
        (_, _) => return Err(ProblemCode::NotFound.into()),
    };
    if asked.from != other {
        return Err(ProblemCode::NotFound.into());
    }
    let stands = stance_for_other(store, now)?;
    Ok(MoveOtherAnswer {
        proof: prove_other(root, &question, own, stands.as_str()),
        stands,
    })
}

fn stance_for_other(store: &dyn Store, now: Timestamp) -> Result<OldOrNew, DbFault> {
    let mut stands = OldOrNew::Works;
    store.change(&mut |repos| {
        stands = match repos.moves().current()? {
            None => OldOrNew::Works,
            Some(MoveNow::New(_)) => OldOrNew::Arrived,
            // Its hour may be over, but it first asks the other side before it goes on.
            Some(MoveNow::Old(old)) if is_standing_still(&old) => OldOrNew::Shut,
            Some(MoveNow::Old(old)) => {
                let settled = old
                    .settle(now)
                    .map_err(|_| DbFault::Corrupt { column: "state" })?;
                match settled {
                    None => {
                        repos.moves().set_old(None, now)?;
                        OldOrNew::Works
                    }
                    Some(settled) => match settled.state {
                        OldState::Open | OldState::Taken => OldOrNew::Works,
                        OldState::Stopping | OldState::Stopped => OldOrNew::Shut,
                        OldState::Moved => OldOrNew::Moved,
                    },
                }
            }
        };
        Ok(Ending::Keep)
    })?;
    Ok(stands)
}

/// Ends the ticket, until the old instance stops.
pub fn end_in(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let Some(old) = settled_view(repos, ask.now).map_err(Stop::Db)? else {
        return Err(ProblemCode::NotFound.into());
    };
    let next = old.end(ask.now).map_err(no_stop)?;
    repos.moves().set_old(next.as_ref(), ask.now)?;
    note_move(repos, ask.actor, ask.now).map_err(Stop::Db)?;
    Ok(())
}

/// Ends the ticket in its own transaction.
pub fn end_ticket(store: &dyn Store, ask: &Ask<'_>) -> Result<(), Stop> {
    let mut answer = Ok(());
    store
        .change(&mut |repos| {
            answer = end_in(repos, ask);
            Ok(if answer.is_ok() {
                Ending::Keep
            } else {
                Ending::Undo
            })
        })
        .map_err(Stop::Db)?;
    answer
}

/// Tells every owner about a move notice.
pub(crate) fn tell_owners(
    repos: &dyn Repos,
    ask: &Ask<'_>,
    notice: &Notice,
) -> Result<(), DbFault> {
    for owner in crate::team::owners(repos)? {
        tell(&owner, notice.clone(), repos, ask)?;
    }
    Ok(())
}
