//! What everyone is owed, for those who look after it.

use jiff::civil::Date;
use openmind_contract::pay::{GetPayStatement, ListPay, PayDetail, PayLeftBehind, PeriodPay};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::id::Id;
use openmind_core::time_card::after;
use openmind_ports::repos::Repos;

use super::work::Work;
use super::{currency, name, period, sees_pay};
use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::board::zone;

impl Query for ListPay {
    type Answer = PeriodPay;
    const FACTS: Facts = Facts {
        name: "list_pay",
        path: "/api/v1/pay",
        title: "What everyone is owed",
        description: "For one pay period of a studio: what each person who works there is owed for classes, approved hours, a salary and extras, what is missing before it can be released, and whether it was paid. Amounts are before taxes. A studio without a pay period has none of this.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            day: None,
        }
    }

    fn needs(&self) -> Need {
        sees_pay(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PeriodPay, Stop> {
        let studio = &self.studio_id;
        let today = zone(studio, repos)?.day(ask.now);
        let days = if let Some(day) = self.day {
            period(studio, day, repos)?
        } else {
            let (from, _) = period(studio, today, repos)?;
            period(studio, after(from, -1), repos)?
        };
        let work = Work::load(studio, None, days, repos, ask)?;
        let (mut items, mut left_behind) = (Vec::new(), Vec::new());
        for person in work.people() {
            items.extend(work.sum(&person, repos, ask)?);
            for (from, until) in work.left_behind(&person)? {
                left_behind.push(PayLeftBehind {
                    person: name(&person, repos)?,
                    person_id: person.clone(),
                    from,
                    until,
                });
            }
        }
        items.sort_by(|one, other| {
            (&one.person, &one.person_id).cmp(&(&other.person, &other.person_id))
        });
        left_behind.sort_by(|one, other| (one.from, &one.person).cmp(&(other.from, &other.person)));
        Ok(PeriodPay {
            from: days.0,
            until: days.1,
            currency: currency(studio, repos)?,
            items,
            left_behind,
        })
    }
}

impl Query for GetPayStatement {
    type Answer = PayDetail;
    const FACTS: Facts = Facts {
        name: "get_pay_statement",
        path: "/api/v1/pay/statement",
        title: "What one person is owed, line by line",
        description: "The statement of one person for a pay period, with how every amount was worked out. Until it is released it follows what happens. After that it never changes: what turns out different later is a line on the next one.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            day: Date::constant(2027, 1, 4),
        }
    }

    fn needs(&self) -> Need {
        sees_pay(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PayDetail, Stop> {
        let (studio, person) = (&self.studio_id, &self.person_id);
        let days = period(studio, self.day, repos)?;
        let work = Work::load(studio, Some(person), days, repos, ask)?;
        let sum = work.sum(person, repos, ask)?.ok_or(ProblemCode::NotFound)?;
        let lines = match &sum.statement_id {
            Some(statement) => repos.pay().lines(statement)?,
            None => work.draft(person)?.lines,
        };
        Ok(PayDetail {
            from: days.0,
            until: days.1,
            currency: currency(studio, repos)?,
            sum,
            lines,
        })
    }
}
