//! Projects: something larger, which takes several tasks.

use openmind_contract::board::{
    ChangeProject, CreateProject, ProjectCreated, ProjectInfo, ProjectPlan,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::board::ProjectState;
use openmind_core::id::{Id, Project, Studio};
use openmind_ports::decide::About;
use openmind_ports::repos::board::ProjectRow;
use openmind_ports::repos::{DomainEvent, Repos};

use super::{check_works_in, fits_person, works, works_in, zone};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::form::Form;
use crate::places::kept;

fn note(project: Id<Project>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::ProjectChanged { project };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

/// The plan as it is kept. `before` is the project as it is now, if there is one.
fn read_plan(
    plan: &ProjectPlan,
    before: Option<&ProjectInfo>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<ProjectPlan, Stop> {
    let mut form = Form::default();
    let rows = repos.board().projects(studio)?;
    let own = before.map(|one| &one.project_id);
    let others = rows
        .iter()
        .filter(|one| Some(&one.project_id) != own && one.plan.state == ProjectState::Open);
    // Two that are over may have the same name, such as those of two years.
    let name = match plan.state {
        ProjectState::Open => form.new_name(
            "plan.name",
            plan.name.as_typed(),
            others.map(|one| one.plan.name.as_typed()),
        ),
        ProjectState::Done | ProjectState::Dropped => {
            form.new_name("plan.name", plan.name.as_typed(), std::iter::empty())
        }
    };
    let was = before.and_then(|one| one.plan.led_by.as_ref());
    let works_here = fits_person(plan.led_by.as_ref(), was, studio, repos)?;
    form.check("plan.led_by", works_here);
    let is_in_order = plan
        .starts_on
        .zip(plan.due_on)
        .is_none_or(|(start, due)| start <= due);
    form.check("plan.due_on", is_in_order);
    form.finish()?;
    Ok(ProjectPlan {
        name: name.into(),
        ..plan.clone()
    })
}

fn plan_example() -> ProjectPlan {
    ProjectPlan {
        name: "Open the second room".into(),
        led_by: None,
        starts_on: None,
        due_on: None,
        state: ProjectState::Open,
    }
}

impl Command for CreateProject {
    type Done = ProjectCreated;
    const FACTS: Facts = Facts {
        name: "create_project",
        path: "/api/v1/projects/create",
        title: "Start a project",
        description: "Starts something larger, to which several tasks belong. Give each task the project to see how far it is.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            plan: plan_example(),
        }
    }

    fn needs(&self) -> Need {
        works_in(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ProjectCreated, Stop> {
        zone(&self.studio_id, repos)?;
        let project = ProjectInfo {
            project_id: ask.new_id()?,
            plan: read_plan(&self.plan, None, &self.studio_id, repos)?,
            // Read from the person when it is shown.
            leader: None,
            tasks: 0,
            tasks_done: 0,
            version: 1,
        };
        let project_id = project.project_id.clone();
        let row = ProjectRow {
            studio: self.studio_id.clone(),
            info: project,
        };
        repos.board().add_project(&row, ask.now)?;
        note(project_id.clone(), repos, ask)?;
        Ok(ProjectCreated { project_id })
    }
}

impl Command for ChangeProject {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_project",
        path: "/api/v1/projects/change",
        title: "Change a project",
        description: "Replaces the name, dates, lead and state of a project. Its tasks stay as they are, also when it is done or dropped.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            project_id: Id::example(1),
            plan: plan_example(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        works()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.board().project(&self.project_id)?;
        Ok(about::in_studio(row.map(|row| row.studio)))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let found = repos.board().project(&self.project_id)?;
        let ProjectRow {
            studio,
            info: before,
        } = found.ok_or(ProblemCode::NotFound)?;
        check_works_in(&studio, ask)?;
        let plan = read_plan(&self.plan, Some(&before), &studio, repos)?;
        let saved = repos
            .board()
            .change_project(&self.project_id, &plan, self.version)?;
        kept(saved)?;
        note(self.project_id.clone(), repos, ask)
    }
}
