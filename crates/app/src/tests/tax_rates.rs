//! Tax rates, over the real SQL. Today is January 5, 2027.

use openmind_contract::products::{
    AddTaxRate, CreateProduct, EndTaxRate, ForSale, Products, TaxRateAdded, TaxRates,
};
use openmind_core::id::{Studio, TaxRate};
use openmind_core::order::TaxMode;
use openmind_ports::repos::{Repos, Store};

use super::office::{ANA, BO, Office, wrong};
use super::products::{on_sale, shop};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::prices::ListTaxRates;
use crate::products::{ListForSale, ListProducts};

fn rate(millionths: u32, from: &str) -> AddTaxRate {
    AddTaxRate {
        rate_millionths: millionths.into(),
        from: from.parse().unwrap(),
        ..AddTaxRate::example()
    }
}

fn add(office: &Office, rate: &AddTaxRate) -> Id<TaxRate> {
    read::<TaxRateAdded>(office.act(ANA, rate)).tax_rate_id
}

fn end(office: &Office, rate: &Id<TaxRate>, until: &str) -> bool {
    let end = EndTaxRate {
        tax_rate_id: rate.clone(),
        until: until.parse().unwrap(),
    };
    office.act(ANA, &end).is_ok()
}

fn taxed(rate: &Id<TaxRate>) -> CreateProduct {
    CreateProduct {
        tax_rate_id: Some(rate.clone()),
        ..on_sale(100)
    }
}

#[test]
fn a_planned_rate_reaches_what_names_the_old_one() {
    let mut office = shop();
    let old = add(&office, &rate(80_000, "2020-01-01"));
    office.sells(&taxed(&old));
    add(&office, &rate(90_000, "2027-01-06"));
    let shown = |office: &Office| {
        let offers = office.for_sale();
        (offers[0].tax_mode, offers[0].tax_rate_millionths)
    };
    assert_eq!(shown(&office), (TaxMode::Exclusive, 80_000));
    office.passes_a_day();
    assert_eq!(shown(&office), (TaxMode::Exclusive, 90_000));
    // Not twice for one day, and not for days that are over.
    for from in ["2027-01-06", "2027-01-05"] {
        let refused = office.act(ANA, &rate(70_000, from));
        assert_eq!(wrong(refused)[0].0, "from", "{from}");
    }
}

#[test]
fn a_tax_rate_ends_today_at_the_earliest() {
    let mut office = shop();
    let city = add(&office, &rate(80_000, "2020-01-01"));
    office.sells(&taxed(&city));
    assert!(!end(&office, &city, "2027-01-04"));
    assert!(end(&office, &city, "2027-01-05"));
    assert_eq!(office.for_sale()[0].tax_rate_millionths, 80_000);
    office.passes_a_day();
    assert_eq!(office.for_sale()[0].tax_rate_millionths, 0);
    assert!(!end(&office, &city, "2027-12-31"));
    let named = office.act(ANA, &taxed(&city));
    assert_eq!(wrong(named)[0].0, "tax_rate_id");
}

#[test]
fn a_rate_belongs_to_one_merchant() {
    let office = shop();
    let city = add(&office, &rate(80_000, "2020-01-01"));
    office.studio.script(
        "INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'EUR',
           'Europe/Madrid', 'inclusive', 'live', 1, 1);",
    );
    let sold_by = |merchant, rate: &_| CreateProduct {
        merchant_id: Some(id(merchant)),
        ..taxed(rate)
    };
    let refused = office.act(ANA, &sold_by(2, &city));
    assert_eq!(wrong(refused)[0].0, "tax_rate_id");
    let there = AddTaxRate {
        merchant_id: Some(id(2)),
        ..rate(210_000, "2020-01-01")
    };
    // The same name at another merchant is another rate.
    let there = add(&office, &there);
    office.sells(&sold_by(1, &city));
    office.sells(&sold_by(2, &there));
    let offers = office.for_sale().into_iter();
    let mut shown: Vec<_> = offers
        .map(|one| (one.currency, one.tax_rate_millionths))
        .collect();
    shown.sort();
    let expected = [("EUR".to_owned(), 210_000), ("USD".to_owned(), 80_000)];
    assert_eq!(shown, expected);
    // A studio shows only what its own merchant sells. Nothing else can be bought there.
    let here = office.ask::<ListForSale>(BO, pairs(&format!("studio_id={}", id::<Studio>(1))));
    let here = read::<ForSale>(here).items.into_iter();
    assert_eq!(here.map(|one| one.currency).collect::<Vec<_>>(), ["USD"]);
    let nowhere = office.ask::<ListForSale>(BO, pairs(&format!("studio_id={}", id::<Studio>(77))));
    assert_eq!(code(nowhere), Some(ProblemCode::NotFound));
}

#[test]
fn whoever_keeps_the_books_sees_the_rates() {
    let office = shop();
    let refused = office.look::<ListTaxRates>(BO);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert!(office.give(ANA, BO, Role::Bookkeeper, None).is_ok());
    assert!(office.act(BO, &rate(80_000, "2020-01-01")).is_ok());
    let rates: TaxRates = read(office.look::<ListTaxRates>(BO));
    assert_eq!(rates.items.len(), 1);
}

#[test]
fn a_rate_and_a_price_are_named_to_the_last_digit() {
    let office = shop();
    let named = |id: &str| {
        let mut name = None;
        let mut ask = |repos: &dyn Repos| {
            name = repos.change_sets().name_of(id)?;
            Ok(())
        };
        office.studio.store.look(&mut ask).unwrap();
        name.unwrap()
    };
    for (millionths, text) in [
        (70_000, "7%"),
        (88_750, "8.875%"),
        (60_001, "6.0001%"),
        (0, "0%"),
    ] {
        let rate = AddTaxRate {
            name: text.into(),
            ..rate(millionths, "2020-01-01")
        };
        assert_eq!(
            named(add(&office, &rate).as_str()),
            format!("{text} {text}")
        );
    }
    office.sells(&on_sale(1_905));
    let products: Products = read(office.look::<ListProducts>(ANA));
    let price = &products.items[0].prices[0];
    assert!(named(price.price_id.as_str()).contains(": 19.05 USD"));
    office.studio.script(
        "INSERT INTO time_lines (time_line_id, studio_id, person_id, day, minutes, note, written_by,
           written_at)
         VALUES ('tim_00000000010000000000000000', 'stu_00000000010000000000000000',
           'per_00000000020000000000000000', '2027-01-04', 65, 'Mats',
           'per_00000000020000000000000000', 0);",
    );
    assert_eq!(named("tim_00000000010000000000000000"), "Mats: 1:05 h");
}
