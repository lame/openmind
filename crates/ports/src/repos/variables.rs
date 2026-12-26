//! The variables and secrets that were set here, and the test deployments that ask for theirs.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::variable::{Deployment, Place, Variable};

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariableRow {
    /// Text, because a release from before may not know it.
    pub name: String,
    pub place: Place,
    pub sealed: String,
    pub changed_at: Timestamp,
    /// The name of the person.
    pub changed_by: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeploymentRow {
    pub name: Deployment,
    pub seen_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestKeyRow {
    pub hash: String,
    pub made_at: Timestamp,
}

pub trait VariableRepo {
    fn all(&self) -> Result<Vec<VariableRow>, DbFault>;
    fn set(
        &self,
        variable: Variable,
        place: &Place,
        sealed: &str,
        by: (&Id<Person>, Timestamp),
    ) -> Result<(), DbFault>;
    /// How many there were: 0 or 1.
    fn remove(&self, variable: Variable, place: &Place) -> Result<u64, DbFault>;

    /// The one that asked last comes first.
    fn deployments(&self) -> Result<Vec<DeploymentRow>, DbFault>;
    /// Adds it, or keeps when it asked.
    fn note_deployment(&self, name: &Deployment, seen_at: Option<Timestamp>)
    -> Result<(), DbFault>;
    /// With its own values. How many there were: 0 or 1.
    fn forget_deployment(&self, name: &Deployment) -> Result<u64, DbFault>;

    fn test_key(&self) -> Result<Option<TestKeyRow>, DbFault>;
    /// `None` takes it away.
    fn set_test_key(&self, key: Option<&TestKeyRow>) -> Result<(), DbFault>;
}
