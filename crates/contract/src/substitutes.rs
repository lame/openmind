//! Finding someone else to give a class.

use openmind_core::id::{Id, Person, Service, Session, Studio, Substitution};
use openmind_core::substitute::{SubstitutePolicy, SubstituteState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::schedule::When;

/// Asks everyone who can give this class, and is free then, to take it over. Whoever was to give it
/// stays in the schedule until someone does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AskForSubstitute {
    pub studio_id: Id<Studio>,
    pub session_id: Id<Session>,
    /// Everyone who is asked can read it.
    #[serde(default)]
    #[schemars(length(max = 500))]
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SubstituteAsked {
    pub substitution_id: Id<Substitution>,
    /// How many can give it and are free. With nobody, the managers hear of it at once.
    pub asked: u32,
}

/// Says yes or no for the person who asks. The first yes counts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnswerSubstitute {
    pub studio_id: Id<Studio>,
    pub substitution_id: Id<Substitution>,
    pub yes: bool,
    /// As it was read, so nobody says yes to a time they did not see.
    pub version: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SubstituteAnswered {
    /// `found`: it is theirs now. `waiting`: a manager has yet to agree.
    pub state: SubstituteState,
}

/// Agrees to whoever said yes, or goes on looking without them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DecideSubstitute {
    pub studio_id: Id<Studio>,
    pub substitution_id: Id<Substitution>,
    pub accept: bool,
    /// As it was read, so nobody agrees to another person than the one they saw.
    pub version: u32,
}

/// Nobody is looked for any more. Whoever was to give the class gives it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StopSubstitute {
    pub studio_id: Id<Studio>,
    pub substitution_id: Id<Substitution>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListSubstitutions {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Colleague {
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SubstitutionInfo {
    pub substitution_id: Id<Substitution>,
    pub session_id: Id<Session>,
    pub service_id: Id<Service>,
    pub when: When,
    /// Who cannot give it. Missing when nobody was planned.
    pub instructor: Option<Colleague>,
    /// An agent only sees that there is one.
    pub note: String,
    pub state: SubstituteState,
    /// Who said yes, and waits for a manager.
    pub taken_by: Option<Colleague>,
    /// Those who can still say yes. Only for whoever may stop it.
    pub free: Vec<Colleague>,
    /// Those who said no, or whom a manager did not accept. Only for whoever may stop it.
    pub said_no: Vec<Colleague>,
    /// Whether the person who asks can say yes or no.
    pub can_answer: bool,
    /// Whether they can agree to whoever said yes.
    pub can_decide: bool,
    pub can_stop: bool,
    /// To send with an answer.
    pub version: u32,
}

/// The classes that still need someone, the next one first. Whoever runs neither the schedule nor
/// the desk sees only what is theirs to give or to take over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Substitutions {
    pub items: Vec<SubstitutionInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSubstituteRules {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SubstituteRules {
    pub rules: SubstitutePolicy,
    /// To send with the next change. That of the studio.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetSubstituteRules {
    pub studio_id: Id<Studio>,
    pub rules: SubstitutePolicy,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ServiceTeachers {
    pub service_id: Id<Service>,
    pub person_ids: Vec<Id<Person>>,
}

/// Who can give what. A service that is not here can be given by every instructor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Teachers {
    pub items: Vec<ServiceTeachers>,
}

/// Replaces the list. An empty one means every instructor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetServiceTeachers {
    pub service_id: Id<Service>,
    #[schemars(length(max = 200))]
    pub person_ids: Vec<Id<Person>>,
}
