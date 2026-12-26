//! What an action is.

use std::collections::BTreeMap;
use std::fmt;

use jiff::Timestamp;
use openmind_contract::problem::{FieldCode, FieldProblem, Param, ProblemCode};
use openmind_core::access::{Actor, ApiScope, Need};
use openmind_ports::ambient::IdSource;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Who asks, and when.
#[derive(Clone, Copy)]
pub struct Ask<'a> {
    pub actor: &'a Actor,
    pub now: Timestamp,
    pub ids: &'a dyn IdSource,
}

impl fmt::Debug for Ask<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ask")
            .field("actor", self.actor)
            .field("now", &self.now)
            .finish_non_exhaustive()
    }
}

/// The least a command can do to the studio. The real risk may turn out higher.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    /// Changes something only staff can see.
    Draft,
    /// Changes the studio's day, and can be changed back.
    Change,
    /// Sends, publishes or changes something a client counts on.
    ReachesPeople,
    /// Charges, refunds, prices, pay.
    Money,
    /// Roles, connections, exports, deletion.
    Access,
}

/// Which web pages may call it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalledFrom {
    OwnPages,
    /// Also the studio's own website.
    StudioSites,
}

/// What the API description and the agent tools say about an action.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    /// In snake case, and never changed: it is the tool's name.
    pub name: &'static str,
    pub path: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub from: CalledFrom,
    /// What a person must have granted to an agent. `None`: an agent can never do it.
    pub scope: Option<ApiScope>,
}

/// A request that cannot be met, in facts the app can turn into a sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: ProblemCode,
    pub params: BTreeMap<String, Param>,
    pub fields: Vec<FieldProblem>,
}

impl From<ProblemCode> for Refusal {
    fn from(code: ProblemCode) -> Self {
        Self {
            code,
            params: BTreeMap::new(),
            fields: Vec::new(),
        }
    }
}

impl Refusal {
    pub fn fields(wrong: &[(&str, FieldCode)]) -> Self {
        let fields = wrong.iter().map(|(field, code)| FieldProblem {
            field: (*field).to_owned(),
            code: *code,
        });
        Self {
            fields: fields.collect(),
            ..ProblemCode::WrongFields.into()
        }
    }
}

/// Why an action ended without an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    Refused(Refusal),
    Db(DbFault),
}

impl From<DbFault> for Stop {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

impl From<Refusal> for Stop {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<ProblemCode> for Stop {
    fn from(code: ProblemCode) -> Self {
        Self::Refused(code.into())
    }
}

/// Changes something. The type is what the caller sends.
pub trait Command: Serialize + DeserializeOwned {
    type Done: Serialize;
    const FACTS: Facts;
    const RISK: Risk;

    /// Shown in the API description, and run by a test.
    fn example() -> Self;
    /// Asked before `run`. There is no default, so a command that forgets it does not compile.
    fn needs(&self) -> Need;
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Self::Done, Stop>;
}

/// Answers a question, and changes nothing. The type is what the caller sends.
pub trait Query: Serialize + DeserializeOwned {
    type Answer: Serialize;
    const FACTS: Facts;

    fn example() -> Self;
    fn needs(&self) -> Need;
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Self::Answer, Stop>;
}
