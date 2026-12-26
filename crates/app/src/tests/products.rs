//! What is sold, over the real SQL.

use openmind_contract::products::{
    AddTaxRate, ArchiveProduct, ChangeProduct, CoverageLine, CreateProduct, EndPrice, EndTaxRate,
    ForSale, PriceSet, ProductCreated, Products, SetPrice, TaxRateAdded,
};
use openmind_core::id::Product;
use openmind_core::money::Cents;
use openmind_core::product::{Audience, ProductTerms};

use super::office::{ANA, BO, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::products::{ListForSale, ListProducts};

fn cents(amount: i64) -> Cents {
    Cents::new(amount).unwrap()
}

fn on_sale(price: i64) -> CreateProduct {
    CreateProduct {
        price: Some(cents(price)),
        on_sale: true,
        ..CreateProduct::example()
    }
}

fn price(product_id: &Id<Product>, amount: i64, audience: Audience) -> SetPrice {
    SetPrice {
        product_id: product_id.clone(),
        amount: cents(amount),
        audience,
        ..SetPrice::example()
    }
}

fn change(product_id: &Id<Product>) -> ChangeProduct {
    ChangeProduct {
        product_id: product_id.clone(),
        ..ChangeProduct::example()
    }
}

impl Office {
    fn sells(&self, product: &CreateProduct) -> Id<Product> {
        let made: ProductCreated = read(self.act(ANA, product));
        made.product_id
    }

    /// What everyone pays for the only product, and what someone new pays.
    fn costs(&self) -> Vec<(Option<i64>, Option<i64>)> {
        let offers: ForSale = read(self.look::<ListForSale>(BO));
        let costs = offers.items.into_iter();
        let costs = costs.map(|one| {
            let shown = |price: Option<Cents>| price.map(Cents::get);
            (shown(one.price), shown(one.new_client_price))
        });
        costs.collect()
    }

    fn tomorrow(&self) -> Timestamp {
        let day = jiff::SignedDuration::from_hours(24);
        self.now.checked_add(day).unwrap()
    }

    fn passes_a_day(&mut self) {
        self.now = self.tomorrow();
    }
}

#[test]
fn a_product_is_for_sale_at_the_price_of_the_day() {
    let mut office = Office::open();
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
    let mut office = Office::open();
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
    let mut office = Office::open();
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
    let office = Office::open();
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
fn what_someone_bought_stays_what_it_was() {
    let office = Office::open();
    let pack = office.sells(&CreateProduct {
        coverage: vec![CoverageLine {
            studio_id: Some(id(1)),
            ..CoverageLine::default()
        }],
        ..on_sale(100)
    });
    // Nobody has it yet, so anything can change but its kind.
    assert!(office.act(ANA, &change(&pack)).is_ok());
    let other_kind = ChangeProduct {
        terms: ProductTerms::Retail,
        coverage: Vec::new(),
        ..change(&pack)
    };
    let refused = office.act(ANA, &other_kind);
    assert_eq!(wrong(refused), [("terms".to_owned(), FieldCode::WrongForm)]);
    office.studio.script(
        "INSERT INTO entitlements
         SELECT 'pas_00000000010000000000000000', 'per_00000000020000000000000000', product_id,
           merchant_id, 'gift', NULL, 10, 0, NULL, NULL, 'active', 0 FROM products;",
    );
    let narrower = ChangeProduct {
        coverage: vec![CoverageLine {
            studio_id: Some(id(1)),
            ..CoverageLine::default()
        }],
        version: 2,
        ..change(&pack)
    };
    let refused = office.act(ANA, &narrower);
    assert_eq!(code(refused), Some(ProblemCode::InUse));
    let mut wider = narrower;
    wider.coverage.push(CoverageLine::default());
    assert!(office.act(ANA, &wider).is_ok());
    let late = office.act(ANA, &wider);
    assert_eq!(code(late), Some(ProblemCode::ChangedMeanwhile));
    let products: Products = read(office.look::<ListProducts>(ANA));
    assert_eq!(products.items[0].coverage.len(), 2);
}

#[test]
fn a_product_names_only_what_is_there_and_what_fits_its_kind() {
    let office = Office::open();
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
    // A misspelt name must not widen a pass to everything.
    let typed = r#"{"service":"svc_00000000010000000000000000"}"#;
    assert!(serde_json::from_str::<CoverageLine>(typed).is_err());
}

#[test]
fn an_archived_product_is_no_longer_for_sale() {
    let office = Office::open();
    let product_id = office.sells(&on_sale(100));
    let archive = ArchiveProduct { product_id };
    assert!(office.act(ANA, &archive).is_ok());
    assert_eq!(office.costs(), []);
    assert_eq!(code(office.act(ANA, &archive)), Some(ProblemCode::NotFound));
}

#[test]
fn a_tax_rate_ends_no_earlier_than_what_was_sold_with_it() {
    let office = Office::open();
    let added: TaxRateAdded = read(office.act(ANA, &AddTaxRate::example()));
    let taxed = CreateProduct {
        tax_rate_id: Some(added.tax_rate_id.clone()),
        ..on_sale(100)
    };
    office.sells(&taxed);
    // Today is January 5.
    for (day, fits) in [("2027-01-03", false), ("2027-01-04", true)] {
        let end = EndTaxRate {
            tax_rate_id: added.tax_rate_id.clone(),
            until: day.parse().unwrap(),
        };
        assert_eq!(office.act(ANA, &end).is_ok(), fits, "{day}");
    }
}
