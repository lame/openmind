//! Prices and tax rates. Both have a first and a last moment and are never edited, so an old order
//! still explains itself.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::products::{
    AddTaxRate, EndPrice, EndTaxRate, PriceSet, SetPrice, TaxRateAdded, TaxRateInfo, TaxRates,
};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Merchant, TaxRate as TaxRateKind};
use openmind_core::money::Cents;
use openmind_core::order::TaxRate;
use openmind_core::product::{Audience, Price, ProductKind, end_price, is_over};
use openmind_core::tax::{self, RateDays};
use openmind_ports::repos::products::{PriceRow, TaxRateRow};
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::books::merchant;
use crate::form::{Form, LONGEST_NAME};
use crate::products::{note, product, runs_offer};

fn read_price(
    asked: &SetPrice,
    form: &mut Form,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Price, Stop> {
    let row = product(&asked.product_id, repos)?;
    form.check("product_id", row.terms.kind() != ProductKind::GiftCard);
    form.check("amount", asked.amount >= Cents::ZERO);
    let from = asked.from.unwrap_or(now);
    // An old order was made at the price of its day.
    form.check("from", from >= now);
    form.check("until", asked.until.is_none_or(|until| from < until));
    if let Audience::Tagged(tag) = &asked.audience {
        let known = repos.tags().all()?.iter().any(|one| one.id == *tag);
        form.check("audience", known);
    }
    Ok(Price {
        amount: asked.amount,
        from,
        until: asked.until,
        audience: asked.audience.clone(),
    })
}

impl Command for SetPrice {
    type Done = PriceSet;
    const FACTS: Facts = Facts {
        name: "set_price",
        path: "/api/v1/prices/set",
        title: "Set a price",
        description: "Adds a price for everyone, for new clients or for people with a tag, from now or from a later moment, and until an end if it has one. A buyer gets the lowest price that is for them. A price without an end takes the place of the one before it. One with an end stands beside it, so it can only make something cheaper for a while.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            product_id: Id::example(1),
            amount: Cents::ZERO,
            from: None,
            until: None,
            audience: Audience::NewClients,
            label: "First week".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PriceSet, Stop> {
        let mut form = Form::default();
        let price = read_price(self, &mut form, repos, ask.now)?;
        let label = form.maybe_text("label", &self.label, LONGEST_NAME);
        form.finish()?;
        let row = PriceRow {
            id: ask.new_id()?,
            product: self.product_id.clone(),
            price,
            label: Some(label).filter(|label| !label.is_empty()),
        };
        repos.products().add_price(&row)?;
        note(row.product, repos, ask)?;
        Ok(PriceSet { price_id: row.id })
    }
}

impl Command for EndPrice {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_price",
        path: "/api/v1/prices/end",
        title: "End a price",
        description: "Ends a price now, or takes back one that has not begun. Without any price for them, people cannot buy the product.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            price_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let all = repos.products().prices(ask.now)?;
        let row = all.iter().find(|row| row.id == self.price_id);
        let product = row.ok_or(ProblemCode::NotFound)?.product.clone();
        let own: Vec<_> = all.iter().filter(|row| row.product == product).collect();
        let prices: Vec<_> = own.iter().map(|row| row.price.clone()).collect();
        let place = own.iter().position(|row| row.id == self.price_id);
        // One that another took the place of is gone already, and that other one goes on.
        let place = place.filter(|place| !is_over(&prices, *place, ask.now));
        let ends = end_price(&prices, place.ok_or(ProblemCode::NotFound)?, ask.now);
        for (place, until) in ends {
            if let Some(row) = own.get(place) {
                repos.products().end_price(&row.id, until)?;
            }
        }
        note(product, repos, ask)
    }
}

pub fn sets_tax() -> Need {
    Need::Can(Permission::MoneyEdit, Scope::Company)
}

/// Every version of the rate that this is one of.
pub fn versions(all: &[TaxRateRow], id: &Id<TaxRateKind>) -> Vec<RateDays> {
    let named = all.iter().find(|row| row.id == *id);
    let same = |row: &&TaxRateRow| {
        named.is_some_and(|one| one.merchant == row.merchant && one.name == row.name)
    };
    all.iter().filter(same).map(|row| row.days).collect()
}

fn note_tax(merchant: Id<Merchant>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let event = DomainEvent::TaxRatesChanged { merchant };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListTaxRates {}

impl Query for ListTaxRates {
    type Answer = TaxRates;
    const FACTS: Facts = Facts {
        name: "list_tax_rates",
        path: "/api/v1/tax-rates",
        title: "Tax rates",
        description: "The tax rates that products can name, also those that are over.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::AnyOf(vec![runs_offer(), sets_tax()])
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<TaxRates, Stop> {
        let rows = repos.products().tax_rates()?.into_iter();
        let items = rows.map(|row| TaxRateInfo {
            tax_rate_id: row.id,
            merchant_id: row.merchant,
            name: row.name,
            rate_millionths: row.days.rate.get(),
            from: row.days.from,
            until: row.days.until,
        });
        Ok(TaxRates {
            items: items.collect(),
        })
    }
}

impl Command for AddTaxRate {
    type Done = TaxRateAdded;
    const FACTS: Facts = Facts {
        name: "add_tax_rate",
        path: "/api/v1/tax-rates/add",
        title: "Add a tax rate",
        description: "Adds a tax rate that products can name. With a name that is there already it plans a change: products that name the old rate follow on that day. Ask whoever keeps the books which rate is due: this is not tax advice.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            merchant_id: None,
            name: "City sales tax".to_owned(),
            rate_millionths: 88_750,
            from: Date::constant(2027, 1, 1),
        }
    }

    fn needs(&self) -> Need {
        sets_tax()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TaxRateAdded, Stop> {
        let seller = merchant(repos, self.merchant_id.as_ref())?;
        let mut form = Form::default();
        let name = form.text("name", &self.name, LONGEST_NAME);
        let wrong = [("rate_millionths", FieldCode::WrongForm)];
        let rate = TaxRate::new(self.rate_millionths).map_err(|_| Refusal::fields(&wrong))?;
        let all = repos.products().tax_rates()?.into_iter();
        let same = all.filter(|row| row.merchant == seller.id && row.name == name);
        let same: Vec<_> = same.map(|row| row.days).collect();
        let today = seller.zone.day(ask.now);
        form.check("from", tax::can_begin(&same, self.from, today));
        form.finish()?;
        let row = TaxRateRow {
            id: ask.new_id()?,
            merchant: seller.id,
            name,
            days: RateDays {
                rate,
                from: self.from,
                until: None,
            },
        };
        repos.products().add_tax_rate(&row)?;
        note_tax(row.merchant, repos, ask)?;
        Ok(TaxRateAdded {
            tax_rate_id: row.id,
        })
    }
}

impl Command for EndTaxRate {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_tax_rate",
        path: "/api/v1/tax-rates/end",
        title: "End a tax rate",
        description: "Sets the last day of a tax rate, today or later. The day before it begins takes back one that has not begun. Give the products that name it another rate, or they are sold without tax from the next day on. For a change of the rate, add a new one with the same name instead.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            tax_rate_id: Id::example(1),
            until: Date::constant(2027, 12, 31),
        }
    }

    fn needs(&self) -> Need {
        sets_tax()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut rows = repos.products().tax_rates()?.into_iter();
        let row = rows.find(|row| row.id == self.tax_rate_id);
        let row = row.ok_or(ProblemCode::NotFound)?;
        let seller = merchant(repos, Some(&row.merchant))?;
        let mut form = Form::default();
        let today = seller.zone.day(ask.now);
        form.check("until", tax::can_end(&row.days, self.until, today));
        form.finish()?;
        repos.products().end_tax_rate(&row.id, self.until)?;
        note_tax(row.merchant, repos, ask)?;
        Ok(Done {})
    }
}
