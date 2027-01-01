//! What the company sells. One list for all of its merchants, so only who runs the offer of the
//! whole company changes it.

use crate::lines::only_ours;
use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::products::{
    ArchiveProduct, ChangeProduct, CoverageLine, CreateProduct, ForSale, Offer, PriceInfo,
    ProductCopy, ProductCreated, ProductInfo, Products, Seller,
};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{CourseRun, Id, Merchant, Product, Studio, TaxRate as TaxRateKind};
use openmind_core::merchant::MerchantState;
use openmind_core::money::Cents;
use openmind_core::order::{TaxRate, sold_at_desk};
use openmind_core::product::{
    Audience, Buyer, Digital, History, Price, ProductKind, ProductTerms, Validity, is_over,
    price_now,
};
use openmind_core::tax::{self, rate_on};
use openmind_ports::database::DbFault;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::products::{Named, PriceRow, ProductRow, TaxRateRow};
use openmind_ports::repos::{DomainEvent, Repos, Saved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::books::merchant;
use crate::card_accounts::takes_cards;
use crate::form::Form;
use crate::prices::{sets_tax, versions};
use crate::sales::sells_at;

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
        path: "/api/v1/products/office",
        title: "Everything that is sold",
        description: "Visits, packs, memberships, courses, gift cards and things, with what they cover and with their prices now and later. Also those that are not on sale.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        // Who sets the taxes has to see for which seller, and what is sold with them.
        Need::AnyOf(vec![runs_offer(), sets_tax()])
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Products, Stop> {
        let merchants = repos.books().merchants()?;
        let prices = repos.products().prices(ask.now)?;
        let mut items = Vec::new();
        for row in repos.products().all()? {
            items.push(info(row, &merchants, &prices, ask.now)?);
        }
        let sellers = merchants.into_iter().map(|one| Seller {
            merchant_id: one.id,
            name: one.name,
            currency: one.currency.to_string(),
            time_zone: one.zone.name().to_owned(),
        });
        Ok(Products {
            items,
            sellers: sellers.collect(),
        })
    }
}

fn info(
    row: ProductRow,
    merchants: &[MerchantRow],
    prices: &[PriceRow],
    now: Timestamp,
) -> Result<ProductInfo, Stop> {
    Ok(ProductInfo {
        prices: shown(prices, &row.id, now),
        currency: seller(&row, merchants)?.currency.to_string(),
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
    })
}

fn seller<'a>(row: &ProductRow, merchants: &'a [MerchantRow]) -> Result<&'a MerchantRow, Stop> {
    let found = merchants.iter().find(|one| one.id == row.merchant);
    found.ok_or_else(|| {
        DbFault::Corrupt {
            column: "merchant_id",
        }
        .into()
    })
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

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListForSale {
    /// Only what this studio sells. Studios of one company can have different merchants.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
}

impl Query for ListForSale {
    type Answer = ForSale;
    const FACTS: Facts = Facts {
        name: "list_for_sale",
        path: "/api/v1/products",
        title: "What can be bought today",
        description: "What clients can buy now, with today's price for everyone and for someone new. `tax_mode` says whether tax comes on top: `exclusive` adds it to the price, `inclusive` has it in the price.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self::default()
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ForSale, Stop> {
        let mut sellers = repos.books().merchants()?;
        if let Some(studio) = &self.studio_id {
            let rules = repos.places().rules(studio)?.ok_or(ProblemCode::NotFound)?;
            sellers.retain(|one| one.id == rules.merchant);
        }
        let picked = |row: &ProductRow| row.on_sale && row.terms.kind().is_picked();
        sellers.retain(|one| one.state == MerchantState::Live);
        all_offers(&sellers, (picked, ForWhom::Anyone), repos, ask)
    }
}

/// The same, for whoever sells at the desk. Not everything there is for clients to buy alone.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListAtDesk {
    pub studio_id: Id<Studio>,
}

impl Query for ListAtDesk {
    type Answer = ForSale;
    const FACTS: Facts = Facts {
        name: "list_at_desk",
        path: "/api/v1/desk/products",
        title: "What the desk can sell",
        description: "What can be sold at the desk of a studio today, also fees and what clients cannot buy by themselves, with today's price for everyone and for someone new. Without either price, it is only for people with some tag, who pay the price of that.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sells_at(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ForSale, Stop> {
        let rules = repos.places().rules(&self.studio_id)?;
        let rules = rules.ok_or(ProblemCode::NotFound)?;
        let mut sellers = repos.books().merchants()?;
        sellers.retain(|one| one.id == rules.merchant);
        // Before a seller is live, passes can be given already.
        let is_ready =
            |one: &MerchantRow| matches!(one.state, MerchantState::Setup | MerchantState::Live);
        if !sellers.iter().all(is_ready) {
            return Err(ProblemCode::NotLive.into());
        }
        let sold = |row: &ProductRow| sold_at_desk(row.terms.kind()).is_some();
        all_offers(&sellers, (sold, ForWhom::AlsoTagged), repos, ask)
    }
}

/// Whether to list what only people with some tag can have. Its price is not said.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ForWhom {
    Anyone,
    AlsoTagged,
}

/// What these sell today.
fn all_offers(
    sellers: &[MerchantRow],
    (is_shown, whom): (impl Fn(&ProductRow) -> bool, ForWhom),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<ForSale, Stop> {
    let prices = repos.products().prices(ask.now)?;
    let rates = repos.products().tax_rates()?;
    let mut items = Vec::new();
    for row in only_ours(repos.products().all()?, sellers, repos)? {
        let Some(seller) = sellers.iter().find(|one| one.id == row.merchant) else {
            continue;
        };
        if !is_shown(&row) {
            continue;
        }
        if let Some(row) = still_of_use(row, repos, ask.now)? {
            let offer = offer(row, seller, &prices, &rates, ask);
            items.extend(offer.filter(|one| whom == ForWhom::AlsoTagged || is_for_anyone(one)));
        }
    }
    let mut takes = false;
    for seller in sellers {
        takes = takes || takes_cards(&seller.id, repos)?;
    }
    Ok(ForSale {
        items,
        takes_cards: takes,
    })
}

/// Without the lines whose service is gone. `None`: it would let the buyer into nothing.
fn still_of_use(
    mut row: ProductRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<ProductRow>, Stop> {
    if let ProductTerms::Course { run } = &row.terms {
        let open = repos.products().is_there(Named::RunToJoin(run, now))?;
        return Ok(open.then_some(row));
    }
    let mut lines = Vec::with_capacity(row.coverage.len());
    for line in std::mem::take(&mut row.coverage) {
        if repos.products().is_there(Named::Coverage(&line))? {
            lines.push(line);
        }
    }
    row.coverage = lines;
    let kind = row.terms.kind();
    let of_use = !(kind.has_coverage() && row.coverage.is_empty());
    Ok(of_use.then_some(row))
}

/// Whether someone without a tag can buy it now. The buyer of a gift card chooses the amount.
fn is_for_anyone(offer: &Offer) -> bool {
    offer.price.is_some()
        || offer.new_client_price.is_some()
        || offer.terms.kind() == ProductKind::GiftCard
}

/// `None`: it has no price now, for nobody.
fn offer(
    row: ProductRow,
    seller: &MerchantRow,
    prices: &[PriceRow],
    rates: &[TaxRateRow],
    ask: &Ask<'_>,
) -> Option<Offer> {
    let own = prices.iter().filter(|price| price.product == row.id);
    let own: Vec<_> = own.map(|price| price.price.clone()).collect();
    let price = pays(&own, History::Known, ask);
    let new_client = pays(&own, History::New, ask);
    let has_price = own.iter().any(|price| for_whom_it_is(price, &own, ask));
    if !has_price && row.terms.kind() != ProductKind::GiftCard {
        return None;
    }
    let rate = row.tax_rate.as_ref();
    let rate = rate.map_or(TaxRate::NONE, |id| {
        rate_on(&versions(rates, id), seller.zone.day(ask.now))
    });
    Some(Offer {
        product_id: row.id,
        merchant_id: row.merchant,
        currency: seller.currency.to_string(),
        terms: row.terms,
        copy: row.copy,
        coverage: row.coverage,
        price,
        new_client_price: new_client.filter(|_| new_client != price),
        tax_mode: seller.tax_mode,
        tax_rate_millionths: rate.get(),
    })
}

/// Whether the people of a price can have it now, at this price or a lower one.
fn for_whom_it_is(price: &Price, all: &[Price], ask: &Ask<'_>) -> bool {
    let tags = match &price.audience {
        Audience::Tagged(tag) => std::collections::BTreeSet::from([tag.clone()]),
        Audience::Everyone | Audience::NewClients => std::collections::BTreeSet::new(),
    };
    let history = History::New;
    price_now(all, &Buyer { history, tags }, ask.now).is_some()
}

/// What everyone pays for it now.
pub fn price_for_everyone(all: &[PriceRow], product: &Id<Product>, ask: &Ask<'_>) -> Option<Cents> {
    let own = all.iter().filter(|row| row.product == *product);
    let own: Vec<_> = own.map(|row| row.price.clone()).collect();
    pays(&own, History::Known, ask)
}

/// The price for someone without any tag. Prices for a tag are for the people who have it to see.
fn pays(prices: &[Price], history: History, ask: &Ask<'_>) -> Option<Cents> {
    let buyer = Buyer {
        history,
        tags: std::collections::BTreeSet::new(),
    };
    price_now(prices, &buyer, ask.now).map(|price| price.amount)
}

/// Checks everything that a product says and names, and tidies its words. What it named before may
/// be gone by now, and that must not stop a change of something else.
fn checked(
    row: ProductRow,
    before: Option<&ProductRow>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<ProductRow, Stop> {
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    let mut form = Form::default();
    form.languages("copy", &row.copy, &company.default_locale);
    let copy = row.copy.iter();
    let copy = copy.map(|(language, copy)| (language.clone(), read_copy(&mut form, copy)));
    let copy = copy.collect();
    let kind = row.terms.kind();
    form.check("terms", row.terms.is_sound());
    form.check("on_sale", kind.is_picked() || !row.on_sale);
    check_coverage(&mut form, &row, before, repos)?;
    if let Some(level) = &row.level {
        let mut levels = repos.levels().all()?.into_iter();
        let kept = before.is_some_and(|before| before.level == row.level);
        let known = kept || levels.any(|one| one.id == *level);
        form.check("client_level_id", kind == ProductKind::Membership && known);
    }
    if let Some(rate) = &row.tax_rate {
        let kept = before.is_some_and(|before| before.tax_rate == row.tax_rate);
        let fits = kept || can_name(rate, &row, repos, now)?;
        form.check("tax_rate_id", fits);
    }
    form.finish()?;
    Ok(ProductRow { copy, ..row })
}

/// Whether the rate belongs to the same merchant, and holds today or later.
fn can_name(
    rate: &Id<TaxRateKind>,
    row: &ProductRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<bool, Stop> {
    let rates = repos.products().tax_rates()?;
    let today = merchant(repos, Some(&row.merchant))?.zone.day(now);
    let its_own = |one: &TaxRateRow| one.id == *rate && one.merchant == row.merchant;
    Ok(rates.iter().any(its_own) && !tax::is_over(&versions(&rates, rate), today))
}

fn read_copy(form: &mut Form, copy: &ProductCopy) -> ProductCopy {
    ProductCopy {
        name: form.words("copy.name", &copy.name).into(),
        summary: form.words("copy.summary", &copy.summary).into(),
    }
}

/// Whether the course is at a studio of this merchant. Nobody sells the courses of another owner.
fn is_held_by(
    run: &Id<CourseRun>,
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
) -> Result<bool, Stop> {
    let Some(run) = repos.courses().run(run)? else {
        return Ok(false);
    };
    let rules = repos.places().rules(&run.studio)?;
    Ok(rules.is_some_and(|rules| rules.merchant == *merchant))
}

fn check_coverage(
    form: &mut Form,
    row: &ProductRow,
    before: Option<&ProductRow>,
    repos: &dyn Repos,
) -> Result<(), Stop> {
    let lines = row.coverage.len();
    let fits = if row.terms.kind().has_coverage() {
        (1..=MOST_LINES).contains(&lines)
    } else {
        lines == 0
    };
    form.check("coverage", fits);
    let covered = before.map_or(&[][..], |before| &before.coverage);
    let new = row.coverage.iter().filter(|line| !covered.contains(line));
    for line in new.take(MOST_LINES) {
        let known = repos.products().is_there(Named::Coverage(line))?;
        form.check("coverage", known);
    }
    if let ProductTerms::Course { run } = &row.terms {
        let kept = before.is_some_and(|before| before.terms == row.terms);
        let known = kept
            || (repos.products().is_there(Named::CourseRun(run))?
                && is_held_by(run, &row.merchant, repos)?);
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
        name: "10 classes".into(),
        summary: "Good for half a year from your first class.".into(),
    };
    BTreeMap::from([("en".to_owned(), copy)])
}

impl Command for CreateProduct {
    type Done = ProductCreated;
    const FACTS: Facts = Facts {
        name: "create_product",
        path: "/api/v1/products/create",
        title: "Add something to sell",
        description: "Adds a visit, a pack, a membership, a course, a gift card, a thing, a fee or a room by the hour, with its price for everyone. A fee is never on the public list, so it cannot be on sale. Other prices can be added after.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Money;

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
        let row = checked(new, None, repos, ask.now)?;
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

/// Whoever bought it agreed to what it was then. So its terms and its level stay, and it can only
/// cover more. `digital` is no promise, only what the app stores ask about, so a mistake in it can be
/// corrected.
fn keeps_its_word(before: &ProductRow, after: &ProductRow) -> bool {
    let kept = |line: &CoverageLine| after.coverage.iter().any(|wider| line.is_within(wider));
    before.terms == after.terms
        && (before.level.is_none() || before.level == after.level)
        && before.coverage.iter().all(kept)
}

impl Command for ChangeProduct {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_product",
        path: "/api/v1/products/change",
        title: "Change something that is sold",
        description: "Replaces what a product is, says and covers, and whether it is on sale. Its kind stays. Once someone has it, its terms and its level stay too and it can only cover more: make a new product for other terms.",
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
        if before.version != self.version {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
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
        let after = checked(after, Some(&before), repos, ask.now)?;
        if !keeps_its_word(&before, &after) && repos.products().is_sold(&before.id, ask.now)? {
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
        description: "Removes a product from what is sold. Whoever has it keeps it, and a membership goes on. A private service that is paid for with it needs another product first.",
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
        if repos.products().is_asked_for(&id)? {
            return Err(ProblemCode::InUse.into());
        }
        repos.products().archive(&id, ask.now)?;
        note(id, repos, ask)
    }
}
