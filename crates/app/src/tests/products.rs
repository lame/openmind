//! What is sold, over the real SQL.

use std::collections::BTreeSet;

use openmind_contract::products::{
    ArchiveProduct, ChangeProduct, CoverageLine, CreateProduct, EndPrice, ForSale, Offer, PriceSet,
    ProductCreated, Products, SetPrice,
};
use openmind_contract::site_facts::SiteFacts;
use openmind_core::id::Product;
use openmind_core::money::Cents;
use openmind_core::product::{Audience, GiftCardTerms, Lasts, ProductTerms};

use super::office::{ANA, BO, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::products::{ListForSale, ListProducts};
use crate::site_facts::GetSiteFacts;

pub fn cents(amount: i64) -> Cents {
    Cents::new(amount).unwrap()
}

pub fn on_sale(price: i64) -> CreateProduct {
    CreateProduct {
        price: Some(cents(price)),
        on_sale: true,
        ..CreateProduct::example()
    }
}

pub fn price(product_id: &Id<Product>, amount: i64, audience: Audience) -> SetPrice {
    SetPrice {
        product_id: product_id.clone(),
        amount: cents(amount),
        audience,
        ..SetPrice::example()
    }
}

pub fn change(product_id: &Id<Product>) -> ChangeProduct {
    ChangeProduct {
        product_id: product_id.clone(),
        ..ChangeProduct::example()
    }
}

/// An office whose merchant is live and adds tax to its prices. Service 1 is a class, 2 a private
/// session with option 1.
pub fn shop() -> Office {
    let office = Office::open();
    office.studio.script(
        "UPDATE merchants SET state = 'live', live_from_at = 1, tax_mode = 'exclusive';
         INSERT INTO services VALUES
           ('svc_00000000010000000000000000', 'class', 'flow', '{}', 60, 10, 'in_person', NULL, NULL, 1),
           ('svc_00000000020000000000000000', 'appointment', 'alone', '{}', 60, 1, 'in_person', NULL, NULL, 1);
         INSERT INTO tags VALUES
           ('tag_00000000010000000000000000', 'Gentle', 'green', 'content', NULL, NULL),
           ('tag_00000000020000000000000000', 'Teacher', 'blue', 'person', NULL, NULL);
         INSERT INTO client_levels VALUES
           ('lev_00000000010000000000000000', 'Gold', 1, 0, NULL),
           ('lev_00000000020000000000000000', 'Silver', 2, 0, NULL);",
    );
    office
}

impl Office {
    pub fn sells(&self, product: &CreateProduct) -> Id<Product> {
        let made: ProductCreated = read(self.act(ANA, product));
        made.product_id
    }

    pub fn for_sale(&self) -> Vec<Offer> {
        read::<ForSale>(self.look::<ListForSale>(BO)).items
    }

    /// What everyone pays for the only product, and what someone new pays.
    pub fn costs(&self) -> Vec<(Option<i64>, Option<i64>)> {
        let costs = self.for_sale().into_iter();
        let costs = costs.map(|one| {
            let shown = |price: Option<Cents>| price.map(Cents::get);
            (shown(one.price), shown(one.new_client_price))
        });
        costs.collect()
    }

    pub fn tomorrow(&self) -> Timestamp {
        let day = jiff::SignedDuration::from_hours(24);
        self.now.checked_add(day).unwrap()
    }

    pub fn passes_a_day(&mut self) {
        self.now = self.tomorrow();
    }
}

#[test]
fn a_product_is_for_sale_at_the_price_of_the_day() {
    let mut office = shop();
    let pack = office.sells(&on_sale(15_000));
    assert_eq!(office.costs(), [(Some(15_000), None)]);
    office.passes_a_day();
    let day = office.tomorrow();
    let later = SetPrice {
        from: Some(day),
        ..price(&pack, 17_000, Audience::Everyone)
    };
    let sale = SetPrice {
        until: Some(day),
        ..price(&pack, 9_000, Audience::Everyone)
    };
    for one in [&later, &sale, &price(&pack, 5_000, Audience::NewClients)] {
        assert!(office.act(ANA, one).is_ok());
    }
    assert_eq!(office.costs(), [(Some(9_000), Some(5_000))]);
    office.passes_a_day();
    assert_eq!(office.costs(), [(Some(17_000), Some(5_000))]);
}

#[test]
fn a_new_price_holds_until_the_next_planned_one_begins() {
    let mut office = shop();
    let pack = office.sells(&on_sale(100));
    let later = SetPrice {
        from: Some(office.tomorrow()),
        ..price(&pack, 300, Audience::Everyone)
    };
    assert!(office.act(ANA, &later).is_ok());
    let now = price(&pack, 200, Audience::Everyone);
    assert!(office.act(ANA, &now).is_ok());
    assert_eq!(office.costs(), [(Some(200), None)]);
    office.passes_a_day();
    assert_eq!(office.costs(), [(Some(300), None)]);
}

#[test]
fn a_price_that_is_ended_or_taken_back_is_gone() {
    let mut office = shop();
    let pack = office.sells(&CreateProduct {
        price: None,
        ..on_sale(0)
    });
    assert_eq!(office.costs(), []);
    let planned = SetPrice {
        from: Some(office.tomorrow()),
        ..price(&pack, 100, Audience::Everyone)
    };
    let planned: PriceSet = read(office.act(ANA, &planned));
    let end = EndPrice {
        price_id: planned.price_id,
    };
    // Before it begins, it is only taken back.
    assert!(office.act(ANA, &end).is_ok());
    office.passes_a_day();
    assert_eq!(office.costs(), []);
    assert_eq!(code(office.act(ANA, &end)), Some(ProblemCode::NotFound));
}

#[test]
fn the_price_before_does_not_come_back_when_one_is_ended() {
    let office = shop();
    let pack = office.sells(&on_sale(100));
    let dearer: PriceSet = read(office.act(ANA, &price(&pack, 200, Audience::Everyone)));
    assert_eq!(office.costs(), [(Some(200), None)]);
    let products: Products = read(office.look::<ListProducts>(ANA));
    assert_eq!(products.items[0].prices.len(), 1);
    let end = EndPrice {
        price_id: dearer.price_id,
    };
    assert!(office.act(ANA, &end).is_ok());
    assert_eq!(office.costs(), []);
}

#[test]
fn a_product_names_only_what_is_there_and_what_fits_its_kind() {
    let office = shop();
    let line = |line: CoverageLine| CreateProduct {
        coverage: vec![line],
        ..on_sale(100)
    };
    let no_service = CoverageLine {
        service_id: Some(id(9)),
        ..CoverageLine::default()
    };
    let nothing = CreateProduct {
        coverage: Vec::new(),
        ..on_sale(100)
    };
    let mat = CreateProduct {
        terms: ProductTerms::Retail,
        ..on_sale(100)
    };
    for (product, field) in [
        (line(no_service), "coverage"),
        (nothing, "coverage"),
        (mat, "coverage"),
        (on_sale(-1), "price"),
        (
            CreateProduct {
                terms: ProductTerms::Fee,
                coverage: Vec::new(),
                ..on_sale(100)
            },
            "on_sale",
        ),
        (
            CreateProduct {
                terms: ProductTerms::Course { run: id(9) },
                coverage: Vec::new(),
                ..on_sale(100)
            },
            "terms",
        ),
        (
            CreateProduct {
                client_level_id: Some(id(1)),
                ..on_sale(100)
            },
            "client_level_id",
        ),
        (
            CreateProduct {
                tax_rate_id: Some(id(1)),
                ..on_sale(100)
            },
            "tax_rate_id",
        ),
    ] {
        let refused = office.act(ANA, &product);
        assert_eq!(wrong(refused), [(field.to_owned(), FieldCode::WrongForm)]);
    }
}

#[test]
fn a_line_names_a_tag_for_services_and_a_studio_that_is_there() {
    let office = shop();
    for (line, fits) in [
        // A tag for people says nothing about a service.
        (
            r#"{"service_tag_id":"tag_00000000010000000000000000"}"#,
            true,
        ),
        (
            r#"{"service_tag_id":"tag_00000000020000000000000000"}"#,
            false,
        ),
        (r#"{"studio_id":"stu_00000000090000000000000000"}"#, false),
    ] {
        let line = CreateProduct {
            coverage: vec![serde_json::from_str(line).unwrap()],
            ..on_sale(100)
        };
        assert_eq!(office.act(ANA, &line).is_ok(), fits, "{line:?}");
    }
    // A misspelt name must not widen a pass to everything.
    let typed = r#"{"service":"svc_00000000010000000000000000"}"#;
    assert!(serde_json::from_str::<CoverageLine>(typed).is_err());
}

#[test]
fn an_archived_product_is_no_longer_for_sale() {
    let office = shop();
    let product_id = office.sells(&on_sale(100));
    let archive = ArchiveProduct { product_id };
    assert!(office.act(ANA, &archive).is_ok());
    assert_eq!(office.costs(), []);
    assert_eq!(code(office.act(ANA, &archive)), Some(ProblemCode::NotFound));
}

fn covers(service: u8) -> CreateProduct {
    CreateProduct {
        coverage: vec![CoverageLine {
            service_id: Some(id(service)),
            ..CoverageLine::default()
        }],
        ..on_sale(100)
    }
}

#[test]
fn an_option_of_a_private_service_belongs_to_the_service_on_its_line() {
    let office = shop();
    let hour = office.sells(&on_sale(9_000));
    office.studio.script(
        "INSERT INTO appointment_options
         SELECT 'opt_00000000010000000000000000', 'svc_00000000020000000000000000', product_id, '{}', 60, 1,
           'studio', 0, 0, 'at_once', 'at_booking', NULL, 'never', 1, 1, NULL FROM products;",
    );
    let line = |service| {
        let mut product = covers(service);
        product.coverage[0].appointment_option_id = Some(id(1));
        product
    };
    assert!(office.act(ANA, &line(2)).is_ok());
    assert_eq!(wrong(office.act(ANA, &line(1))).len(), 1);
    // The option is still paid for with it.
    let archive = ArchiveProduct { product_id: hour };
    assert_eq!(code(office.act(ANA, &archive)), Some(ProblemCode::InUse));
    office
        .studio
        .script("UPDATE appointment_options SET archived_at = 1;");
    assert_eq!(wrong(office.act(ANA, &line(2))).len(), 1);
    assert!(office.act(ANA, &archive).is_ok());
}

#[test]
fn a_service_that_is_gone_leaves_the_list_and_does_not_stop_a_change() {
    let office = shop();
    let pack = office.sells(&covers(1));
    office
        .studio
        .script("UPDATE services SET archived_at = 1 WHERE slug = 'flow';");
    assert_eq!(office.costs(), []);
    assert_eq!(wrong(office.act(ANA, &covers(1))).len(), 1);
    let mut both = ChangeProduct {
        coverage: covers(1).coverage,
        ..change(&pack)
    };
    both.coverage.extend(covers(2).coverage);
    assert!(office.act(ANA, &both).is_ok());
    let offers = office.for_sale();
    assert_eq!(offers[0].coverage, covers(2).coverage);
}

#[test]
fn a_course_is_for_sale_while_people_can_join_it() {
    let office = shop();
    office.studio.script(
        "INSERT INTO course_runs VALUES
           ('crn_00000000010000000000000000', 'svc_00000000010000000000000000', 'stu_00000000010000000000000000', 9,
            4000000000000, 0, 'draft', 1);",
    );
    let course = CreateProduct {
        terms: ProductTerms::Course { run: id(1) },
        coverage: Vec::new(),
        ..on_sale(100)
    };
    office.sells(&course);
    let set = |change: &'static str| {
        office.studio.script(change);
        office.costs().len()
    };
    assert_eq!(office.costs(), []);
    assert_eq!(set("UPDATE course_runs SET state = 'open'"), 1);
    assert_eq!(set("UPDATE course_runs SET join_until_at = 1"), 0);
    assert_eq!(
        set("UPDATE course_runs SET state = 'cancelled', join_until_at = 4000000000000"),
        0
    );
    assert_eq!(wrong(office.act(ANA, &course)).len(), 1);
}

#[test]
fn only_a_live_merchant_sells_and_only_what_is_on_sale() {
    let office = shop();
    office.sells(&on_sale(100));
    let kept_back = CreateProduct {
        on_sale: false,
        ..on_sale(200)
    };
    office.sells(&kept_back);
    for (change, offers) in [
        (
            "UPDATE merchants SET state = 'setup', live_from_at = NULL",
            0,
        ),
        ("UPDATE merchants SET state = 'shadow'", 0),
        ("UPDATE merchants SET state = 'paused', live_from_at = 1", 0),
        ("UPDATE merchants SET state = 'live'", 1),
    ] {
        office.studio.script(change);
        assert_eq!(office.costs().len(), offers, "{change}");
    }
    let bo = office.act(BO, &on_sale(100));
    assert_eq!(code(bo), Some(ProblemCode::NotAllowed));
}

#[test]
fn a_gift_card_has_amounts_to_choose_from_instead_of_a_price() {
    let office = shop();
    let card = CreateProduct {
        terms: ProductTerms::GiftCard(GiftCardTerms {
            choices: BTreeSet::from([cents(5_000)]),
            custom: None,
            lasts: Lasts::Forever,
        }),
        coverage: Vec::new(),
        ..on_sale(100)
    };
    assert_eq!(wrong(office.act(ANA, &card))[0].0, "price");
    let mut empty = card.clone();
    empty.price = None;
    let card_id = office.sells(&empty);
    assert_eq!(office.costs(), [(None, None)]);
    let priced = office.act(ANA, &price(&card_id, 100, Audience::Everyone));
    assert_eq!(wrong(priced)[0].0, "product_id");
    if let ProductTerms::GiftCard(terms) = &mut empty.terms {
        terms.choices.clear();
    }
    assert_eq!(wrong(office.act(ANA, &empty))[0].0, "terms");
}

#[test]
fn a_price_for_a_tag_stays_off_the_public_list() {
    let office = shop();
    let pack = office.sells(&CreateProduct {
        price: None,
        ..on_sale(0)
    });
    let tagged = |tag| price(&pack, 50, Audience::Tagged(id(tag)));
    assert_eq!(wrong(office.act(ANA, &tagged(9)))[0].0, "audience");
    assert!(office.act(ANA, &tagged(2)).is_ok());
    assert_eq!(office.costs(), []);
    let new = price(&pack, 70, Audience::NewClients);
    assert!(office.act(ANA, &new).is_ok());
    assert_eq!(office.costs(), [(None, Some(70))]);
    let products: Products = read(office.look::<ListProducts>(ANA));
    assert_eq!(products.items[0].prices.len(), 2);
    assert_eq!(products.items[0].currency, "USD");
}

#[test]
fn a_price_never_begins_in_the_past_nor_ends_before_it_begins() {
    let mut office = shop();
    let pack = office.sells(&on_sale(100));
    let yesterday = office.now;
    office.passes_a_day();
    let at = |from, until| SetPrice {
        from,
        until,
        ..price(&pack, 50, Audience::Everyone)
    };
    let early = office.act(ANA, &at(Some(yesterday), None));
    assert_eq!(wrong(early)[0].0, "from");
    let empty = office.act(ANA, &at(None, Some(office.now)));
    assert_eq!(wrong(empty)[0].0, "until");
}

#[test]
fn ending_a_replaced_price_does_not_touch_the_one_that_holds() {
    let mut office = shop();
    let pack = office.sells(&on_sale(100));
    let planned = |amount| SetPrice {
        from: Some(office.tomorrow()),
        ..price(&pack, amount, Audience::Everyone)
    };
    let wrong_one: PriceSet = read(office.act(ANA, &planned(150)));
    assert!(office.act(ANA, &planned(200)).is_ok());
    office.passes_a_day();
    assert_eq!(office.costs(), [(Some(200), None)]);
    let end = EndPrice {
        price_id: wrong_one.price_id,
    };
    assert_eq!(code(office.act(ANA, &end)), Some(ProblemCode::NotFound));
    assert_eq!(office.costs(), [(Some(200), None)]);
}

#[test]
fn an_agent_leaves_prices_to_a_person() {
    let office = shop();
    let Actor::Person { roles, .. } = office.person(ANA) else {
        panic!("Ana is a person");
    };
    let agent = Actor::Agent {
        person: id(ANA),
        roles,
        held_back: Vec::new(),
        grant: id(1),
        scopes: vec![ApiScope::EditOffer],
    };
    let json = serde_json::to_string(&on_sale(1)).unwrap();
    let sent = Sent {
        input: Input::Json(&json),
        idempotency_key: Some(KEY),
    };
    let made = execute::<CreateProduct>(&office.studio.store, &office.studio.ask(&agent), sent);
    assert_eq!(code(made), Some(ProblemCode::NeedsPerson));
    assert_eq!(office.costs(), []);
}

#[test]
fn a_website_is_told_what_everyone_may_see_whoever_asks() {
    let shop = shop();
    shop.sells(&on_sale(15_000));
    let hidden = shop.sells(&CreateProduct {
        price: None,
        ..on_sale(0)
    });
    let tagged = price(&hidden, 50, Audience::Tagged(id(2)));
    assert!(shop.act(ANA, &tagged).is_ok());
    let facts = |who| read::<SiteFacts>(shop.look::<GetSiteFacts>(who));
    let told = facts(ANA);
    assert_eq!(told, facts(BO));
    assert_eq!(told.address, "https://studio.example");
    assert_eq!(told.products.items.len(), 1);
    assert_eq!(told.products.items, shop.for_sale());
}
