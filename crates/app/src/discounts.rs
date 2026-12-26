//! Codes that make a sale cheaper: making them, and using one.

use std::num::NonZeroU32;

use openmind_contract::discounts::{
    ChangeDiscount, CodeOff, CreateDiscount, DiscountCreated, DiscountInfo, DiscountPlan, Discounts,
};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{ApiScope, Need};
use openmind_core::discount::{DiscountCode, DiscountProblem, check_discount};
use openmind_core::id::{Discount as DiscountKind, Id, Merchant, Person};
use openmind_core::money::Cents;
use openmind_core::order::Discount;
use openmind_core::split::Bps;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::discounts::DiscountRow;
use openmind_ports::repos::{DomainEvent, Repos, Saved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::books::merchant;
use crate::form::Form;
use crate::products::runs_offer;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListDiscounts {}

pub fn shown(off: Discount) -> CodeOff {
    match off {
        Discount::Percent(bps) => CodeOff::Percent { bps: bps.get() },
        Discount::Amount(amount) => CodeOff::Amount { amount },
    }
}

pub fn currency_of(merchants: &[MerchantRow], id: &Id<Merchant>) -> String {
    let found = merchants.iter().find(|one| one.id == *id);
    found.map_or_else(String::new, |one| one.currency.to_string())
}

impl Query for ListDiscounts {
    type Answer = Discounts;
    const FACTS: Facts = Facts {
        name: "list_discounts",
        path: "/api/v1/discounts",
        title: "Discount codes",
        description: "The codes that make a sale cheaper, also those that are over, and how often each was used.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Discounts, Stop> {
        let merchants = repos.books().merchants()?;
        let rows = repos.discounts().all()?.into_iter();
        let items = rows.map(|(row, used)| DiscountInfo {
            currency: currency_of(&merchants, &row.merchant),
            discount_id: row.id,
            merchant_id: row.merchant,
            plan: DiscountPlan {
                code: row.code.as_str().to_owned(),
                off: shown(row.off),
                from: Some(row.from),
                until: row.until,
                most_uses: row.most.map(NonZeroU32::get),
                most_each: row.most_each.map(NonZeroU32::get),
            },
            used,
            version: row.version,
        });
        Ok(Discounts {
            items: items.collect(),
        })
    }
}

/// `None` for what is no discount.
pub fn read_off(off: CodeOff) -> Option<Discount> {
    match off {
        CodeOff::Percent { bps } if bps > 0 => Bps::new(bps).ok().map(Discount::Percent),
        CodeOff::Amount { amount } if amount > Cents::ZERO => Some(Discount::Amount(amount)),
        CodeOff::Percent { .. } | CodeOff::Amount { .. } => None,
    }
}

/// `before` is what the code is now, if there is one.
fn read_plan(
    plan: &DiscountPlan,
    merchant: Id<Merchant>,
    before: Option<&DiscountRow>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<DiscountRow, Stop> {
    let mut form = Form::default();
    let code = form.read::<DiscountCode>("code", &plan.code);
    let off = read_off(plan.off).ok_or_else(|| Refusal::wrong("off"));
    form.check("off", off.is_ok());
    let from = plan.from.unwrap_or(ask.now);
    // One that is planned is called off by an end at its beginning.
    let is_over = |until| until < from || (until == from && before.is_none());
    form.check("until", !plan.until.is_some_and(is_over));
    let limit = |most: Option<u32>| most.and_then(NonZeroU32::new);
    let (most, most_each) = (limit(plan.most_uses), limit(plan.most_each));
    form.check("most_uses", most.is_some() == plan.most_uses.is_some());
    form.check("most_each", most_each.is_some() == plan.most_each.is_some());
    form.finish()?;
    let row = DiscountRow {
        id: before.map_or_else(|| ask.new_id(), |row| Ok(row.id.clone()))?,
        merchant,
        code: code?,
        off: off?,
        from,
        until: plan.until,
        most,
        most_each,
        version: before.map_or(1, |row| row.version),
    };
    let same = repos.discounts().by_code(&row.merchant, &row.code)?;
    if same.is_some_and(|same| same.id != row.id) {
        return Err(Refusal::fields(&[("code", FieldCode::Taken)]).into());
    }
    Ok(row)
}

fn note(discount: Id<DiscountKind>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let event = DomainEvent::DiscountChanged { discount };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

fn plan_example() -> DiscountPlan {
    DiscountPlan {
        code: "SUMMER-10".to_owned(),
        off: CodeOff::Percent { bps: 1_000 },
        from: None,
        until: None,
        most_uses: Some(100),
        most_each: Some(1),
    }
}

impl Command for CreateDiscount {
    type Done = DiscountCreated;
    const FACTS: Facts = Facts {
        name: "create_discount",
        path: "/api/v1/discounts/create",
        title: "Make a discount code",
        description: "Makes a code that takes a percentage or an amount off a sale, on the web and at the desk. It can have a first and a last moment, and a limit for all sales and for each client. A code that takes everything off gives passes away. Of a membership it makes only the first payment cheaper.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            merchant_id: None,
            plan: plan_example(),
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<DiscountCreated, Stop> {
        let seller = merchant(repos, self.merchant_id.as_ref())?;
        let row = read_plan(&self.plan, seller.id, None, repos, ask)?;
        repos.discounts().add(&row)?;
        note(row.id.clone(), repos, ask)?;
        Ok(DiscountCreated {
            discount_id: row.id,
        })
    }
}

impl Command for ChangeDiscount {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_discount",
        path: "/api/v1/discounts/change",
        title: "Change a discount code",
        description: "Changes what a code does or when it works. Sales that were started keep what they had. To end a code, set `until` to now, or to its `from` if it has not begun.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            discount_id: Id::example(1),
            plan: plan_example(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let before = repos.discounts().get(&self.discount_id)?;
        let before = DiscountRow {
            version: self.version,
            ..before.ok_or(ProblemCode::NotFound)?
        };
        let merchant = before.merchant.clone();
        let row = read_plan(&self.plan, merchant, Some(&before), repos, ask)?;
        if repos.discounts().change(&row)? == Saved::SomeoneElseChangedIt {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        note(row.id, repos, ask)?;
        Ok(Done {})
    }
}

/// The code that somebody typed, if it works for them now.
pub fn find(
    typed: &str,
    merchant: &Id<Merchant>,
    buyer: Option<&Id<Person>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<DiscountRow, Stop> {
    let code = typed.parse().map_err(|_| ProblemCode::UnknownDiscount)?;
    let row = repos.discounts().by_code(merchant, &code)?;
    let row = row.ok_or(ProblemCode::UnknownDiscount)?;
    if row.most_each.is_some() && buyer.is_none() {
        // Nobody knows how often they used it.
        return Err(Refusal::fields(&[("buyer_id", FieldCode::Missing)]).into());
    }
    let uses = repos.discounts().uses(&row.id, buyer)?;
    check_discount(&row.facts(uses), ask.now).map_err(|problem| match problem {
        DiscountProblem::NotYet => ProblemCode::UnknownDiscount,
        DiscountProblem::Over | DiscountProblem::UsedUp => ProblemCode::DiscountOver,
        DiscountProblem::UsedByYou => ProblemCode::DiscountUsed,
    })?;
    Ok(row)
}
