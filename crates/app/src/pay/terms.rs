//! What was agreed with people about their pay.

use std::collections::BTreeMap;

use jiff::civil::Date;
use openmind_contract::me::Done;
use openmind_contract::pay::{
    AgreePay, AgreedPay, EndPayTerms, ListPayTerms, PayAgreed, PersonPayTerms, StudioPayTerms,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Scope};
use openmind_core::id::{Id, Person, Studio};
use openmind_core::money::Cents;
use openmind_core::pay::{Agreed, PayTerms, can_begin};
use openmind_core::time_card::after;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::pay::{Done as DoneBy, Of};
use openmind_ports::repos::{DomainEvent, Repos};

use super::{LOOKS_BACK, name, sees_pay};
use super::{check_is_paid_there, check_may_change, currency, decides_pay, is_near, may_change};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, RuledBy, Stop};
use crate::board::zone;
use crate::form::Form;

fn note(
    studio: &Id<Studio>,
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let event = DomainEvent::PayTermsChanged {
        person: person.clone(),
        studio: studio.clone(),
    };
    repos.events().add(&event, ask.actor, ask.now)
}

fn shown(agreed: Agreed, repos: &dyn Repos) -> Result<AgreedPay, DbFault> {
    let service = agreed.service.as_ref();
    let service = service.map(|id| repos.change_sets().name_of(id.as_str()));
    Ok(AgreedPay {
        agreement_id: agreed.id,
        service: service.transpose()?.flatten(),
        service_id: agreed.service,
        terms: agreed.terms,
        from: agreed.from,
        until: agreed.until,
    })
}

impl Query for ListPayTerms {
    type Answer = StudioPayTerms;
    const FACTS: Facts = Facts {
        name: "list_pay_terms",
        path: "/api/v1/pay/terms",
        title: "What was agreed about pay",
        description: "What everyone who works in a studio is paid, for all classes or for one service, by the hour or by the year, and from when until when.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_pay(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<StudioPayTerms, Stop> {
        let studio = &self.studio_id;
        let today = zone(studio, repos)?.day(ask.now);
        let staff = repos.schedule().staff_of(studio)?.into_iter();
        let mut people: BTreeMap<_, Vec<_>> = staff.map(|one| (one.person, vec![])).collect();
        let since = after(today, LOOKS_BACK.saturating_neg());
        for person in repos.pay().who_worked(studio, since)? {
            people.entry(person).or_default();
        }
        for Of { person, what } in repos.pay().agreed(studio, None)? {
            if what.stands() {
                people.entry(person).or_default().push(shown(what, repos)?);
            }
        }
        let mut items = Vec::new();
        for (person, agreed) in people {
            items.push(PersonPayTerms {
                person: name(&person, repos)?,
                may_change: may_change(studio, &person, ask)?,
                person_id: person,
                agreed,
            });
        }
        items.sort_by(|one, other| {
            (&one.person, &one.person_id).cmp(&(&other.person, &other.person_id))
        });
        Ok(StudioPayTerms {
            currency: currency(studio, repos)?,
            today,
            items,
        })
    }
}

/// Terms for the same that begin on the same day are taken back, so a slip can be put right.
fn take_back_same(before: &[Agreed], new: &Agreed, repos: &dyn Repos) -> Result<(), DbFault> {
    for old in before.iter().filter(|old| old.is_same_as(new)) {
        repos.pay().end_agreed(&old.id, after(old.from, -1))?;
    }
    Ok(())
}

impl Command for AgreePay {
    type Done = PayAgreed;
    const FACTS: Facts = Facts {
        name: "agree_pay",
        path: "/api/v1/pay/terms/agree",
        title: "Say what someone is paid",
        description: "Sets what a person is paid from a day on: for each class, for each person in it, by the taught hour, a share of what it brought in, by the hour of the time card, or a yearly salary. It takes the place of what was agreed for the same before.",
        from: CalledFrom::OwnPages,
        // Only a person says what is to be paid.
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            service_id: None,
            terms: PayTerms::Hourly {
                rate: Cents::from(2_200),
            },
            from: Date::constant(2027, 1, 4),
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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PayAgreed, Stop> {
        let (studio, person) = (&self.studio_id, &self.person_id);
        let today = zone(studio, repos)?.day(ask.now);
        check_may_change(studio, person, ask)?;
        check_is_paid_there(studio, person, repos, ask)?;
        let new = Agreed {
            id: ask.new_id()?,
            service: self.service_id.clone(),
            terms: self.terms,
            from: self.from,
            until: None,
        };
        let mut form = Form::default();
        form.check("terms", self.terms.is_sound());
        form.check("from", is_near(self.from, today));
        let service = self.service_id.as_ref();
        let service = service.map(|id| repos.change_sets().name_of(id.as_str()));
        let is_there = service.transpose()?.is_none_or(|name| name.is_some());
        form.check("service_id", is_there && can_begin(&new));
        form.finish()?;
        let before = repos.pay().agreed(studio, Some(person))?.into_iter();
        let before: Vec<_> = before.map(|one| one.what).collect();
        take_back_same(&before, &new, repos)?;
        let agreement_id = new.id.clone();
        let agreed = Of {
            person: person.clone(),
            what: new,
        };
        let by = DoneBy {
            by: ask.person()?,
            at: ask.now,
        };
        repos.pay().agree(studio, &agreed, by)?;
        note(studio, person, repos, ask)?;
        Ok(PayAgreed { agreement_id })
    }
}

impl Command for EndPayTerms {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_pay_terms",
        path: "/api/v1/pay/terms/end",
        title: "End what was agreed about pay",
        description: "Sets the last day of what was agreed with a person. The day before it began takes it back altogether. What was agreed before it does not come back.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::About;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            agreement_id: Id::example(1),
            until: Date::constant(2027, 1, 31),
        }
    }

    fn needs(&self) -> Need {
        decides_pay(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let mut all = repos.pay().agreed(&self.studio_id, None)?.into_iter();
        let found = all.find(|one| one.what.id == self.agreement_id);
        let person = found.map(|found| found.person);
        Ok(About {
            owner: person,
            ..About::at(Scope::Studio(self.studio_id.clone()))
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let studio = &self.studio_id;
        let mut all = repos.pay().agreed(studio, None)?.into_iter();
        let found = all.find(|one| one.what.id == self.agreement_id);
        let Of { person, what } = found.ok_or(ProblemCode::NotFound)?;
        check_may_change(studio, &person, ask)?;
        let mut form = Form::default();
        form.check("until", what.can_end(self.until));
        form.finish()?;
        repos.pay().end_agreed(&what.id, self.until)?;
        note(studio, &person, repos, ask)?;
        Ok(Done {})
    }
}
