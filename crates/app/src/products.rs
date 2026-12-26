//! What the company sells. One list for all of its merchants, so only who runs the offer of the
//! whole company changes it.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::products::{
    ArchiveProduct, ChangeProduct, CoverageLine, CreateProduct, ForSale, Offer, PriceInfo,
    ProductCopy, ProductCreated, ProductInfo, Products,
};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Product};
use openmind_core::money::Cents;
use openmind_core::product::{
    Audience, Buyer, Digital, History, Price, ProductKind, ProductTerms, Validity, is_over,
    price_now,
};
use openmind_ports::repos::products::{Named, PriceRow, ProductRow};
use openmind_ports::repos::{DomainEvent, Repos, Saved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::books::merchant;
use crate::form::{Form, LONGEST_NAME, LONGEST_SUMMARY};

const MOST_LINES: usize = 50;

pub fn runs_offer() -> Need {
    Need::Can(Permission::OfferEdit, Scope::Company)
}

pub fn product(id: &Id<Product>, repos: &dyn Repos) -> Result<ProductRow, Stop> {
    let mut rows = repos.products().all()?.into_iter();
    let found = rows.find(|row| row.id == *id);
    found.ok_or_else(|| ProblemCode::NotFound.into())
}

pub fn note(product: Id<Product>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::ProductChanged { product };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListProducts {}

impl Query for ListProducts {
    type Answer = Products;
    const FACTS: Facts = Facts {
        name: "list_products",
        path: "/api/v1/products",
        title: "Everything that is sold",
        description: "Visits, packs, memberships, courses, gift cards and things, with what they cover and with their prices now and later. Also those that are not on sale.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Products, Stop> {
        let prices = repos.products().prices(ask.now)?;
        let rows = repos.products().all()?.into_iter();
        let items = rows.map(|row| ProductInfo {
            prices: shown(&prices, &row.id, ask.now),
            product_id: row.id,
            merchant_id: row.merchant,
            terms: row.terms,
            copy: row.copy,
            digital: row.digital,
            client_level_id: row.level,
            tax_rate_id: row.tax_rate,
            on_sale: row.on_sale,
            coverage: row.coverage,
            version: row.version,
        });
        Ok(Products {
            items: items.collect(),
        })
    }
}

fn shown(all: &[PriceRow], product: &Id<Product>, now: Timestamp) -> Vec<PriceInfo> {
    let own: Vec<_> = all.iter().filter(|row| row.product == *product).collect();
    let prices: Vec<_> = own.iter().map(|row| row.price.clone()).collect();
    let rows = own.into_iter().enumerate();
    let hold = rows.filter(|(place, _)| !is_over(&prices, *place, now));
    hold.map(|(_, row)| price_info(row)).collect()
}

fn price_info(row: &PriceRow) -> PriceInfo {
    PriceInfo {
        price_id: row.id.clone(),
        amount: row.price.amount,
        from: row.price.from,
        until: row.price.until,
        audience: row.price.audience.clone(),
        label: row.label.clone(),
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListForSale {}

impl Query for ListForSale {
    type Answer = ForSale;
    const FACTS: Facts = Facts {
        name: "list_for_sale",
        path: "/api/v1/for-sale",
        title: "What can be bought today",
        description: "What clients can buy now, with today's price for everyone and for someone new. Prices are before tax, or with it, as the merchant shows them.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ForSale, Stop> {
        let merchants = repos.books().merchants()?;
        let prices = repos.products().prices(ask.now)?;
        let rows = repos.products().all()?.into_iter();
        let items = rows.filter(|row| row.on_sale).filter_map(|row| {
            let own = prices.iter().filter(|price| price.product == row.id);
            let own: Vec<_> = own.map(|price| price.price.clone()).collect();
            let pays = |history| pays(&own, history, ask);
            let (price, new_client) = (pays(History::Known), pays(History::New));
            let chosen_by_buyer = row.terms.kind() == ProductKind::GiftCard;
            if new_client.is_none() && !chosen_by_buyer {
                return None;
            }
            let seller = merchants.iter().find(|one| one.id == row.merchant)?;
            Some(Offer {
                product_id: row.id,
                merchant_id: row.merchant,
                currency: seller.currency.to_string(),
                terms: row.terms,
                copy: row.copy,
                coverage: row.coverage,
                price,
                new_client_price: new_client.filter(|_| new_client != price),
            })
        });
        Ok(ForSale {
            items: items.collect(),
        })
    }
}

/// The price for someone without any tag. Prices for a tag are for the people who have it to see.
fn pays(prices: &[Price], history: History, ask: &Ask<'_>) -> Option<Cents> {
    let buyer = Buyer {
        history,
        tags: std::collections::BTreeSet::new(),
    };
    price_now(prices, &buyer, ask.now).map(|price| price.amount)
}

/// Checks everything that a product says and names, and tidies its words.
fn checked(row: ProductRow, repos: &dyn Repos) -> Result<ProductRow, Stop> {
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    let mut form = Form::default();
    form.languages("copy", &row.copy, &company.default_locale);
    let copy = row.copy.iter();
    let copy = copy.map(|(language, copy)| (language.clone(), read_copy(&mut form, copy)));
    let copy = copy.collect();
    form.check("terms", row.terms.is_sound());
    check_coverage(&mut form, &row, repos)?;
    let member = row.terms.kind() == ProductKind::Membership;
    let mut levels = repos.levels().all()?.into_iter();
    let level = row.level.as_ref();
    let fits = level.is_none_or(|id| member && levels.any(|level| level.id == *id));
    form.check("client_level_id", fits);
    let mut rates = repos.products().tax_rates()?.into_iter();
    let mut its_own = |id: &_| rates.any(|rate| rate.id == *id && rate.merchant == row.merchant);
    let rate = row.tax_rate.as_ref();
    form.check("tax_rate_id", rate.is_none_or(&mut its_own));
    form.finish()?;
    Ok(ProductRow { copy, ..row })
}

fn read_copy(form: &mut Form, copy: &ProductCopy) -> ProductCopy {
    ProductCopy {
        name: form.text("copy.name", &copy.name, LONGEST_NAME),
        summary: form.maybe_text("copy.summary", &copy.summary, LONGEST_SUMMARY),
    }
}

fn check_coverage(form: &mut Form, row: &ProductRow, repos: &dyn Repos) -> Result<(), Stop> {
    let lines = row.coverage.len();
    let fits = if row.terms.kind().has_coverage() {
        (1..=MOST_LINES).contains(&lines)
    } else {
        lines == 0
    };
    form.check("coverage", fits);
    for line in row.coverage.iter().take(MOST_LINES) {
        let known = repos.products().is_there(Named::Coverage(line))?;
        form.check("coverage", known);
    }
    if let ProductTerms::Course { run } = &row.terms {
        let known = repos.products().is_there(Named::CourseRun(run))?;
        form.check("terms", known);
    }
    Ok(())
}

fn example_terms() -> ProductTerms {
    use openmind_core::product::{Lasts, StartsOn};
    use std::num::NonZeroU16;
    ProductTerms::Pack {
        uses: NonZeroU16::MIN.saturating_add(9),
        valid: Validity {
            starts: StartsOn::FirstUse,
            lasts: Lasts::Days(NonZeroU16::MIN.saturating_add(179)),
        },
    }
}

fn example_copy() -> BTreeMap<String, ProductCopy> {
    let copy = ProductCopy {
        name: "10 classes".to_owned(),
        summary: "Good for half a year from your first class.".to_owned(),
    };
    BTreeMap::from([("en".to_owned(), copy)])
}

impl Command for CreateProduct {
    type Done = ProductCreated;
    const FACTS: Facts = Facts {
        name: "create_product",
        path: "/api/v1/products/create",
        title: "Add something to sell",
        description: "Adds a visit, a pack, a membership, a course, a gift card, a thing, a fee or a room by the hour, with its price for everyone. Other prices can be added after.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            merchant_id: None,
            terms: example_terms(),
            copy: example_copy(),
            digital: Digital::None,
            client_level_id: None,
            tax_rate_id: None,
            coverage: vec![CoverageLine::default()],
            price: Cents::new(15_000).ok(),
            on_sale: false,
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ProductCreated, Stop> {
        let new = ProductRow {
            id: ask.new_id()?,
            merchant: merchant(repos, self.merchant_id.as_ref())?.id,
            terms: self.terms.clone(),
            copy: self.copy.clone(),
            digital: self.digital,
            level: self.client_level_id.clone(),
            tax_rate: self.tax_rate_id.clone(),
            on_sale: self.on_sale,
            coverage: self.coverage.clone(),
            version: 1,
        };
        let row = checked(new, repos)?;
        let mut form = Form::default();
        let priced = row.terms.kind() != ProductKind::GiftCard;
        let fits = |price| priced && price >= Cents::ZERO;
        form.check("price", self.price.is_none_or(fits));
        form.finish()?;
        repos.products().add(&row)?;
        if let Some(amount) = self.price {
            repos.products().add_price(&PriceRow {
                id: ask.new_id()?,
                product: row.id.clone(),
                price: Price {
                    amount,
                    from: ask.now,
                    until: None,
                    audience: Audience::Everyone,
                },
                label: None,
            })?;
        }
        note(row.id.clone(), repos, ask)?;
        Ok(ProductCreated { product_id: row.id })
    }
}

/// Whoever bought it agreed to what it was then. So its terms stay, and it can only cover more.
fn keeps_its_word(before: &ProductRow, after: &ProductRow) -> bool {
    let kept = |line| after.coverage.contains(line);
    before.terms == after.terms && before.coverage.iter().all(kept)
}

impl Command for ChangeProduct {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_product",
        path: "/api/v1/products/change",
        title: "Change something that is sold",
        description: "Replaces what a product is, says and covers, and whether it is on sale. Its kind stays. Once someone has it, its terms stay too and it can only cover more: make a new product for other terms.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            product_id: Id::example(1),
            terms: example_terms(),
            copy: example_copy(),
            digital: Digital::None,
            client_level_id: None,
            tax_rate_id: None,
            coverage: vec![CoverageLine::default()],
            on_sale: true,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let before = product(&self.product_id, repos)?;
        let mut form = Form::default();
        form.check("terms", self.terms.kind() == before.terms.kind());
        form.finish()?;
        let after = ProductRow {
            terms: self.terms.clone(),
            copy: self.copy.clone(),
            digital: self.digital,
            level: self.client_level_id.clone(),
            tax_rate: self.tax_rate_id.clone(),
            on_sale: self.on_sale,
            coverage: self.coverage.clone(),
            version: self.version,
            ..before.clone()
        };
        let after = checked(after, repos)?;
        if !keeps_its_word(&before, &after) && repos.products().is_sold(&before.id)? {
            return Err(ProblemCode::InUse.into());
        }
        if repos.products().change(&after)? == Saved::SomeoneElseChangedIt {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        note(after.id, repos, ask)
    }
}

impl Command for ArchiveProduct {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_product",
        path: "/api/v1/products/archive",
        title: "Stop selling something for good",
        description: "Removes a product from what is sold. Whoever has it keeps it, and a membership goes on.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            product_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let id = product(&self.product_id, repos)?.id;
        repos.products().archive(&id, ask.now)?;
        note(id, repos, ask)
    }
}
