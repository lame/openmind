//! The names that the rules use for our things.

use std::str::FromStr;

use cedar_policy::{EntityId, EntityTypeName, EntityUid};
use openmind_core::access::Scope;
use openmind_core::role::Permission;
use openmind_ports::decide::Broken;
use serde::Serialize;

use crate::rules::broken;

/// The company itself, for what belongs to no studio. No studio has an id like it.
const COMPANY: &str = "company";

/// Read once, because reading a name takes longer than most of a decision.
#[derive(Clone, Debug)]
pub struct Names {
    action: EntityTypeName,
    place: EntityTypeName,
    person: EntityTypeName,
    agent: EntityTypeName,
    /// Whoever and whatever has no name of its own in a question.
    pub visitor: EntityUid,
    pub job: EntityUid,
    pub thing: EntityUid,
    pub permissions: Vec<(Permission, String)>,
}

fn named(kind: &EntityTypeName, id: &str) -> EntityUid {
    EntityUid::from_type_name_and_id(kind.clone(), EntityId::new(id))
}

/// The name that also stands in the API, such as `company.edit` or `move_money`.
pub fn text(of: impl Serialize) -> Result<String, Broken> {
    let name = serde_json::to_value(of).map_err(broken)?;
    let name = name
        .as_str()
        .ok_or_else(|| broken("a name that is no text"))?;
    Ok(name.to_owned())
}

impl Names {
    pub fn read() -> Result<Self, Broken> {
        let kind = |name| EntityTypeName::from_str(name).map_err(broken);
        let permissions = Permission::ALL.map(|one| Ok((one, text(one)?)));
        Ok(Self {
            action: kind("Action")?,
            place: kind("Place")?,
            person: kind("Person")?,
            agent: kind("Agent")?,
            visitor: named(&kind("Visitor")?, "visitor"),
            job: named(&kind("Job")?, "job"),
            thing: named(&kind("Thing")?, "thing"),
            permissions: permissions.into_iter().collect::<Result<_, _>>()?,
        })
    }

    pub fn action(&self, name: &str) -> EntityUid {
        named(&self.action, name)
    }

    pub fn person(&self, id: &str) -> EntityUid {
        named(&self.person, id)
    }

    pub fn agent(&self, id: &str) -> EntityUid {
        named(&self.agent, id)
    }

    pub fn place(&self, place: &Scope) -> EntityUid {
        let id = match place {
            Scope::Company => COMPANY,
            Scope::Studio(id) => id.as_str(),
        };
        named(&self.place, id)
    }
}
