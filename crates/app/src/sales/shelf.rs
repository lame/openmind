//! What is for sale at the desk today, and what a client puts in the basket.

use std::collections::BTreeSet;
use std::num::{NonZeroU16, NonZeroU32};

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::products::CoverageLine;
use openmind_contract::sales::StartSale;
use openmind_core::books::SoldAs;
use openmind_core::id::{Id, Person, Price as PriceKind, Product};
use openmind_core::money::Cents;
use openmind_core::order::{Fulfilment, LineAsk, TaxRate, sold_at_desk};
use openmind_core::pass::Promised;
use openmind_core::product::{
    Audience, Buyer, History, ProductKind, ProductTerms, SessionToCover, price_now,
};
use openmind_core::tax::rate_on;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::orders::OrderLineRow;
use openmind_ports::repos::products::{PriceRow, ProductRow, TaxRateRow};

use super::MOST_LINES;
use crate::action::{Ask, Stop};
use crate::courses::joining::{check_all, run_of};
use crate::form::Form;
use crate::lines::only_ours;
use crate::memberships::period::first_passes;
use crate::passes::right_of;
use crate::passes::worth::earliest_today;
use crate::prices::versions;

/// All that is needed to know what something costs.
#[derive(Debug)]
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
    /// `None` for what is not in the list of prices, such as signing up.
    pub price: Option<Id<PriceKind>>,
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
    /// Of a gift card.
    amount: Option<Cents>,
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
        let products = repos.products().all()?;
        let sellers = std::slice::from_ref(&seller);
        let products = only_ours(products, sellers, repos)?;
        Ok(Self {
            seller,
            products,
            prices: repos.products().prices(now)?,
            rates: repos.products().tax_rates()?,
            now,
        })
    }

    /// What this person can buy that pays for such a session, by its pass.
    pub fn passes_for(
        &self,
        (session, uses): (&SessionToCover, NonZeroU16),
        person: &Id<Person>,
        repos: &dyn Repos,
    ) -> Result<Vec<Id<Product>>, DbFault> {
        let buyer = buyer(Some(person), repos)?;
        let today = earliest_today(repos, self.now)?;
        let mut had = BTreeSet::new();
        for product in &self.products {
            if matches!(product.terms, ProductTerms::Membership(_))
                && repos.memberships().has(person, &product.id)?
            {
                had.insert(product.id.clone());
            }
        }
        let is_one = |product: &&ProductRow| {
            let wish = Wish {
                product: &product.id,
                person: Some(person),
                quantity: NonZeroU32::MIN,
                amount: None,
            };
            let picked = self.pick(&wish, &buyer);
            let gives = picked.map(|picked| picked.gives);
            product.on_sale
                && matches!(gives, Some(Fulfilment::Pass | Fulfilment::Membership))
                && !had.contains(&product.id)
                && self.pays_for(product, session, uses, today)
        };
        let products = self.products.iter().filter(is_one);
        Ok(products.map(|product| product.id.clone()).collect())
    }

    /// By the days and visits that its pass would have if it were bought now.
    fn pays_for(
        &self,
        product: &ProductRow,
        session: &SessionToCover,
        uses: NonZeroU16,
        today: Date,
    ) -> bool {
        let covers: Vec<_> = product
            .coverage
            .iter()
            .map(CoverageLine::sessions)
            .collect();
        let passes = if let ProductTerms::Membership(terms) = &product.terms {
            first_passes(terms, self.seller.zone.day(self.now), &covers)
        } else {
            let visits = right_of(&product.terms).into_iter();
            visits
                .map(|(count, valid)| Promised::visits(count, valid, today, &covers))
                .collect()
        };
        passes.iter().any(|pass| pass.pays_for(session, uses))
    }

    fn is_gift_card(&self, product: &Id<Product>) -> bool {
        let mut products = self.products.iter();
        products.any(|one| one.id == *product && matches!(one.terms, ProductTerms::GiftCard(_)))
    }

    /// `None`: this merchant does not sell it at the desk, or not to this person.
    fn pick(&self, wish: &Wish<'_>, buyer: &Buyer) -> Option<Picked> {
        let mut products = self.products.iter();
        let product =
            products.find(|one| one.id == *wish.product && one.merchant == self.seller.id)?;
        let (sold, gives) = sold_at_desk(product.terms.kind())?;
        if let ProductTerms::GiftCard(terms) = &product.terms {
            let unit = wish.amount.filter(|amount| terms.offers(*amount))?;
            return Some(Picked {
                product: product.clone(),
                price: None,
                gives,
                for_person: None,
                ask: LineAsk {
                    sold,
                    unit,
                    quantity: wish.quantity,
                    tax: TaxRate::NONE,
                },
                is_for_new_clients: false,
            });
        }
        if wish.amount.is_some() {
            return None;
        }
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
            price: Some(row.id.clone()),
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
    /// A pass or a gift card is one line each, so that each can be refunded by itself.
    fn put(&mut self, picked: Picked) {
        match picked.gives {
            Fulfilment::Pass | Fulfilment::GiftCard => {}
            Fulfilment::Membership => return self.put_membership(picked),
            Fulfilment::Course | Fulfilment::SignUpFee | Fulfilment::Nothing => {
                return self.picked.push(picked);
            }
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

    /// Signing up is a line of its own, because it is paid once and is income at once.
    fn put_membership(&mut self, picked: Picked) {
        let fee = match &picked.product.terms {
            ProductTerms::Membership(terms) => terms.sign_up_fee,
            ProductTerms::DropIn { .. }
            | ProductTerms::Pack { .. }
            | ProductTerms::Course { .. }
            | ProductTerms::GiftCard(_)
            | ProductTerms::Retail
            | ProductTerms::Fee
            | ProductTerms::Rental { .. } => Cents::ZERO,
        };
        let signing_up = (fee > Cents::ZERO).then(|| Picked {
            product: picked.product.clone(),
            price: None,
            gives: Fulfilment::SignUpFee,
            for_person: picked.for_person.clone(),
            ask: LineAsk {
                sold: SoldAs::Fee,
                unit: fee,
                ..picked.ask
            },
            is_for_new_clients: false,
        });
        self.picked.push(picked);
        self.picked.extend(signing_up);
    }

    /// Whether someone can have what a line gives. Nobody is a member of the same thing twice,
    /// or twice in a course.
    fn fits(&self, gives: Fulfilment, wish: &Wish<'_>, repos: &dyn Repos) -> Result<bool, DbFault> {
        let Some(person) = wish.person else {
            return Ok(matches!(gives, Fulfilment::Nothing | Fulfilment::GiftCard));
        };
        if matches!(gives, Fulfilment::Membership | Fulfilment::Course) {
            let same = self.picked.iter().filter(|one| {
                one.gives == gives
                    && one.product.id == *wish.product
                    && one.for_person.as_ref() == Some(person)
            });
            let is_member =
                gives == Fulfilment::Membership && repos.memberships().has(person, wish.product)?;
            if same.count() > 1 || is_member {
                return Ok(false);
            }
        }
        is_here(person, repos)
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

/// What each period of a membership costs after the first. A price for new clients is only for the
/// first one.
pub fn price_later(
    line: &OrderLineRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Cents, DbFault> {
    let buyer = Buyer {
        history: History::Known,
        ..buyer(line.for_person.as_ref(), repos)?
    };
    let price = price_at(&line.product, &buyer, repos, now)?;
    Ok(price.unwrap_or(line.unit))
}

fn price_at(
    product: &Id<Product>,
    buyer: &Buyer,
    repos: &dyn Repos,
    at: Timestamp,
) -> Result<Option<Cents>, DbFault> {
    let prices = repos.products().prices(at)?.into_iter();
    let own = prices.filter(|row| row.product == *product);
    let own: Vec<_> = own.map(|row| row.price).collect();
    Ok(price_now(&own, buyer, at).map(|price| price.amount))
}

/// What a visit cost this person at that time. `None`: it had no price.
pub fn price_of_visit(
    product: &Id<Product>,
    person: &Id<Person>,
    repos: &dyn Repos,
    at: Timestamp,
) -> Result<Option<Cents>, DbFault> {
    // Whoever comes for a session is no new client by the time of its bill, so their price is
    // that of everyone, or of their tag.
    let buyer = Buyer {
        history: History::Known,
        ..buyer(Some(person), repos)?
    };
    price_at(product, &buyer, repos, at)
}

/// One visit to a class, and what it costs.
pub struct OneVisit {
    pub product: Id<Product>,
    pub price: Cents,
}

/// The cheapest single visit that would have paid for this class when they booked it. `None`: none
/// is sold for it. Their first visit has the price for new clients, if there is one.
pub fn one_visit(
    session: (&SessionToCover, Timestamp),
    (person, booked_at): (&Id<Person>, Timestamp),
    seller: &MerchantRow,
    (repos, now): (&dyn Repos, Timestamp),
) -> Result<Option<OneVisit>, DbFault> {
    let (session, starts_at) = session;
    let is_for_it = |row: &ProductRow| {
        let mut covers = row.coverage.iter().map(CoverageLine::sessions);
        row.on_sale
            && row.merchant == seller.id
            && row.terms.kind() == ProductKind::DropIn
            && covers.any(|line| line.covers(session))
    };
    let mut products = repos.products().all()?;
    products.retain(is_for_it);
    let products = only_ours(products, std::slice::from_ref(seller), repos)?;
    if products.is_empty() {
        return Ok(None);
    }
    let history = if repos.orders().was_known(person, starts_at)? {
        History::Known
    } else {
        History::New
    };
    let buyer = Buyer {
        history,
        ..buyer(Some(person), repos)?
    };
    let cheapest = |at: Timestamp| -> Result<Option<OneVisit>, DbFault> {
        let prices = repos.products().prices(at)?;
        let costs = |row: &ProductRow| {
            let own = prices.iter().filter(|price| price.product == row.id);
            let own: Vec<_> = own.map(|price| price.price.clone()).collect();
            let price = price_now(&own, &buyer, at)?.amount;
            let product = row.id.clone();
            Some(OneVisit { product, price })
        };
        let visits = products.iter().filter_map(costs);
        Ok(visits.min_by_key(|one| one.price))
    };
    let today = cheapest(now)?;
    if today.as_ref().is_some_and(|one| one.price.is_zero()) {
        // The studio made the class free since, also for who had booked before.
        return Ok(today);
    }
    // If nothing was sold yet when they booked, the price of today counts.
    Ok(cheapest(booked_at)?.or(today))
}

pub fn is_here(person: &Id<Person>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let person = repos.directory().get(person)?;
    Ok(person.is_some_and(|one| one.presence == Presence::Active))
}

/// Everyone who is to join a course can, as far as anyone knows before they pay.
fn check_courses(picked: &[Picked], repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let wanted = picked.iter().filter_map(|one| {
        let run = run_of(&one.product.terms).cloned();
        run.zip(one.for_person.clone())
    });
    check_all(&wanted.collect::<Vec<_>>(), ask.now, repos, ask)
}

/// The lines, each with its price. Every line that cannot be sold is a wrong field.
pub fn pick_all(
    wanted: &StartSale,
    shelf: &Shelf,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Vec<Picked>, Stop> {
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
            amount: line.amount,
        };
        let Some(gives) = basket.add(&wish, shelf, repos)? else {
            let wrong = if line.amount.is_some() || shelf.is_gift_card(&line.product_id) {
                "lines.amount"
            } else {
                "lines.product_id"
            };
            form.check(wrong, false);
            continue;
        };
        let is_single = matches!(gives, Fulfilment::Membership | Fulfilment::Course);
        let is_one = !is_single || line.quantity == 1;
        form.check("lines.quantity", is_one);
        form.check("lines.for_person_id", basket.fits(gives, &wish, repos)?);
    }
    form.check("lines", basket.picked.len() <= MOST_LINES);
    if let Some(buyer) = &wanted.buyer_id {
        form.check("buyer_id", is_here(buyer, repos)?);
    }
    form.finish()?;
    check_courses(&basket.picked, repos, ask)?;
    Ok(basket.picked)
}
