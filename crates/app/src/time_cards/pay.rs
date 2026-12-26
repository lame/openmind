//! What goes to whoever runs the payroll.

use jiff::civil::Date;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::time_card::{GetPayHours, PayHours, SetPayPeriod};
use openmind_core::access::{ApiScope, Need};
use openmind_core::id::Id;
use openmind_core::time_card::PayPeriod;
use openmind_ports::repos::{DomainEvent, Repos};

use super::{leads, sees_all};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::board::zone;
use crate::form::Form;

impl Command for SetPayPeriod {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_pay_period",
        path: "/api/v1/time-cards/pay-period",
        title: "Say how often the studio pays",
        description: "Sets how many weeks a pay period has, and the Monday that one of them begins on. All others follow from it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            period: PayPeriod {
                first_monday: Date::constant(2027, 1, 4),
                weeks: 2,
            },
        }
    }

    fn needs(&self) -> Need {
        leads(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        zone(&self.studio_id, repos)?;
        let mut form = Form::default();
        form.check("first_monday", self.period.is_sound());
        form.finish()?;
        let cards = repos.time_cards();
        cards.set_pay_period(&self.studio_id, self.period)?;
        let event = DomainEvent::PayPeriodSet {
            studio: self.studio_id.clone(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

impl Query for GetPayHours {
    type Answer = PayHours;
    const FACTS: Facts = Facts {
        name: "get_pay_hours",
        path: "/api/v1/time-cards/pay-hours",
        title: "The hours of a pay period",
        description: "Every line that was written in the pay period of a day, with whether its week is approved. Classes and the front desk are not in it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            day: Date::constant(2027, 1, 4),
        }
    }

    fn needs(&self) -> Need {
        sees_all(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<PayHours, Stop> {
        let cards = repos.time_cards();
        // Nobody said how often the studio pays yet.
        let period = cards
            .pay_period(&self.studio_id)?
            .ok_or(ProblemCode::NotFound)?;
        let (from, until) = period.around(self.day);
        Ok(PayHours {
            from,
            until,
            lines: cards.pay_lines(&self.studio_id, from, until)?,
        })
    }
}
