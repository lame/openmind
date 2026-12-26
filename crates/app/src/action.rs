//! What an action is.

use std::collections::BTreeMap;
use std::fmt;

use jiff::Timestamp;
use openmind_contract::problem::{FieldCode, FieldProblem, Param, ProblemCode};
use openmind_core::access::{Actor, ApiScope, Need};
use openmind_core::agent::Program;
use openmind_core::card_account::AccountKeys;
use openmind_core::id::{AuthSession, Id, Kind, Person};
use openmind_core::keys::RootKey;
use openmind_core::outside::Identity;
use openmind_core::secret::Secret;
use openmind_ports::ambient::{Entropy, IdSource};
use openmind_ports::database::DbFault;
use openmind_ports::payments::{MethodSeen, PaymentSeen};
use openmind_ports::repos::Repos;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// What the installer gave this instance.
#[derive(Clone, Debug)]
pub struct Secrets {
    pub root: RootKey,
    /// Opens the first set-up. Never used again afterwards.
    pub set_up_code: Option<Secret>,
}

/// What another service said, asked before the change began.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// Who signs in.
    Identity(Identity),
    /// What a program is.
    Program(Program),
    /// These keys open an account that takes cards.
    CardAccount(AccountKeys),
    /// How a payment stands.
    Payment(Box<PaymentSeen>),
    /// Opens a form to save a card in.
    SaveForm(Secret),
    /// The cards that Stripe keeps of the caller.
    Cards(Vec<MethodSeen>),
}

/// Who asks, and when.
#[derive(Clone, Copy)]
pub struct Ask<'a> {
    pub actor: &'a Actor,
    /// The sign-in the request came with. An agent has none.
    pub session: Option<&'a Id<AuthSession>>,
    pub now: Timestamp,
    /// The address the request came to, such as `https://studio.example`.
    pub origin: &'a str,
    pub ids: &'a dyn IdSource,
    pub entropy: &'a dyn Entropy,
    pub secrets: &'a Secrets,
    /// Whether an email service that takes marketing is connected.
    pub sends_marketing: bool,
    /// What another service said, asked before the change began.
    pub outside: Option<&'a Said>,
}

impl Ask<'_> {
    pub fn new_id<K: Kind>(&self) -> Result<Id<K>, DbFault> {
        let id = self.ids.next(K::PREFIX);
        id.parse().map_err(|_| DbFault::Corrupt { column: "id" })
    }

    pub fn random<const N: usize>(&self) -> [u8; N] {
        let mut bytes = [0; N];
        self.entropy.fill(&mut bytes);
        bytes
    }

    /// The person who asks, or for whom an agent asks.
    pub fn person(&self) -> Result<&Id<Person>, Stop> {
        match self.actor {
            Actor::Visitor | Actor::Job(_) => Err(ProblemCode::NeedsSignIn.into()),
            Actor::Person { id, .. } | Actor::Agent { person: id, .. } => Ok(id),
        }
    }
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
    /// One field that cannot be read.
    pub fn wrong(field: &str) -> Self {
        Self::fields(&[(field, FieldCode::WrongForm)])
    }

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
    /// The same, but what was written before it stays, such as a wrong try that must count.
    RefusedAndNoted(Refusal),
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

/// What a command does to the sign-in of the browser or phone that sent it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionChange {
    None,
    /// The browser gets it as a cookie that scripts cannot read.
    Start(Secret),
    End,
}

/// Changes something. The type is what the caller sends.
pub trait Command: Serialize + DeserializeOwned {
    type Done: Serialize;
    const FACTS: Facts;
    const RISK: Risk;
    /// The answer holds a secret, so no copy is kept to answer the same request a second time.
    const SHOWN_ONCE: bool = false;

    /// Shown in the API description, and run by a test.
    fn example() -> Self;
    /// Asked before `run`. There is no default, so a command that forgets it does not compile.
    fn needs(&self) -> Need;
    /// For a command whose risk depends on what it is given.
    fn risk(&self) -> Risk {
        Self::RISK
    }
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Self::Done, Stop>;
    fn session(_done: &Self::Done) -> SessionChange {
        SessionChange::None
    }
}

/// Answers a question, and changes nothing. The type is what the caller sends.
pub trait Query: Serialize + DeserializeOwned {
    type Answer: Serialize;
    const FACTS: Facts;

    fn example() -> Self;
    fn needs(&self) -> Need;
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Self::Answer, Stop>;
}
