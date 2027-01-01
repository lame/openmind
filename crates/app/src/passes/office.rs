//! What staff do with the passes of a client: give one, change it, freeze it and end it.

use std::num::NonZeroI16;

use jiff::civil::Date;
use openmind_contract::me::Done;
use openmind_contract::passes::{
    ChangeVisits, EndPass, FreezePass, GivePass, PassGiven, SetPassEnd, UnfreezePass,
};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::business::Business;
use openmind_core::id::{Id, Merchant, Pass, Person};
use openmind_core::merchant::MerchantState;
use openmind_core::money::Cents;
use openmind_core::pass::{
    PassSource, PassState, Window, can_change_visits, days_after_freeze, first_days,
};
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::passes::{NamedPass, NewPass, UseReason, UseRow};
use openmind_ports::repos::products::ProductRow;
use openmind_ports::repos::{DomainEvent, PassChange, Repos};

use super::right_of;
use super::worth::{bring_up_to_date, earliest_today, state_shown};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::courses::joining::end_with_pass;
use crate::form::Form;
use crate::lines;
use crate::products::product;
use crate::run::require;

/// Then [`check_seller`] asks whether it is a studio of the one who sold the pass.
fn looks_after_passes() -> Need {
    Need::CanSomewhere(Permission::PassesAdjust)
}

/// The company, and each studio that sells for this merchant.
fn places_of(seller: &Id<Merchant>, repos: &dyn Repos) -> Result<Vec<Scope>, DbFault> {
    let mut places = vec![Scope::Company];
    for studio in repos.places().studios()? {
        let rules = repos.places().rules(&studio.id)?;
        if rules.is_some_and(|rules| rules.merchant == *seller) {
            places.push(Scope::Studio(studio.id));
        }
    }
    Ok(places)
}

/// What was sold by this merchant, for the rules of who may do what.
pub fn at_seller(seller: Option<&Id<Merchant>>, repos: &dyn Repos) -> Result<About, Stop> {
    let places = seller.map(|seller| places_of(seller, repos)).transpose()?;
    Ok(About {
        places: places.unwrap_or_default(),
        ..About::default()
    })
}

/// In a franchise, staff of one owner leave the passes that another one sold alone.
///
/// Of something that the old system still keeps, or while everything stands still, nothing is
/// changed.
pub fn check_seller(
    seller: &Id<Merchant>,
    line: Option<Business>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let needs = places_of(seller, repos)?.into_iter();
    let needs = needs.map(|place| Need::Can(Permission::PassesAdjust, place));
    require(ask.actor, &Need::AnyOf(needs.collect()))?;
    let merchants = repos.books().merchants()?;
    let state = merchants.iter().find(|one| one.id == *seller);
    match state.map(|one| one.state_of(line)) {
        Some(MerchantState::Setup | MerchantState::Live) => Ok(()),
        // The old system still says who has what, or everything stands still for now.
        Some(MerchantState::Shadow | MerchantState::Paused) | None => {
            Err(ProblemCode::NotLive.into())
        }
    }
}

/// One that staff can change. A pass of a membership follows the membership.
fn own(id: &Id<Pass>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<NamedPass, Stop> {
    let pass = repos.passes().get(id)?.ok_or(ProblemCode::NotFound)?;
    check_seller(&pass.merchant, None, repos, ask)?;
    if pass.followed {
        return Err(ProblemCode::NotLive.into());
    }
    let mut form = Form::default();
    form.check("pass_id", pass.facts.source != PassSource::Membership);
    form.finish()?;
    if pass.facts.state == PassState::Void {
        return Err(ProblemCode::NotFound.into());
    }
    Ok(pass)
}

fn changed(
    pass: &Id<Pass>,
    what: PassChange,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Done, Stop> {
    let pass = pass.clone();
    let event = DomainEvent::PassChanged { pass, what };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

impl Command for GivePass {
    type Done = PassGiven;
    const FACTS: Facts = Facts {
        name: "give_pass",
        path: "/api/v1/passes/give",
        title: "Give a pass",
        description: "Gives someone a visit or a pack for nothing, also one that is not on sale. It starts today, or with its first use if the product says so.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            product_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        looks_after_passes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let mut all = repos.products().all()?.into_iter();
        let product = all.find(|row| row.id == self.product_id);
        at_seller(product.map(|product| product.merchant).as_ref(), repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PassGiven, Stop> {
        let product = product(&self.product_id, repos)?;
        let line = lines::of_product(&product, &repos.services().kinds()?);
        check_seller(&product.merchant, line, repos, ask)?;
        let person = repos.directory().get(&self.person_id)?;
        let person = person.ok_or(ProblemCode::NotFound)?;
        let mut form = Form::default();
        form.check("person_id", person.presence == Presence::Active);
        let given = right_of(&product.terms);
        form.check("product_id", given.is_some());
        form.finish()?;
        let pass_id = give(person.id, product, repos, ask)?;
        Ok(PassGiven { pass_id })
    }
}

/// A visit or a pack for nothing. Whoever calls it has asked whether it may be given.
pub(crate) fn give(
    person: Id<Person>,
    product: ProductRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Pass>, Stop> {
    let (uses, valid) = right_of(&product.terms).ok_or(ProblemCode::NotFound)?;
    let (from, until) = first_days(valid, earliest_today(repos, ask.now)?);
    let pass = NewPass {
        id: ask.new_id()?,
        person,
        product: product.id,
        merchant: product.merchant,
        source: PassSource::Courtesy,
        source_id: None,
        uses: Some(uses),
        value: Cents::ZERO,
        from,
        until,
    };
    repos.passes().add(&pass, ask.now)?;
    changed(&pass.id, PassChange::Given, repos, ask)?;
    Ok(pass.id)
}

impl Command for ChangeVisits {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_pass_visits",
        path: "/api/v1/passes/visits",
        title: "Add visits to a pass, or take some away",
        description: "Changes how many visits are left. What was paid for the pass is then spread over the new number. Nothing is paid back.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            pass_id: Id::example(1),
            more: NonZeroI16::new(2).unwrap_or(NonZeroI16::MAX),
        }
    }

    fn needs(&self) -> Need {
        looks_after_passes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let pass = repos.passes().get(&self.pass_id)?;
        at_seller(pass.map(|pass| pass.merchant).as_ref(), repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let pass = own(&self.pass_id, repos, ask)?;
        let more = i32::from(self.more.get());
        let mut form = Form::default();
        form.check("more", can_change_visits(pass.facts.left, more));
        form.finish()?;
        let line = UseRow {
            id: ask.new_id()?,
            pass: pass.facts.id,
            booking: None,
            uses: i64::from(more).saturating_neg(),
            value: Cents::ZERO,
            reason: UseReason::Adjustment,
            by: ask.person().ok().cloned(),
        };
        repos.passes().add_use(&line, ask.now)?;
        bring_up_to_date(&line.pass, repos, ask)?;
        changed(&line.pass, PassChange::Visits, repos, ask)
    }
}

impl Command for SetPassEnd {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_pass_end",
        path: "/api/v1/passes/end-day",
        title: "Change the last day of a pass",
        description: "Sets the last day of a pass, today or later. One that ran out can be used again. One that has not started yet starts today. A frozen pass must be unfrozen first.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            pass_id: Id::example(1),
            until: "2027-06-30".into(),
        }
    }

    fn needs(&self) -> Need {
        looks_after_passes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let pass = repos.passes().get(&self.pass_id)?;
        at_seller(pass.map(|pass| pass.merchant).as_ref(), repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let pass = own(&self.pass_id, repos, ask)?;
        let until = Form::default().take("until", &self.until)?;
        set_end(pass, until, repos, ask)
    }
}

/// Whoever calls it has asked whether the pass may be changed.
pub(crate) fn set_end(
    pass: NamedPass,
    until: Date,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Done, Stop> {
    if pass.facts.state == PassState::Paused {
        // Unfreezing moves the last day too, so it would move twice.
        return Err(ProblemCode::PassFrozen.into());
    }
    let today = earliest_today(repos, ask.now)?;
    let from = match pass.facts.window {
        Window::Fixed { from, .. } => from,
        // Its first visit may still be to come, and an earlier one can be booked.
        Window::FromFirstUse { used, .. } => used.map_or(today, |used| used.first.min(today)),
    };
    let mut form = Form::default();
    form.check("until", today.max(from) <= until);
    form.finish()?;
    let id = pass.facts.id;
    repos.passes().set_days(&id, from, until)?;
    bring_up_to_date(&id, repos, ask)?;
    let pass = id;
    let event = DomainEvent::PassExtended { pass, until };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

impl Command for FreezePass {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "freeze_pass",
        path: "/api/v1/passes/freeze",
        title: "Freeze a pass",
        description: "Stops a pass for a while, such as during an illness. Nothing can be booked with it, and it lasts longer by the days it was frozen. What is booked already stays.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            pass_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        looks_after_passes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let pass = repos.passes().get(&self.pass_id)?;
        at_seller(pass.map(|pass| pass.merchant).as_ref(), repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let pass = own(&self.pass_id, repos, ask)?.facts;
        if pass.stopped {
            return Err(ProblemCode::NotOpen.into());
        }
        let today = earliest_today(repos, ask.now)?;
        match state_shown(&pass, today) {
            // Sent twice.
            PassState::Paused => return Ok(Done {}),
            PassState::Active => {}
            PassState::Expired | PassState::Void => return Err(ProblemCode::NotOpen.into()),
        }
        repos.passes().freeze(&pass.id, today)?;
        repos.passes().set_state(&pass.id, PassState::Paused)?;
        changed(&pass.id, PassChange::Frozen, repos, ask)
    }
}

impl Command for UnfreezePass {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "unfreeze_pass",
        path: "/api/v1/passes/unfreeze",
        title: "Unfreeze a pass",
        description: "Lets someone use a frozen pass again. Its last day moves by the days it was frozen.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::ReachesPeople;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            pass_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        looks_after_passes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let pass = repos.passes().get(&self.pass_id)?;
        at_seller(pass.map(|pass| pass.merchant).as_ref(), repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let pass = own(&self.pass_id, repos, ask)?.facts;
        if pass.state != PassState::Paused {
            return Ok(Done {});
        }
        let today = earliest_today(repos, ask.now)?;
        let began = repos.passes().unfreeze(&pass.id, today)?;
        let days = began.and_then(|began| days_after_freeze(pass.window, began, today));
        if let Some((from, until)) = days {
            repos.passes().set_days(&pass.id, from, until)?;
        }
        repos.passes().set_state(&pass.id, PassState::Active)?;
        bring_up_to_date(&pass.id, repos, ask)?;
        changed(&pass.id, PassChange::Unfrozen, repos, ask)
    }
}

impl Command for EndPass {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_pass",
        path: "/api/v1/passes/end",
        title: "Take a pass away",
        description: "Ends a pass for good, without paying anything back. It is refused while a coming booking uses the pass: cancel that first.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditPeople),
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            pass_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        looks_after_passes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let pass = repos.passes().get(&self.pass_id)?;
        at_seller(pass.map(|pass| pass.merchant).as_ref(), repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let pass = own(&self.pass_id, repos, ask)?.facts.id;
        if repos.passes().is_held(&pass, ask.now)? {
            return Err(ProblemCode::InUse.into());
        }
        repos.passes().set_state(&pass, PassState::Void)?;
        end_with_pass(&pass, repos, ask)?;
        bring_up_to_date(&pass, repos, ask)?;
        changed(&pass, PassChange::Ended, repos, ask)
    }
}
