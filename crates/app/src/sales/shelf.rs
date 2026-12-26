//! What is for sale at the desk today, and what a client puts in the basket.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use jiff::Timestamp;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sales::StartSale;
use openmind_core::books::SoldAs;
use openmind_core::id::{CourseRun, Id, Person, Price as PriceKind, Product};
use openmind_core::money::Cents;
use openmind_core::order::{Fulfilment, LineAsk, TaxRate, sold_at_desk};
use openmind_core::product::{Audience, Buyer, History, ProductTerms, price_now};
use openmind_core::tax::rate_on;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::orders::OrderLineRow;
use openmind_ports::repos::products::{PriceRow, ProductRow, TaxRateRow};
use openmind_ports::repos::schedule::SessionRow;

use crate::action::{Ask, Stop};
use crate::courses::joining::{Joiner, check_join, run_of};
use crate::form::Form;
use crate::plan::on_day;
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
    /// A pass is one line each, so that each can be refunded by itself.
    fn put(&mut self, picked: Picked) {
        match picked.gives {
            Fulfilment::Pass => {}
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
            return Ok(gives == Fulfilment::Nothing);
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
    let prices = repos.products().prices(now)?.into_iter();
    let own = prices.filter(|row| row.product == line.product);
    let own: Vec<_> = own.map(|row| row.price).collect();
    Ok(price_now(&own, &buyer, now).map_or(line.unit, |price| price.amount))
}

pub fn is_here(person: &Id<Person>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let person = repos.directory().get(person)?;
    Ok(person.is_some_and(|one| one.presence == Presence::Active))
}

/// Nobody is in two courses at the same time.
fn check_apart(sessions: &[SessionRow], others: &[SessionRow]) -> Result<(), Stop> {
    let meets = |one: &SessionRow, other: &SessionRow| {
        one.slot.starts_at < other.slot.ends_at && other.slot.starts_at < one.slot.ends_at
    };
    let both = |one: &&SessionRow| others.iter().any(|other| meets(one, other));
    match sessions.iter().find(both) {
        Some(one) => Err(on_day(ProblemCode::BookedElsewhere, one.slot.day).into()),
        None => Ok(()),
    }
}

/// A course, who joins it, and the sessions they get.
type Joins<'a> = (&'a Id<CourseRun>, &'a Id<Person>, Vec<SessionRow>);

/// Everyone who is to join a course can, as far as anyone knows before they pay.
fn check_courses(picked: &[Picked], repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let mut before: Vec<Joins<'_>> = Vec::new();
    for one in picked {
        let run = run_of(&one.product.terms);
        let Some((run, person)) = run.zip(one.for_person.as_ref()) else {
            continue;
        };
        let ahead = before
            .iter()
            .filter(|(run_before, _, _)| *run_before == run);
        let ahead: Vec<_> = ahead.map(|(_, person, _)| *person).collect();
        let joiner = Joiner {
            run,
            person,
            asked_at: ask.now,
            ahead: &ahead,
        };
        let sessions = check_join(&joiner, repos, ask)?;
        for (other, _, theirs) in before.iter().filter(|(_, one, _)| *one == person) {
            if *other == run {
                return Err(ProblemCode::AlreadyJoined.into());
            }
            check_apart(&sessions, theirs)?;
        }
        before.push((run, person, sessions));
    }
    Ok(())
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
        };
        let Some(gives) = basket.add(&wish, shelf, repos)? else {
            form.check("lines.product_id", false);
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
