//! Versions of what is always replaced as a whole and has no count of its own: a number that is made
//! of what it says. Two people who saw the same can not both change it.

use openmind_contract::problem::ProblemCode;
use openmind_ports::database::DbFault;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::action::Stop;

pub fn version_of(said: &impl Serialize) -> Result<u32, Stop> {
    let text = serde_json::to_vec(said).map_err(|_| DbFault::Corrupt { column: "version" })?;
    let digest: [u8; 32] = Sha256::digest(text).into();
    let [first, second, third, fourth, ..] = digest;
    Ok(u32::from_be_bytes([first, second, third, fourth]))
}

/// Stops what would undo a change that its sender has not seen.
pub fn check_unchanged(now: &impl Serialize, seen: u32) -> Result<(), Stop> {
    if version_of(now)? == seen {
        Ok(())
    } else {
        Err(ProblemCode::ChangedMeanwhile.into())
    }
}
