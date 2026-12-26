//! What is for sale at the desk today, and what a client puts in the basket.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use jiff::Timestamp;
use openmind_contract::sales::StartSale;
use openmind_core::id::{Id, Person, Price as PriceKind, Product};
use openmind_core::order::{Fulfilment, LineAsk, TaxRate, sold_at_desk};
use openmind_core::product::{Audience, Buyer, History, price_now};
use openmind_core::tax::rate_on;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::products::{PriceRow, ProductRow, TaxRateRow};

use crate::action::Stop;
use crate::form::Form;
use crate::prices::versions;

const MOST_LINES: usize = 50;

/// All that is needed to know what something costs.
pub struct Shelf {
    seller: MerchantRow,
    products: Vec<ProductRow>,
    prices: Vec<PriceRow>,
    rates: Vec<TaxRateRow>,
    now: Timestamp,
}

/// One thing with its price, before discount and tax.
pub struct Picked {
    pub product: ProductRow,
    pub price: Id<PriceKind>,
    pub gives: Fulfilment,
    pub for_person: Option<Id<Person>>,
    pub ask: LineAsk,
    is_for_new_clients: bool,
}

/// Some of one thing, for someone.
struct Wish<'a> {
    product: &'a Id<Product>,
    person: Option<&'a Id<Person>>,
    quantity: NonZeroU32,
}

fn buyer(person: Option<&Id<Person>>, repos: &dyn Repos) -> Result<Buyer, DbFault> {
    let Some(person) = person else {
        // Nobody knows whether they are new, so they pay what everyone pays.
        return Ok(Buyer {
            history: History::Known,
            tags: BTreeSet::new(),
        });
    };
    Ok(Buyer {
        history: if repos.orders().is_known(person)? {
            History::Known
        } else {
            History::New
        },
        tags: repos.tags().of(person)?.into_iter().collect(),
    })
}

impl Shelf {
    pub fn open(seller: MerchantRow, repos: &dyn Repos, now: Timestamp) -> Result<Self, DbFault> {
        Ok(Self {
            seller,
            products: repos.products().all()?,
            prices: repos.products().prices(now)?,
            rates: repos.products().tax_rates()?,
            now,
        })
    }

    /// `None`: this merchant does not sell it at the desk, or not to this person.
    fn pick(&self, wish: &Wish<'_>, buyer: &Buyer) -> Option<Picked> {
        let mut products = self.products.iter();
        let product =
            products.find(|one| one.id == *wish.product && one.merchant == self.seller.id)?;
        let (sold, gives) = sold_at_desk(product.terms.kind())?;
        let own = self.prices.iter().filter(|row| row.product == product.id);
        let own: Vec<_> = own.collect();
        let prices: Vec<_> = own.iter().map(|row| row.price.clone()).collect();
        let price = price_now(&prices, buyer, self.now)?;
        let row = own.iter().find(|row| row.price == *price)?;
        let day = self.seller.zone.day(self.now);
        let rate = product.tax_rate.as_ref();
        let tax = rate.map_or(TaxRate::NONE, |id| rate_on(&versions(&self.rates, id), day));
        Some(Picked {
            product: product.clone(),
            price: row.id.clone(),
            gives,
            for_person: wish.person.cloned(),
            ask: LineAsk {
                sold,
                unit: price.amount,
                quantity: wish.quantity,
                tax,
            },
            is_for_new_clients: price.audience == Audience::NewClients,
        })
    }
}

/// What was picked so far, and who had a price for new clients with it.
#[derive(Default)]
struct Basket {
    picked: Vec<Picked>,
    welcomed: BTreeSet<Id<Person>>,
}

impl Basket {
    /// A pass is one line each, so that each can be refunded by itself.
    fn put(&mut self, picked: Picked) {
        if picked.gives == Fulfilment::Nothing {
            self.picked.push(picked);
            return;
        }
        for _ in 0..picked.ask.quantity.get() {
            self.picked.push(Picked {
                product: picked.product.clone(),
                price: picked.price.clone(),
                gives: picked.gives,
                for_person: picked.for_person.clone(),
                ask: LineAsk {
                    quantity: NonZeroU32::MIN,
                    ..picked.ask
                },
                is_for_new_clients: picked.is_for_new_clients,
            });
        }
    }

    /// Says what it gives, or `None` if it cannot be sold. Someone new pays the price for new
    /// clients once, and for the rest what everyone pays.
    fn add(
        &mut self,
        wish: &Wish<'_>,
        goods: &Shelf,
        repos: &dyn Repos,
    ) -> Result<Option<Fulfilment>, DbFault> {
        let mut buyer = buyer(wish.person, repos)?;
        if wish.person.is_some_and(|one| self.welcomed.contains(one)) {
            buyer.history = History::Known;
        }
        let Some(mut first) = goods.pick(wish, &buyer) else {
            return Ok(None);
        };
        let gives = first.gives;
        let others = NonZeroU32::new(wish.quantity.get().saturating_sub(1));
        let others = others.filter(|_| first.is_for_new_clients);
        if first.is_for_new_clients {
            self.welcomed.extend(wish.person.cloned());
            first.ask.quantity = NonZeroU32::MIN;
        }
        self.put(first);
        let Some(quantity) = others else {
            return Ok(Some(gives));
        };
        buyer.history = History::Known;
        let others = goods.pick(&Wish { quantity, ..*wish }, &buyer);
        Ok(others.map(|others| {
            self.put(others);
            gives
        }))
    }
}

pub fn is_here(person: &Id<Person>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let person = repos.directory().get(person)?;
    Ok(person.is_some_and(|one| one.presence == Presence::Active))
}

/// The lines, each with its price. Every line that cannot be sold is a wrong field.
pub fn pick_all(wanted: &StartSale, shelf: &Shelf, repos: &dyn Repos) -> Result<Vec<Picked>, Stop> {
    let mut form = Form::default();
    form.check("lines", (1..=MOST_LINES).contains(&wanted.lines.len()));
    let mut basket = Basket::default();
    for line in wanted.lines.iter().take(MOST_LINES) {
        let person = line.for_person_id.as_ref().or(wanted.buyer_id.as_ref());
        let quantity = NonZeroU32::new(line.quantity).filter(|it| it.get() <= 50);
        form.check("lines.quantity", quantity.is_some());
        let wish = Wish {
            product: &line.product_id,
            person,
            quantity: quantity.unwrap_or(NonZeroU32::MIN),
        };
        let Some(gives) = basket.add(&wish, shelf, repos)? else {
            form.check("lines.product_id", false);
            continue;
        };
        let fits = match (gives, person) {
            (Fulfilment::Nothing, None) => true,
            (Fulfilment::Pass, None) => false,
            (_, Some(person)) => is_here(person, repos)?,
        };
        form.check("lines.for_person_id", fits);
    }
    form.check("lines", basket.picked.len() <= MOST_LINES);
    if let Some(buyer) = &wanted.buyer_id {
        form.check("buyer_id", is_here(buyer, repos)?);
    }
    form.finish()?;
    Ok(basket.picked)
}
