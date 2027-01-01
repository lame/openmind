//! The memberships of a person, and what a studio is still owed.

use openmind_contract::memberships::{
    FreezeInfo, ListClientMemberships, ListMyMemberships, ListOwed, MembershipInfo, Memberships,
    OwedPeriod,
};
use openmind_contract::sales::Orders;
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::{Id, Person};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::memberships::{Bill, MembershipRow, PeriodState};

use super::charge::payer_of;
use super::freeze::open_one;
use crate::about;
use crate::action::{Ask, CalledFrom, Facts, Query, RuledBy, Stop};
use crate::family::on_behalf_of;
use crate::run::require;
use crate::sales::lists::{all, sees_sales};
use crate::saved_cards::{in_use, shown};

/// At most so many orders that are owed, the oldest first.
const MOST_OWED: u32 = 100;

/// What nobody paid for yet.
pub fn owed(row: &MembershipRow, repos: &dyn Repos) -> Result<Vec<OwedPeriod>, DbFault> {
    let mut owed = Vec::new();
    for period in repos.memberships().periods(&row.id)? {
        let is_owed = match period.state {
            PeriodState::Due | PeriodState::Retrying | PeriodState::Uncollected => true,
            PeriodState::Paid | PeriodState::Waived => false,
        };
        let Some(Bill {
            order: order_id, ..
        }) = period.bill.filter(|_| is_owed)
        else {
            continue;
        };
        if let Some(order) = repos.orders().get(&order_id)? {
            let last = repos.card_payments().last_of(&order_id)?;
            owed.push(OwedPeriod {
                order_id,
                from: period.days.from,
                total: order.total,
                currency: order.currency.to_string(),
                next_try_at: (period.state == PeriodState::Retrying)
                    .then_some(period.next_try_at)
                    .flatten(),
                failure: last.and_then(|last| last.failure),
            });
        }
    }
    Ok(owed)
}

/// Prices and debts are only for who may see them.
fn told(
    row: MembershipRow,
    sees_money: bool,
    repos: &dyn Repos,
) -> Result<MembershipInfo, DbFault> {
    let freeze = open_one(&row, repos)?;
    Ok(MembershipInfo {
        card: if sees_money {
            in_use(&payer_of(&row), repos)?.map(shown)
        } else {
            None
        },
        name: repos.products().name(&row.product)?,
        owed: if sees_money {
            owed(&row, repos)?
        } else {
            Vec::new()
        },
        freeze: freeze.map(|freeze| FreezeInfo {
            from: freeze.days.from,
            until: freeze.days.until,
        }),
        membership_id: row.id,
        person_id: row.person,
        payer_id: row.payer,
        product_id: row.product,
        state: row.state,
        price: sees_money.then_some(row.agreement.price),
        every: row.agreement.terms.every,
        freeze_policy: row.agreement.terms.freeze,
        started_on: row.started_on,
        next_bill_on: row.next_bill_on,
        committed_until: row.committed_until,
        end_on: row.end_on,
        is_on_hold: row.hold.is_some(),
    })
}

fn all_of(
    person: &Id<Person>,
    sees_money: impl Fn(&MembershipRow) -> bool,
    repos: &dyn Repos,
) -> Result<Memberships, Stop> {
    let rows = repos.memberships().of(person)?.into_iter();
    let items = rows.map(|row| {
        let sees_money = sees_money(&row);
        told(row, sees_money, repos)
    });
    Ok(Memberships {
        items: items.collect::<Result<_, _>>()?,
    })
}

impl Query for ListClientMemberships {
    type Answer = Memberships;
    const FACTS: Facts = Facts {
        name: "list_client_memberships",
        path: "/api/v1/people/memberships",
        title: "The memberships of a client",
        description: "What a person is a member of or pays for, the newest first. What it costs and what is owed is only there for staff who see the sales of its studio.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleView)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Memberships, Stop> {
        let sees = |row: &MembershipRow| require(ask.actor, &sees_sales(&row.studio)).is_ok();
        all_of(&self.person_id, sees, repos)
    }
}

impl Query for ListMyMemberships {
    type Answer = Memberships;
    const FACTS: Facts = Facts {
        name: "list_my_memberships",
        path: "/api/v1/me/memberships",
        title: "My memberships",
        description: "What the person who asks is a member of or pays for, or someone they look after. Only who pays sees what it costs.",
        from: CalledFrom::StudioSites,
        // No consent text of a program names what someone pays.
        scope: None,
    };

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self::default()
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Memberships, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        let me = ask.person()?;
        let mut all = all_of(
            &person,
            |row| row.payer == person || row.payer == *me,
            repos,
        )?;
        if ask.is_from_elsewhere() {
            // Any script of that page could read it.
            all.items.iter_mut().for_each(|one| one.card = None);
        }
        Ok(all)
    }
}

impl Query for ListOwed {
    type Answer = Orders;
    const FACTS: Facts = Facts {
        name: "list_owed",
        path: "/api/v1/desk/owed",
        title: "Open bills",
        description: "The bills of a studio for memberships, private sessions, classes and fees that nobody has paid yet, the oldest first, 100 at a time. Give the highest number of a page as `above` to see the next one. Each can be paid at the desk.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            above: None,
        }
    }

    fn needs(&self) -> Need {
        sees_sales(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Orders, Stop> {
        all(
            repos
                .orders()
                .owed_to(&self.studio_id, self.above, MOST_OWED)?,
            repos,
            ask.now,
        )
    }
}
