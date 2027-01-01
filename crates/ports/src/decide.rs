//! Who may do what, asked of the rules. `policy` answers.

use std::fmt;

use openmind_core::access::{Actor, ApiScope, Permission, RoleAt, Scope};
use openmind_core::id::{ApiGrant, Id, Person};
use openmind_core::note::Audience;

/// May this caller do this, to this?
#[derive(Clone, Copy, Debug)]
pub struct Question<'a> {
    pub actor: &'a Actor,
    /// The name of a command or query, such as `refund_order`.
    pub action: &'a str,
    pub about: &'a About,
    /// It came from a page with another address than ours. Someone who signed in on a website
    /// always counts as if it did.
    pub from_elsewhere: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Writing {
    pub author: Option<Id<Person>>,
    pub audience: Audience,
    /// It may be about someone's health.
    pub is_sensitive: bool,
}

/// What an action is about, as far as the rules ask for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    /// Where it belongs. Empty for what belongs to nobody in particular, such as a list. A
    /// permission at one of these places is enough, so what asks at two places is two questions.
    pub places: Vec<Scope>,
    /// Whose it is.
    pub owner: Option<Id<Person>>,
    /// Who may book for the owner, such as a parent.
    pub guardians: Vec<Id<Person>>,
    /// Who pays for it.
    pub payers: Vec<Id<Person>>,
    /// Who would get money or credit by it, and who may book for them.
    pub gains: Vec<Id<Person>>,
    /// Who teaches it.
    pub leads: Vec<Id<Person>>,
    /// For what someone wrote down about a client.
    pub writing: Option<Writing>,
    /// Whose time it takes from now on.
    pub calendar: Option<Id<Person>>,
    /// The permissions it takes, all of them, for an action that takes more for one thing or one
    /// input than for another. `None`: it is not there, and nobody may.
    pub takes: Option<Vec<Permission>>,
    /// The permissions it takes for the whole company, besides.
    pub takes_company: Vec<Permission>,
    /// What an agent needs besides the scope of the action.
    pub scopes: Vec<ApiScope>,
    /// Whoever does it must be able to give this role.
    pub role: Option<RoleAt>,
    /// This one takes a second factor, though others like it do not.
    pub needs_strong: bool,
    /// The agent that proposed it.
    pub proposed_by: Option<Id<ApiGrant>>,
    /// An agent never does this one.
    pub needs_person: bool,
    /// This one reaches people, moves money or changes who may do what, though others like it do not.
    pub is_serious: bool,
}

impl About {
    pub fn at(place: Scope) -> Self {
        Self {
            places: vec![place],
            ..Self::default()
        }
    }

    /// Someone who has to do with it, so they know that it is there.
    pub fn names(&self, person: &Id<Person>) -> bool {
        let named = [&self.guardians, &self.payers];
        self.owner.as_ref() == Some(person)
            || named.iter().any(|all| all.contains(person))
            || self.leads.contains(person) && !self.is_for_managers()
    }

    /// Whoever teaches the client does not learn that it was written.
    fn is_for_managers(&self) -> bool {
        let writing = self.writing.as_ref();
        writing.is_some_and(|writing| writing.audience == Audience::Managers)
    }
}

/// Nobody is asked for a better sign-in, or to wait for someone, and then refused: those answers
/// come only when nothing else stands in the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Yes,
    /// Only on our own pages, whoever asks.
    OnOurPages,
    /// Nobody has signed in.
    SignIn,
    NotAllowed,
    /// Their role would allow it, once this sign-in showed two factors.
    SecondFactor,
    /// They may not even know that it is there.
    NotFound,
    /// The person could do it, but not through an agent.
    PersonOnly,
    /// An agent may propose it.
    PersonAgrees,
    FreshSignIn,
    StrongSignIn,
}

/// The rules could not answer. That is a no. What is wrong is for the log only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken(pub String);

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the rules of who may do what are broken: {}", self.0)
    }
}

impl std::error::Error for Broken {}

pub trait Decider {
    fn decide(&self, question: &Question<'_>) -> Result<Verdict, Broken>;
}
