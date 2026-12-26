//! What a manager does with the time cards of a team.

use jiff::civil::Date;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::time_card::{ApproveWeek, GiveBackWeek, SetHourLimits};
use openmind_core::access::Need;
use openmind_core::id::Id;
use openmind_core::time_card::{HourLimits, WeekStep, is_week};
use openmind_ports::repos::time_cards::WeekRow;
use openmind_ports::repos::{DomainEvent, Repos};

use super::{LONGEST_NOTE, key, leads, step, week, works_there};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Stop};
use crate::board::zone;
use crate::form::Form;

impl Command for ApproveWeek {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "approve_week",
        path: "/api/v1/time-cards/approve",
        title: "Approve a week",
        description: "Says that a week that was sent is right. Nobody changes it after that, unless it is given back.",
        from: CalledFrom::OwnPages,
        // Only a person says what is to be paid.
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            monday: Date::constant(2027, 1, 4),
            version: 2,
        }
    }

    fn needs(&self) -> Need {
        leads(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let key = key(&self.studio_id, &self.person_id, self.monday)?;
        let row = WeekRow {
            decided_by: Some(ask.person()?.clone()),
            decided_at: Some(ask.now),
            version: self.version,
            ..week(key, repos)?
        };
        step(row, WeekStep::Approve, repos, ask)?;
        Ok(Done {})
    }
}

impl Command for GiveBackWeek {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "give_back_week",
        path: "/api/v1/time-cards/give-back",
        title: "Give a week back",
        description: "Opens a week again that was sent or approved, and says what is wrong with it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            monday: Date::constant(2027, 1, 4),
            because: "Is Tuesday missing?".to_owned(),
            version: 2,
        }
    }

    fn needs(&self) -> Need {
        leads(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let key = key(&self.studio_id, &self.person_id, self.monday)?;
        let mut form = Form::default();
        let because = form.lines("because", &self.because, LONGEST_NOTE);
        form.must_be_there("because", &because);
        form.finish()?;
        let row = WeekRow {
            returned_because: Some(because),
            sent_at: None,
            decided_by: Some(ask.person()?.clone()),
            decided_at: Some(ask.now),
            version: self.version,
            ..week(key, repos)?
        };
        step(row, WeekStep::GiveBack, repos, ask)?;
        Ok(Done {})
    }
}

impl Command for SetHourLimits {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_hour_limits",
        path: "/api/v1/time-cards/limits",
        title: "Say how much someone works",
        description: "Sets how long a normal week of someone is, and the longest one, both with the classes they give. A longer week is not refused, but needs a reason.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            limits: HourLimits {
                usual_minutes: Some(600),
                most_minutes: Some(900),
            },
        }
    }

    fn needs(&self) -> Need {
        leads(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        zone(&self.studio_id, repos)?;
        if !works_there(&self.studio_id, &self.person_id, repos)? {
            return Err(ProblemCode::NotFound.into());
        }
        let mut form = Form::default();
        form.check("usual_minutes", is_week(self.limits.usual_minutes));
        form.check("most_minutes", is_week(self.limits.most_minutes));
        form.check("most_minutes", self.limits.is_in_order());
        form.finish()?;
        let cards = repos.time_cards();
        cards.set_limits(&self.studio_id, &self.person_id, self.limits)?;
        let event = DomainEvent::HourLimitsSet {
            person: self.person_id.clone(),
            studio: self.studio_id.clone(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
