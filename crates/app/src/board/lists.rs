//! The rows of the board and the kinds of task, for the whole company.

use openmind_contract::board::{KindInfo, KindPlan, LaneInfo, LanePlan, SetUpBoard};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Kind};
use openmind_ports::repos::board::BoardLists;
use openmind_ports::repos::{DomainEvent, Repos};

use super::changes::changer;
use super::tasks::MOST_MINUTES;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Stop};
use crate::form::Form;
use crate::places::kept;

const MOST_LANES: usize = 20;
const MOST_KINDS: usize = 50;

/// The id it has, which must be one of those in use, or a new one.
fn id_of<K: Kind>(given: Option<&Id<K>>, known: &[&Id<K>], ask: &Ask<'_>) -> Result<Id<K>, Stop> {
    match given {
        None => Ok(ask.new_id()?),
        Some(id) if known.contains(&id) => Ok(id.clone()),
        // It was put away meanwhile.
        Some(_) => Err(ProblemCode::ChangedMeanwhile.into()),
    }
}

fn is_twice<T: PartialEq>(items: &[T]) -> bool {
    let mut rest = items;
    while let Some((first, others)) = rest.split_first() {
        if others.contains(first) {
            return true;
        }
        rest = others;
    }
    false
}

fn read_lanes(
    lanes: &[LanePlan],
    (form, now): (&mut Form, &BoardLists),
    ask: &Ask<'_>,
) -> Result<Vec<LaneInfo>, Stop> {
    let known: Vec<_> = now.lanes.iter().map(|one| &one.task_lane_id).collect();
    let mut read: Vec<LaneInfo> = Vec::new();
    for lane in lanes {
        let others = read.iter().map(|one| one.name.as_str());
        let name = form.new_name("lanes", &lane.name, others);
        let task_lane_id = id_of(lane.task_lane_id.as_ref(), &known, ask)?;
        read.push(LaneInfo { task_lane_id, name });
    }
    let ids: Vec<_> = read.iter().map(|one| &one.task_lane_id).collect();
    form.check("lanes", read.len() <= MOST_LANES && !is_twice(&ids));
    Ok(read)
}

fn read_kinds(
    kinds: &[KindPlan],
    (form, now): (&mut Form, &BoardLists),
    ask: &Ask<'_>,
) -> Result<Vec<KindInfo>, Stop> {
    let known: Vec<_> = now.kinds.iter().map(|one| &one.task_kind_id).collect();
    let mut read: Vec<KindInfo> = Vec::new();
    for kind in kinds {
        let others = read.iter().map(|one| one.name.as_str());
        let name = form.new_name("kinds", &kind.name, others);
        form.check("kinds", (1..=MOST_MINUTES).contains(&kind.minutes));
        read.push(KindInfo {
            task_kind_id: id_of(kind.task_kind_id.as_ref(), &known, ask)?,
            name,
            minutes: kind.minutes,
        });
    }
    let ids: Vec<_> = read.iter().map(|one| &one.task_kind_id).collect();
    form.check("kinds", read.len() <= MOST_KINDS && !is_twice(&ids));
    Ok(read)
}

impl Command for SetUpBoard {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_up_board",
        path: "/api/v1/board/set-up",
        title: "Choose the lanes and kinds of task",
        description: "Replaces the rows of the board and the kinds of task, for all studios. Send all that should stay, each with its id. One that is left out is put away: open tasks in that row go into none, and open tasks of that kind keep its minutes.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            lanes: vec![LanePlan {
                task_lane_id: None,
                name: "Marketing".to_owned(),
            }],
            kinds: vec![KindPlan {
                task_kind_id: None,
                name: "Newsletter".to_owned(),
                minutes: 90,
            }],
            version: 0,
        }
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::TasksApprove, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let now = repos.board().lists()?;
        let mut form = Form::default();
        let lists = BoardLists {
            lanes: read_lanes(&self.lanes, (&mut form, &now), ask)?,
            kinds: read_kinds(&self.kinds, (&mut form, &now), ask)?,
            version: self.version,
        };
        form.finish()?;
        kept(repos.board().set_lists(&lists, &changer(ask)?, ask.now)?)?;
        let event = DomainEvent::BoardChanged;
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
