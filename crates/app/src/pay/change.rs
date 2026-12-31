//! What a person does to a statement before it is released: adding to it, and holding it back.

use jiff::civil::Date;
use openmind_contract::me::Done;
use openmind_contract::pay::{AddPayExtra, HoldPay, PayExtraAdded, RemovePayExtra};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Scope};
use openmind_core::id::Id;
use openmind_core::money::Cents;
use openmind_core::pay::{Extra, can_be_pay};
use openmind_ports::decide::About;
use openmind_ports::repos::pay::{Done as DoneBy, HoldKey, Of};
use openmind_ports::repos::{DomainEvent, Repos};

use super::{check_is_paid_there, check_may_change, decides_pay, edits_pay, is_near, period};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::board::zone;
use crate::form::Form;

const LONGEST_LABEL: usize = 200;
const LONGEST_REASON: usize = 500;

fn done_by<'a>(ask: &'a Ask<'_>) -> Result<DoneBy<'a>, Stop> {
    Ok(DoneBy {
        by: ask.person()?,
        at: ask.now,
    })
}

impl Command for AddPayExtra {
    type Done = PayExtraAdded;
    const FACTS: Facts = Facts {
        name: "add_pay_extra",
        path: "/api/v1/pay/extras/add",
        title: "Add something to someone's pay",
        description: "Adds an amount to what a person is owed, such as a bonus or something they bought for the studio. Below zero, it is taken off.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            day: Date::constant(2027, 1, 4),
            label: "Candles for the studio".to_owned(),
            amount: Cents::from(1_850),
        }
    }

    fn needs(&self) -> Need {
        decides_pay(&self.studio_id)
    }

    fn about(&self, _repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        Ok(About {
            owner: Some(self.person_id.clone()),
            ..About::at(Scope::Studio(self.studio_id.clone()))
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PayExtraAdded, Stop> {
        let (studio, person) = (&self.studio_id, &self.person_id);
        let today = zone(studio, repos)?.day(ask.now);
        check_may_change(studio, person, ask)?;
        check_is_paid_there(studio, person, repos, ask)?;
        let mut form = Form::default();
        let label = form.text("label", &self.label, LONGEST_LABEL);
        form.must_be_there("label", &label);
        form.check("day", is_near(self.day, today));
        let size = self.amount.max(self.amount.negated());
        form.check("amount", !size.is_zero() && can_be_pay(size));
        form.finish()?;
        let extra = Of {
            person: person.clone(),
            what: Extra {
                id: ask.new_id()?,
                day: self.day,
                label,
                amount: self.amount,
            },
        };
        repos.pay().add_extra(studio, &extra, done_by(ask)?)?;
        let event = DomainEvent::PayExtraChanged {
            person: person.clone(),
            studio: studio.clone(),
            extra: extra.what.id.clone(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(PayExtraAdded {
            pay_extra_id: extra.what.id,
        })
    }
}

impl Command for RemovePayExtra {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_pay_extra",
        path: "/api/v1/pay/extras/remove",
        title: "Take an extra away",
        description: "Takes away what was added to a person's pay. If it was on a statement that was released, the next one takes it back.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            pay_extra_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        decides_pay(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let extra = repos.pay().extra(&self.studio_id, &self.pay_extra_id)?;
        let person = extra.map(|extra| extra.person);
        Ok(About {
            owner: person,
            ..About::at(Scope::Studio(self.studio_id.clone()))
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let (studio, extra) = (&self.studio_id, &self.pay_extra_id);
        let removed = repos.pay().remove_extra(studio, extra, done_by(ask)?)?;
        let Of { person, what } = removed.ok_or(ProblemCode::NotFound)?;
        // Refusing now undoes the change above.
        check_may_change(studio, &person, ask)?;
        // No statement would take an older one back.
        if !is_near(what.day, zone(studio, repos)?.day(ask.now)) {
            return Err(ProblemCode::WrongMoment.into());
        }
        let event = DomainEvent::PayExtraChanged {
            person,
            studio: studio.clone(),
            extra: extra.clone(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

impl Command for HoldPay {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "hold_pay",
        path: "/api/v1/pay/hold",
        title: "Hold a statement back",
        description: "Says that what a person is owed for a pay period has to wait, and why. Without a reason it goes on.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            day: Date::constant(2027, 1, 4),
            because: Some("We are still talking about Tuesday's class.".to_owned()),
        }
    }

    fn needs(&self) -> Need {
        edits_pay(&self.studio_id)
    }

    fn about(&self, _repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        Ok(About {
            owner: Some(self.person_id.clone()),
            ..About::at(Scope::Studio(self.studio_id.clone()))
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let (studio, person) = (&self.studio_id, &self.person_id);
        let days = period(studio, self.day, repos)?;
        check_may_change(studio, person, ask)?;
        check_is_paid_there(studio, person, repos, ask)?;
        let rows = repos.pay().statements(studio, Some(person), days.1)?;
        if rows.iter().any(|row| (row.from, row.until) == days) {
            return Err(ProblemCode::WrongMoment.into());
        }
        let key = HoldKey {
            studio: studio.clone(),
            person: person.clone(),
            from: days.0,
        };
        if let Some(because) = &self.because {
            let mut form = Form::default();
            let because = form.lines("because", because, LONGEST_REASON);
            form.must_be_there("because", &because);
            form.finish()?;
            repos.pay().hold(&key, &because, done_by(ask)?)?;
        } else {
            repos.pay().let_go(&key)?;
        }
        let event = DomainEvent::PayHeld {
            person: key.person,
            studio: key.studio,
            from: key.from,
            is_held: self.because.is_some(),
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
