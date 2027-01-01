//! How far a company is with its set-up.

use jiff::Timestamp;
use openmind_core::first_steps::{Holds, Part};
use openmind_core::id::{Id, Person};

use crate::database::DbFault;

pub trait FirstStepRepo {
    fn holds(&self) -> Result<Holds, DbFault>;
    /// The parts that are there, read from the studio itself.
    fn done(&self, now: Timestamp) -> Result<Vec<Part>, DbFault>;
    fn left_out(&self) -> Result<Vec<Part>, DbFault>;
    fn leave_out(&self, part: Part, by: &Id<Person>, now: Timestamp) -> Result<(), DbFault>;
    fn take_up(&self, part: Part) -> Result<(), DbFault>;
}
