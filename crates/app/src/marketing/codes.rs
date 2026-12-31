//! Discount codes in marketing: which plan they belong to, and what they brought in.

use std::collections::BTreeMap;
use std::slice;

use jiff::Timestamp;
use openmind_contract::codes::{
    CodeResult, CodeResults, MarketingCodeInfo, MarketingCodes, SetPlanOfCode,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Scope};
use openmind_core::discount::check_discount;
use openmind_core::id::{Discount, Id};
use openmind_ports::decide::About;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::discounts::DiscountRow;
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{check_plan, makes, own_studios};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, RuledBy, Stop};
use crate::discounts::shown;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMarketingCodes {}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetCodeResults {}

/// A code of someone who sells where the caller does marketing. Any other is not there for them.
pub(super) fn own_code(
    id: &Id<Discount>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<DiscountRow, Stop> {
    let row = repos.discounts().get(id)?.ok_or(ProblemCode::NotFound)?;
    let sellers = repos.codes().sellers(&own_studios(repos, ask)?)?;
    let is_own = sellers.contains(&row.merchant);
    Ok(is_own.then_some(row).ok_or(ProblemCode::NotFound)?)
}

/// Where the one who sells with this code sells. A code that is not there is nowhere.
fn about_code(id: &Id<Discount>, repos: &dyn Repos) -> Result<About, Stop> {
    let Some(row) = repos.discounts().get(id)? else {
        return Ok(About::default());
    };
    let mut places = Vec::new();
    for studio in repos.places().studios()? {
        let sellers = repos.codes().sellers(slice::from_ref(&studio.id))?;
        if sellers.contains(&row.merchant) {
            places.push(Scope::Studio(studio.id));
        }
    }
    Ok(About {
        places,
        ..About::default()
    })
}

fn info(row: DiscountRow, used: u32, seller: &MerchantRow, now: Timestamp) -> MarketingCodeInfo {
    MarketingCodeInfo {
        works: check_discount(&row.facts((used, 0)), now).is_ok(),
        merchant_name: seller.name.clone(),
        currency: seller.currency.to_string(),
        time_zone: seller.zone.name().to_owned(),
        discount_id: row.id,
        code: row.code.as_str().to_owned(),
        off: shown(row.off),
        from: row.from,
        until: row.until,
        plan_id: None,
    }
}

impl Query for ListMarketingCodes {
    type Answer = MarketingCodes;
    const FACTS: Facts = Facts {
        name: "list_marketing_codes",
        path: "/api/v1/marketing/codes",
        title: "Discount codes for marketing",
        description: "The discount codes of the studios where the caller does marketing, whether each works now, and the marketing plan it belongs to.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MarketingCodes, Stop> {
        let own = repos.codes().sellers(&own_studios(repos, ask)?)?;
        let mut sellers = repos.books().merchants()?;
        sellers.retain(|one| own.contains(&one.id));
        let plans: BTreeMap<_, _> = repos.codes().plans()?.into_iter().collect();
        let rows = repos.discounts().all()?.into_iter();
        let items = rows.filter_map(|(row, used)| {
            let seller = sellers.iter().find(|one| one.id == row.merchant)?;
            Some(MarketingCodeInfo {
                plan_id: plans.get(&row.id).cloned(),
                ..info(row, used, seller, ask.now)
            })
        });
        Ok(MarketingCodes {
            items: items.collect(),
        })
    }
}

impl Query for GetCodeResults {
    type Answer = CodeResults;
    const FACTS: Facts = Facts {
        name: "code_results",
        path: "/api/v1/marketing/codes/results",
        title: "What discount codes brought in",
        description: "How many sales and new clients each discount code brought, and the money that came in, in the studios where the caller does marketing.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CodeResults, Stop> {
        let rows = repos.codes().sales(&own_studios(repos, ask)?)?.into_iter();
        let items = rows.map(|sold| CodeResult {
            discount_id: sold.discount,
            sales: sold.sales,
            new_clients: sold.new_clients,
            currency: sold.currency.to_string(),
            income: sold.income,
            given: sold.given,
        });
        Ok(CodeResults {
            items: items.collect(),
        })
    }
}

impl Command for SetPlanOfCode {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_plan_of_code",
        path: "/api/v1/marketing/codes/set-plan",
        title: "Put a discount code in a plan",
        description: "Says which marketing plan a discount code belongs to. Sales with the code then count for that plan, also those of before. What the code does stays the same.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            discount_id: Id::example(1),
            plan_id: Some(Id::example(1)),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        about_code(&self.discount_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let discount = own_code(&self.discount_id, repos, ask)?.id;
        check_plan(self.plan_id.as_ref(), repos)?;
        repos.codes().set_plan(&discount, self.plan_id.as_ref())?;
        let event = DomainEvent::DiscountChanged { discount };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
