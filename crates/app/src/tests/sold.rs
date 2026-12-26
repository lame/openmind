//! What someone bought stays what it was, over the real SQL.

use openmind_contract::products::{ChangeProduct, CoverageLine, CreateProduct, Products};
use openmind_core::id::Product;
use openmind_core::product::{Digital, ProductTerms};

use openmind_ports::repos::Store;

use super::office::{ANA, Office, wrong};
use super::products::{change, on_sale, shop};
use super::second_factor::read;
use super::*;
use crate::products::ListProducts;

const MEMBER: &str = r#"{"type":"membership","every":{"type":"months","count":1},"uses":{"type":"unlimited"},
    "commitment":null,"freeze":{"type":"never"},"sign_up_fee":0,"rollover":null}"#;

fn at_one_studio() -> CoverageLine {
    CoverageLine {
        studio_id: Some(id(1)),
        ..CoverageLine::default()
    }
}

/// Bo gets every product there is.
fn is_given(office: &Office) {
    office.studio.script(
        "INSERT INTO entitlements
         SELECT 'pas_00000000010000000000000000', 'per_00000000020000000000000000', product_id,
           merchant_id, 'gift', NULL, 10, 0, NULL, NULL, 'active', 0 FROM products;",
    );
}

fn refused(office: &Office, change: &ChangeProduct) -> Option<ProblemCode> {
    code(office.act(ANA, change))
}

#[test]
fn the_kind_stays_even_before_anyone_has_it() {
    let office = shop();
    let pack = office.sells(&on_sale(100));
    let other_kind = ChangeProduct {
        terms: ProductTerms::Retail,
        coverage: Vec::new(),
        ..change(&pack)
    };
    let refused = office.act(ANA, &other_kind);
    assert_eq!(wrong(refused), [("terms".to_owned(), FieldCode::WrongForm)]);
}

#[test]
fn the_terms_stay_and_it_can_only_cover_more() {
    let office = shop();
    let pack = office.sells(&CreateProduct {
        coverage: vec![at_one_studio()],
        ..on_sale(100)
    });
    let other_terms = |version| ChangeProduct {
        terms: serde_json::from_str(
            r#"{"type":"pack","uses":5,"valid":{"starts":"purchase","lasts":{"type":"forever"}}}"#,
        )
        .unwrap(),
        coverage: vec![at_one_studio()],
        version,
        ..change(&pack)
    };
    // Nobody has it yet.
    assert!(office.act(ANA, &other_terms(1)).is_ok());
    is_given(&office);
    let same = |line: CoverageLine, version| ChangeProduct {
        coverage: vec![line],
        ..other_terms(version)
    };
    let ten = ChangeProduct {
        version: 2,
        coverage: vec![at_one_studio()],
        ..change(&pack)
    };
    assert_eq!(refused(&office, &ten), Some(ProblemCode::InUse));
    let elsewhere = CoverageLine {
        studio_id: Some(id(33)),
        ..CoverageLine::default()
    };
    let moved = same(elsewhere, 2);
    assert_eq!(refused(&office, &moved), Some(ProblemCode::InUse));
    let video = CoverageLine {
        includes_video: true,
        ..CoverageLine::default()
    };
    assert_eq!(refused(&office, &same(video, 2)), None);
    // An old form hears that it is old, not that someone has the product.
    let late = same(at_one_studio(), 2);
    assert_eq!(refused(&office, &late), Some(ProblemCode::ChangedMeanwhile));
    let narrower = same(CoverageLine::default(), 3);
    assert_eq!(refused(&office, &narrower), Some(ProblemCode::InUse));
}

#[test]
fn a_sold_line_of_an_order_counts_too() {
    let office = shop();
    let mat = CreateProduct {
        terms: ProductTerms::Retail,
        coverage: Vec::new(),
        ..on_sale(100)
    };
    let product_id: Id<Product> = office.sells(&mat);
    office.studio.script(
        "INSERT INTO orders VALUES ('ord_00000000010000000000000000', 1, 'mer_00000000010000000000000000',
           'stu_00000000010000000000000000', NULL, NULL, 'desk', 'paid', 'USD', 100, 0, 0, 0, 100, NULL, NULL,
           0, 0, 1);
         INSERT INTO order_lines
         SELECT 'orl_00000000010000000000000000', 'ord_00000000010000000000000000', product_id, NULL, NULL, 1,
           100, 0, 0, 100, '{}', 0 FROM products;",
    );
    let sold = office.studio.store.look(&mut |repos| {
        assert!(
            repos
                .products()
                .is_sold(&product_id, Timestamp::UNIX_EPOCH)?
        );
        assert!(!repos.products().is_sold(&id(9), Timestamp::UNIX_EPOCH)?);
        Ok(())
    });
    assert!(sold.is_ok());
}

#[test]
fn a_member_keeps_the_level_of_the_membership() {
    let office = shop();
    let member = CreateProduct {
        terms: serde_json::from_str(MEMBER).unwrap(),
        ..on_sale(9_000)
    };
    let product_id = office.sells(&member);
    is_given(&office);
    let with = |level: Option<u8>, version| ChangeProduct {
        terms: member.terms.clone(),
        client_level_id: level.map(id),
        digital: Digital::Mixed,
        version,
        ..change(&product_id)
    };
    let unknown = office.act(ANA, &with(Some(9), 1));
    assert_eq!(wrong(unknown)[0].0, "client_level_id");
    // Something more is fine. After that it stays.
    assert_eq!(refused(&office, &with(Some(1), 1)), None);
    for level in [None, Some(2)] {
        let change = with(level, 2);
        assert_eq!(refused(&office, &change), Some(ProblemCode::InUse));
    }
    assert_eq!(refused(&office, &with(Some(1), 2)), None);
    let products: Products = read(office.look::<ListProducts>(ANA));
    assert_eq!(products.items[0].digital, Digital::Mixed);
}
