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
use openmind_core::id::{Id, Merchant, Price as PriceKind};
use openmind_core::money::Cents;
use openmind_core::order::TaxRate;
use openmind_core::product::{Audience, Price, ProductKind};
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
        description: "Adds a price for everyone, for new clients or for people with a tag, from now or from a later moment, and until an end if it has one. A buyer gets the lowest price that is for them. A price without an end takes the place of the one before it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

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

/// Those that a price took the place of. They must not come back when it ends.
fn replaced_by(
    new: &PriceRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Vec<Id<PriceKind>>, Stop> {
    if new.price.until.is_some() || new.price.from > now {
        return Ok(Vec::new());
    }
    let mut rows = repos.products().prices(now)?;
    rows.retain(|old| {
        old.product == new.product
            && old.price.until.is_none()
            && old.price.audience == new.price.audience
            && old.price.from <= new.price.from
    });
    Ok(rows.into_iter().map(|row| row.id).collect())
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
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            price_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut rows = repos.products().prices(ask.now)?.into_iter();
        let row = rows.find(|row| row.id == self.price_id);
        let row = row.ok_or(ProblemCode::NotFound)?;
        for old in replaced_by(&row, repos, ask.now)? {
            repos.products().end_price(&old, ask.now)?;
        }
        let until = row.price.from.max(ask.now);
        repos.products().end_price(&row.id, until)?;
        note(row.product, repos, ask)
    }
}

fn sets_tax() -> Need {
    Need::Can(Permission::MoneyEdit, Scope::Company)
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
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<TaxRates, Stop> {
        let rows = repos.products().tax_rates()?.into_iter();
        let items = rows.map(|row| TaxRateInfo {
            tax_rate_id: row.id,
            merchant_id: row.merchant,
            name: row.name,
            rate_millionths: row.rate.get(),
            from: row.from,
            until: row.until,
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
        description: "Adds a tax rate that products can name. Ask whoever keeps the books which rate is due: this is not tax advice.",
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
        let merchant = merchant(repos, self.merchant_id.as_ref())?.id;
        let mut form = Form::default();
        let name = form.text("name", &self.name, LONGEST_NAME);
        let wrong = [("rate_millionths", FieldCode::WrongForm)];
        let rate = TaxRate::new(self.rate_millionths).map_err(|_| Refusal::fields(&wrong))?;
        form.finish()?;
        let row = TaxRateRow {
            id: ask.new_id()?,
            merchant,
            name,
            rate,
            from: self.from,
            until: None,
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
        description: "Sets the last day of a tax rate. Give the products that name it another rate, or they are sold without tax from the next day on.",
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
        form.check("until", row.from <= self.until);
        // What was sold already was taxed with it.
        let today = seller.zone.day(ask.now);
        form.check(
            "until",
            today.yesterday().is_ok_and(|day| day <= self.until),
        );
        form.finish()?;
        repos.products().end_tax_rate(&row.id, self.until)?;
        note_tax(row.merchant, repos, ask)?;
        Ok(Done {})
    }
}
