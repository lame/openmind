//! Memberships after they began: breaks, leaving, and what is owed. One begins with a sale.

pub mod charge;
pub mod job;
pub mod lists;
pub mod period;

mod earning;
mod freeze;
mod leave;

use openmind_core::business::Business;
use std::fmt;

use openmind_contract::me::Done;
use openmind_contract::memberships::{
    EndMembership, EndMyMembership, FreezeMembership, FreezeMyMembership, KeepMembership,
    KeepMyMembership, LeaveWhen, ResumeBilling, UnfreezeMembership, UnfreezeMyMembership,
    WaivePeriod,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Permission};
use openmind_core::id::{Id, Membership, Merchant, OrderLine, Person};
use openmind_core::membership::{Days, MembershipState};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::memberships::{MembershipRow, PeriodRow, PeriodState};

use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::family::on_behalf_of;
use crate::passes::office::{at_seller, check_seller};
use crate::sales::seller_in;
use freeze::By;

/// All that the work on a membership needs.
#[derive(Clone, Copy)]
pub struct Work<'a> {
    pub seller: &'a MerchantRow,
    pub books: &'a KeepsBooks,
    pub repos: &'a dyn Repos,
    pub ask: &'a Ask<'a>,
}

impl fmt::Debug for Work<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Work")
            .field("seller", &self.seller.id)
            .finish_non_exhaustive()
    }
}

fn staff() -> Need {
    Need::CanSomewhere(Permission::PassesAdjust)
}

/// Whose it is: a member speaks for themselves, for a child, or for who they pay for.
fn check_member(row: &MembershipRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    if *ask.person()? != row.payer {
        on_behalf_of(Some(&row.person), repos, ask)?;
    }
    Ok(())
}

fn about_staff(id: &Id<Membership>, repos: &dyn Repos) -> Result<About, Stop> {
    let row = repos.memberships().get(id)?;
    at_seller(row.map(|row| row.merchant).as_ref(), repos)
}

fn of_membership(id: &Id<Membership>, repos: &dyn Repos) -> Result<About, Stop> {
    let row = repos.memberships().get(id)?;
    let (person, payer) = row.map(|row| (row.person, row.payer)).unzip();
    Ok(About {
        payers: payer.into_iter().collect(),
        ..about::of_owner(person, repos)?
    })
}

/// Does something to a membership of someone who may, while its seller is live.
fn change(
    id: &Id<Membership>,
    by: By,
    repos: &dyn Repos,
    ask: &Ask<'_>,
    change: impl FnOnce(&mut MembershipRow, &Work<'_>) -> Result<(), Stop>,
) -> Result<Done, Stop> {
    let row = repos.memberships().get(id)?;
    let mut row = row.ok_or(ProblemCode::NotFound)?;
    match by {
        By::Staff => check_seller(&row.merchant, Some(Business::Classes), repos, ask)?,
        By::Member => check_member(&row, repos, ask)?,
    }
    let (merchant, live) = seller_in(Business::Classes, &row.merchant, repos)?;
    let work = Work {
        seller: &merchant,
        books: &KeepsBooks::from(&live),
        repos,
        ask,
    };
    change(&mut row, &work)?;
    Ok(Done {})
}

/// Whether they have or pay for one that did not end, or still owe something for one.
pub fn is_member(person: &Id<Person>, repos: &dyn Repos) -> Result<bool, DbFault> {
    for row in repos.memberships().of(person)? {
        if row.state != MembershipState::Ended || !lists::owed(&row, repos)?.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The money of a period went back, and the membership ends with it, if it did not end before.
pub fn end_with_refund(id: &Id<Membership>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let row = repos.memberships().get(id)?;
    let mut row = row.ok_or(ProblemCode::NotFound)?;
    if row.state == MembershipState::Ended {
        return Ok(());
    }
    let (merchant, books) = keeps(&row.merchant, repos)?;
    let work = Work {
        seller: &merchant,
        books: &books,
        repos,
        ask,
    };
    let how = (leave::Held::Refuse, leave::Debts::LetGo);
    leave::end_now(&mut row, None, how, &work)
}

/// Who sold it, also when they are paused.
fn keeps(id: &Id<Merchant>, repos: &dyn Repos) -> Result<(MerchantRow, KeepsBooks), Stop> {
    let mut merchants = repos.books().merchants()?.into_iter();
    let merchant = merchants.find(|one| one.id == *id);
    let merchant = merchant.ok_or(ProblemCode::NotFound)?;
    let books = merchant.keeps_books(Some(Business::Classes));
    Ok((merchant, books.ok_or(ProblemCode::NotLive)?))
}

/// A refund of this period did not arrive, so it is worth again what was taken from it. If the
/// membership ended, there are no days left to earn it by, so it is income now.
pub fn worth_again(
    line: &Id<OrderLine>,
    (unearned, earned): (Cents, Cents),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let period = repos.memberships().period_of(line)?;
    let mut period = period.ok_or(ProblemCode::NotFound)?;
    let row = repos.memberships().get(&period.membership)?;
    let row = row.ok_or(ProblemCode::NotFound)?;
    let sum = |amounts: [Cents; 3]| Cents::sum(amounts).map_err(|_| DbFault::TooLarge);
    period.amount = sum([period.amount, unearned, earned])?;
    period.earned = sum([period.earned, earned, Cents::ZERO])?;
    if row.state != MembershipState::Ended {
        return Ok(repos.memberships().change_period(&period)?);
    }
    let (merchant, books) = keeps(&row.merchant, repos)?;
    let work = Work {
        seller: &merchant,
        books: &books,
        repos,
        ask,
    };
    Ok(earning::earn_rest(&row, period, &work)?)
}

fn unfreeze(row: &mut MembershipRow, work: &Work<'_>) -> Result<(), Stop> {
    if freeze::stop(row, work)? {
        job::bring_to_today(row, work)
    } else {
        Err(ProblemCode::NotOpen.into())
    }
}

/// A period that is owed, by the order for it.
fn owed(wanted: &WaivePeriod, repos: &dyn Repos) -> Result<PeriodRow, Stop> {
    let lines = repos.orders().lines(&wanted.order_id)?;
    // A bill has one line.
    let line = lines.first().ok_or(ProblemCode::NotFound)?;
    let period = repos.memberships().period_of(&line.line.id)?;
    let period = period.ok_or(ProblemCode::NotFound)?;
    match period.state {
        PeriodState::Due | PeriodState::Retrying | PeriodState::Uncollected => Ok(period),
        PeriodState::Paid | PeriodState::Waived => Err(ProblemCode::NotOpen.into()),
    }
}

/// One line for each command on one membership.
macro_rules! commands {
    ($($input:ident, $by:expr, $needs:expr, $risk:expr,
        [$name:literal, $path:literal, $title:literal, $description:literal],
        { $($field:ident: $example:expr),* }, |$self:ident, $row:ident, $work:ident| $run:expr;)+
    ) => {$(
        impl Command for $input {
            type Done = Done;
            const FACTS: Facts = Facts {
                name: $name,
                path: $path,
                title: $title,
                description: $description,
                from: CalledFrom::OwnPages,
                scope: None,
            };
            const RISK: Risk = $risk;
            const RULED_BY: RuledBy = match $by {
                By::Staff => RuledBy::There,
                By::Member => RuledBy::Family,
            };

            fn example() -> Self {
                Self { membership_id: Id::example(1), $($field: $example),* }
            }

            fn needs(&self) -> Need {
                $needs
            }

            fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
                match $by {
                    By::Staff => about_staff(&self.membership_id, repos),
                    By::Member => of_membership(&self.membership_id, repos),
                }
            }

            fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
                let $self = self;
                change(&self.membership_id, $by, repos, ask, |$row, $work| $run)
            }
        }
    )+};
}

const A_DAY: jiff::civil::Date = jiff::civil::date(2027, 1, 5);
const A_LATER_DAY: jiff::civil::Date = jiff::civil::date(2027, 1, 19);

commands! {
    FreezeMembership, By::Staff, staff(), Risk::Money,
        ["freeze_membership", "/api/v1/memberships/freeze", "Freeze a membership",
         "Stops a membership for some days. Its passes cannot be used in that time and nothing is billed. The paid days it takes are given back after it."],
        { from: A_DAY, until: A_LATER_DAY },
        |it, row, work| freeze::plan(row, Days { from: it.from, until: it.until }, By::Staff, work);
    FreezeMyMembership, By::Member, Need::SignedIn, Risk::Money,
        ["freeze_my_membership", "/api/v1/me/memberships/freeze", "Freeze my membership",
         "Stops a membership of the caller for some days, as far as its rules allow."],
        { from: A_DAY, until: A_LATER_DAY },
        |it, row, work| freeze::plan(row, Days { from: it.from, until: it.until }, By::Member, work);
    UnfreezeMembership, By::Staff, staff(), Risk::Money,
        ["unfreeze_membership", "/api/v1/memberships/unfreeze", "End the freeze of a membership",
         "The membership goes on today. A freeze that is only planned is called off."],
        {}, |_it, row, work| unfreeze(row, work);
    UnfreezeMyMembership, By::Member, Need::SignedIn, Risk::Money,
        ["unfreeze_my_membership", "/api/v1/me/memberships/unfreeze", "End the freeze of my membership",
         "A membership of the caller goes on today. A freeze that is only planned is called off."],
        {}, |_it, row, work| unfreeze(row, work);
    EndMembership, By::Staff, staff(), Risk::Money,
        ["end_membership", "/api/v1/memberships/end", "End a membership",
         "Ends a membership as agreed, after the days that are paid for, or today. Nothing is paid back. If it ends today, what is still owed for it is let go."],
        { when: LeaveWhen::AsAgreed },
        |it, row, work| leave::leave(row, it.when, By::Staff, work);
    EndMyMembership, By::Member, Need::SignedIn, Risk::Money,
        ["end_my_membership", "/api/v1/me/memberships/end", "Leave",
         "Ends a membership of the caller after the days that are paid for, and after the months they agreed to stay. While they are past due, they pay first or ask the studio."],
        {}, |_it, row, work| leave::leave(row, LeaveWhen::AsAgreed, By::Member, work);
    KeepMembership, By::Staff, staff(), Risk::Money,
        ["keep_membership", "/api/v1/memberships/keep", "Keep a membership after all",
         "Takes back that a membership ends, before its last day."],
        {}, |_it, row, work| leave::stay(row, work);
    KeepMyMembership, By::Member, Need::SignedIn, Risk::Money,
        ["keep_my_membership", "/api/v1/me/memberships/keep", "Stay after all",
         "Takes back that a membership of the caller ends, before its last day."],
        {}, |_it, row, work| leave::stay(row, work);
    ResumeBilling, By::Staff, staff(), Risk::Money,
        ["resume_billing", "/api/v1/memberships/resume-billing", "Go on billing",
         "Goes on billing a membership after it stood still. The periods that are over are not charged."],
        {}, |_it, row, work| if row.hold.is_some() {
            job::go_on(row, work)
        } else {
            Err(ProblemCode::NotOpen.into())
        };
}

impl Command for WaivePeriod {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "waive_period",
        path: "/api/v1/memberships/waive",
        title: "Let go of what a member owes",
        description: "Nobody has to pay for this period of a membership any more. It is no income. If nothing else is owed for too long, the member can use the membership again.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        staff()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        match owed(self, repos) {
            Ok(period) => about_staff(&period.membership, repos),
            Err(Stop::Db(fault)) => Err(fault.into()),
            Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => Ok(About::default()),
        }
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let period = owed(self, repos)?;
        let id = period.membership.clone();
        change(&id, By::Staff, repos, ask, |row, work| {
            period::waive(row, period, work)
        })
    }
}
