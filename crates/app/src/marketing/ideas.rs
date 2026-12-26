//! Ideas, noted down before they are posts.

use openmind_contract::marketing::{
    ArchiveIdea, ChangeIdea, CreateIdea, IdeaCreated, IdeaInfo, Ideas,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::id::{Id, Idea};
use openmind_ports::repos::marketing::IdeaRow;
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{check_plan, kept, makes};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::{Form, LONGEST_NAME};

const LONGEST_NOTE: usize = 5_000;

fn note(idea: Id<Idea>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::IdeaChanged { idea };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListIdeas {}

impl Query for ListIdeas {
    type Answer = Ideas;
    const FACTS: Facts = Facts {
        name: "list_ideas",
        path: "/api/v1/marketing/ideas",
        title: "Ideas",
        description: "The ideas for posts, the newest first, each with the number of posts made from it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Ideas, Stop> {
        let rows = repos.marketing().ideas()?.into_iter();
        let items = rows.map(|(row, posts)| IdeaInfo {
            idea_id: row.id,
            title: row.title,
            note: row.note,
            plan_id: row.plan,
            author_id: row.author,
            posts,
            version: row.version,
        });
        Ok(Ideas {
            items: items.collect(),
        })
    }
}

pub(super) fn idea(id: &Id<Idea>, repos: &dyn Repos) -> Result<IdeaRow, Stop> {
    let mut rows = repos.marketing().ideas()?.into_iter();
    let found = rows.find(|(row, _)| row.id == *id).map(|(row, _)| row);
    Ok(found.ok_or(ProblemCode::NotFound)?)
}

fn checked(title: &str, note: &str) -> Result<(String, String), Refusal> {
    let mut form = Form::default();
    let title = form.text("title", title, LONGEST_NAME);
    let note = form.lines("note", note, LONGEST_NOTE);
    form.finish()?;
    Ok((title, note))
}

impl Command for CreateIdea {
    type Done = IdeaCreated;
    const FACTS: Facts = Facts {
        name: "create_idea",
        path: "/api/v1/marketing/ideas/create",
        title: "Note an idea",
        description: "Notes an idea for a post.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            title: "Show the new props".to_owned(),
            note: "A short clip of the shelf before class.".to_owned(),
            plan_id: None,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<IdeaCreated, Stop> {
        let (title, text) = checked(&self.title, &self.note)?;
        check_plan(self.plan_id.as_ref(), repos)?;
        let row = IdeaRow {
            id: ask.new_id()?,
            title,
            note: text,
            plan: self.plan_id.clone(),
            author: ask.person()?.clone(),
            version: 1,
        };
        repos.marketing().add_idea(&row, ask.now)?;
        note(row.id.clone(), repos, ask)?;
        Ok(IdeaCreated { idea_id: row.id })
    }
}

impl Command for ChangeIdea {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_idea",
        path: "/api/v1/marketing/ideas/change",
        title: "Change an idea",
        description: "Replaces the title, note and plan of an idea.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            idea_id: Id::example(1),
            title: "Show the new props".to_owned(),
            note: String::new(),
            plan_id: None,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = idea(&self.idea_id, repos)?;
        let (title, text) = checked(&self.title, &self.note)?;
        if self.plan_id != row.plan {
            check_plan(self.plan_id.as_ref(), repos)?;
        }
        let row = IdeaRow {
            title,
            note: text,
            plan: self.plan_id.clone(),
            version: self.version,
            ..row
        };
        kept(repos.marketing().change_idea(&row)?)?;
        note(row.id, repos, ask)
    }
}

impl Command for ArchiveIdea {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_idea",
        path: "/api/v1/marketing/ideas/archive",
        title: "Put an idea away",
        description: "Takes an idea off the list. Posts made from it stay.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            idea_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = idea(&self.idea_id, repos)?;
        repos.marketing().archive_idea(&row.id, ask.now)?;
        note(row.id, repos, ask)
    }
}
