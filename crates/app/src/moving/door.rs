//! What the upkeep door of a new side sees and changes, without the network.

use jiff::Timestamp;
use openmind_contract::moving::MoveStanding;
use openmind_core::moving::{MoveFault, NewSide, NewState, No};
use openmind_ports::database::DbFault;
use openmind_ports::repos::{Ending, Store};

use super::old::no_word;

/// What the door shows of a new side.
pub fn standing_of(side: &NewSide) -> MoveStanding {
    MoveStanding {
        from: side.from.clone(),
        state: side.state,
        email_from: side.email_from.clone(),
        is_email_confirmed: side.is_email_confirmed,
        report: side.report.clone(),
        fault: side.fault,
        tries: side.tries,
        files: side.files,
        bytes: side.bytes,
        backup: side.backup.clone(),
        last_seen_at: side.last_seen_at,
    }
}

pub fn current(store: &dyn Store) -> Result<Option<NewSide>, DbFault> {
    let mut found = None;
    store.look(&mut |repos| {
        found = repos.moves().new_side()?;
        Ok(())
    })?;
    Ok(found)
}

/// The first row of a move.
pub fn begin(store: &dyn Store, side: &NewSide, now: Timestamp) -> Result<(), DbFault> {
    store.change(&mut |repos| {
        repos.moves().set_new(side, now)?;
        Ok(Ending::Keep)
    })
}

/// Refused if the move was turned or ended since this one was read.
pub fn save(store: &dyn Store, side: &NewSide, now: Timestamp) -> Result<(), DbFault> {
    store.change(&mut |repos| {
        let stored = repos.moves().new_side()?;
        if !stored.is_some_and(|stored| side.may_follow(&stored)) {
            return Err(DbFault::Unavailable);
        }
        repos.moves().set_new(side, now)?;
        Ok(Ending::Keep)
    })
}

pub fn forget(store: &dyn Store) -> Result<(), DbFault> {
    store.change(&mut |repos| {
        repos.moves().forget_move()?;
        Ok(Ending::Keep)
    })
}

/// Marks that `let_go` is still owed to the old side.
pub fn owing(side: &NewSide, now: Timestamp) -> Result<NewSide, DbFault> {
    side.failed_owing(MoveFault::CalledOff, now)
        .map_err(|_| DbFault::Corrupt { column: "state" })
}

pub fn failed(side: &NewSide, fault: MoveFault, now: Timestamp) -> Result<NewSide, DbFault> {
    side.failed(fault, now)
        .map_err(|_| DbFault::Corrupt { column: "state" })
}

pub fn word_of(no: No) -> &'static str {
    no_word(no)
}

pub fn can_be_forgotten(side: &NewSide) -> bool {
    !side.let_go_owed && matches!(side.state, NewState::Ready | NewState::Rehearsed)
}

/// What calling off does in a state.
#[derive(Debug)]
pub enum CallOff {
    NotThere,
    Failed(NewSide),
    Owing(NewSide),
    Arrived,
}

pub fn call_off(side: &NewSide, now: Timestamp) -> Result<CallOff, DbFault> {
    match side.state {
        NewState::Ready | NewState::Rehearsed => Ok(CallOff::NotThere),
        NewState::Rehearsing => Ok(CallOff::Failed(failed(side, MoveFault::CalledOff, now)?)),
        NewState::Going | NewState::Copying => Ok(CallOff::Owing(owing(side, now)?)),
        NewState::Arrived => Ok(CallOff::Arrived),
    }
}
