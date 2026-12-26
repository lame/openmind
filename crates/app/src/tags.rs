//! Tags that staff put on people.

use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::tags::{
    ArchiveTag, ChangeTag, CreateTag, TagCreated, TagInfo, TagPerson, Tags, UntagPerson,
};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Id, Tag};
use openmind_ports::repos::tags::TagRow;
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::{Form, is_color};
use crate::people::known;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListTags {}

impl Query for ListTags {
    type Answer = Tags;
    const FACTS: Facts = Facts {
        name: "list_tags",
        path: "/api/v1/tags",
        title: "The tags for people",
        description: "The tags that staff can put on people.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleView)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Tags, Stop> {
        let rows = repos.tags().all()?.into_iter();
        let items = rows.map(|row| TagInfo {
            tag_id: row.id,
            name: row.name,
            color: row.color,
        });
        Ok(Tags {
            items: items.collect(),
        })
    }
}

/// `row` with this name and color, if no other tag has the name.
fn named(row: TagRow, tags: &[TagRow]) -> Result<TagRow, Refusal> {
    let mut form = Form::default();
    let others = tags.iter().filter(|tag| tag.id != row.id);
    let name = form.new_name("name", &row.name, others.map(|tag| tag.name.as_str()));
    form.check("color", is_color(&row.color));
    form.finish()?;
    Ok(TagRow { name, ..row })
}

fn check_exists(tag: &Id<Tag>, tags: &[TagRow]) -> Result<(), ProblemCode> {
    let found = tags.iter().any(|row| row.id == *tag);
    found.then_some(()).ok_or(ProblemCode::NotFound)
}

fn note_change(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::TagsChanged;
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

impl Command for CreateTag {
    type Done = TagCreated;
    const FACTS: Facts = Facts {
        name: "create_tag",
        path: "/api/v1/tags/create",
        title: "Add a tag",
        description: "Adds a tag that staff can put on people.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            name: "Teacher training".to_owned(),
            color: "#336699".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TagCreated, Stop> {
        let new = TagRow {
            id: ask.new_id()?,
            name: self.name.clone(),
            color: self.color.clone(),
        };
        let row = named(new, &repos.tags().all()?)?;
        repos.tags().add(&row)?;
        note_change(repos, ask)?;
        Ok(TagCreated { tag_id: row.id })
    }
}

impl Command for ChangeTag {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_tag",
        path: "/api/v1/tags/change",
        title: "Change a tag",
        description: "Replaces the name and the color of a tag.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            tag_id: Id::example(1),
            name: "Teacher training".to_owned(),
            color: "#336699".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let tags = repos.tags().all()?;
        check_exists(&self.tag_id, &tags)?;
        let row = TagRow {
            id: self.tag_id.clone(),
            name: self.name.clone(),
            color: self.color.clone(),
        };
        repos.tags().change(&named(row, &tags)?)?;
        note_change(repos, ask)
    }
}

impl Command for ArchiveTag {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_tag",
        path: "/api/v1/tags/archive",
        title: "Remove a tag",
        description: "Removes a tag from everyone who has it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            tag_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        check_exists(&self.tag_id, &repos.tags().all()?)?;
        repos.tags().archive(&self.tag_id, ask.now)?;
        note_change(repos, ask)
    }
}

impl Command for TagPerson {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "tag_person",
        path: "/api/v1/people/tags/add",
        title: "Tag a person",
        description: "Puts a tag on someone.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            tag_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let tag = self.tag_id.clone();
        check_exists(&tag, &repos.tags().all()?)?;
        let person = known(&self.person_id, repos)?.id;
        repos.tags().give(&person, &tag, ask.person()?, ask.now)?;
        let event = DomainEvent::PersonTagged { person, tag };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

impl Command for UntagPerson {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "untag_person",
        path: "/api/v1/people/tags/remove",
        title: "Take a tag off a person",
        description: "Takes a tag off someone.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            tag_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let tag = self.tag_id.clone();
        let person = known(&self.person_id, repos)?.id;
        repos.tags().take(&person, &tag)?;
        let event = DomainEvent::PersonUntagged { person, tag };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
