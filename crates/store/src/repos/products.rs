//! What is sold, for how much, and with what tax.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::products::{CoverageLine, ProductCopy};
use openmind_core::id::{Id, Price as PriceKind, Product, TaxRate as TaxRateKind};
use openmind_core::order::TaxRate;
use openmind_core::product::{Audience, Price, ProductTerms};
use openmind_core::tax::RateDays;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::products::{Named, PriceRow, ProductRepo, ProductRow, TaxRateRow};

use super::SqlRepos;
use crate::columns::{
    as_json, at, cents, chosen, first, json, maybe_at, maybe_parsed, maybe_time, number, parsed,
    saved, time, word,
};

fn product(row: &dyn Row) -> Result<ProductRow, DbFault> {
    Ok(ProductRow {
        id: parsed(row, "product_id")?,
        merchant: parsed(row, "merchant_id")?,
        terms: json(row, "terms_json")?,
        copy: json(row, "copy_json")?,
        digital: chosen(row, "digital")?,
        level: maybe_parsed(row, "client_level_id")?,
        tax_rate: maybe_parsed(row, "tax_rate_id")?,
        on_sale: row.int("on_sale")? != 0,
        coverage: Vec::new(),
        version: number(row, "version")?,
    })
}

fn covered(row: &dyn Row) -> Result<(Id<Product>, CoverageLine), DbFault> {
    let line = CoverageLine {
        service_id: maybe_parsed(row, "service_id")?,
        service_tag_id: maybe_parsed(row, "service_tag_id")?,
        appointment_option_id: maybe_parsed(row, "appointment_option_id")?,
        studio_id: maybe_parsed(row, "studio_id")?,
        includes_video: row.int("includes_video")? != 0,
    };
    Ok((parsed(row, "product_id")?, line))
}

fn price(row: &dyn Row) -> Result<PriceRow, DbFault> {
    let audience = match row.text("audience")?.as_str() {
        "everyone" => Audience::Everyone,
        "new_clients" => Audience::NewClients,
        "tagged" => Audience::Tagged(parsed(row, "audience_tag_id")?),
        _ => return Err(DbFault::Corrupt { column: "audience" }),
    };
    Ok(PriceRow {
        id: parsed(row, "price_id")?,
        product: parsed(row, "product_id")?,
        price: Price {
            amount: cents(row, "amount_cents")?,
            from: time(row, "from_at")?,
            until: maybe_time(row, "until_at")?,
            audience,
        },
        label: row.maybe_text("label")?,
    })
}

fn tax_rate(row: &dyn Row) -> Result<TaxRateRow, DbFault> {
    let corrupt = DbFault::Corrupt {
        column: "rate_millionths",
    };
    Ok(TaxRateRow {
        id: parsed(row, "tax_rate_id")?,
        merchant: parsed(row, "merchant_id")?,
        name: row.text("name")?,
        days: RateDays {
            rate: TaxRate::new(number(row, "rate_millionths")?).map_err(|_| corrupt)?,
            from: parsed(row, "from_on")?,
            until: maybe_parsed(row, "until_on")?,
        },
    })
}

fn maybe_id<K: openmind_core::id::Kind>(id: Option<&Id<K>>) -> SqlValue {
    id.map(Id::as_str).into()
}

impl<S: Sql> SqlRepos<'_, S> {
    fn products(&self, with_archived: bool) -> Result<Vec<ProductRow>, DbFault> {
        let which = [i64::from(with_archived).into()];
        let mut products = self.0.rows(
            "SELECT product_id, merchant_id, terms_json, copy_json, digital, client_level_id,
               tax_rate_id, on_sale, version
             FROM products WHERE archived_at IS NULL OR ? ORDER BY product_id",
            &which,
            product,
        )?;
        let lines = self.0.rows(
            "SELECT c.* FROM product_coverage c JOIN products p ON p.product_id = c.product_id
             WHERE p.archived_at IS NULL OR ? ORDER BY c.product_id, c.line",
            &which,
            covered,
        )?;
        for (id, line) in lines {
            if let Some(product) = products.iter_mut().find(|product| product.id == id) {
                product.coverage.push(line);
            }
        }
        Ok(products)
    }

    fn cover(&self, product: &ProductRow) -> Result<(), DbFault> {
        for (number, line) in (0_i64..).zip(&product.coverage) {
            self.0.run(
                "INSERT INTO product_coverage
                   (product_id, line, service_id, service_tag_id, appointment_option_id,
                    studio_id, includes_video)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
                &[
                    product.id.as_str().into(),
                    number.into(),
                    maybe_id(line.service_id.as_ref()),
                    maybe_id(line.service_tag_id.as_ref()),
                    maybe_id(line.appointment_option_id.as_ref()),
                    maybe_id(line.studio_id.as_ref()),
                    i64::from(line.includes_video).into(),
                ],
            )?;
        }
        Ok(())
    }

    fn finds(&self, sql: &'static str, values: &[SqlValue]) -> Result<bool, DbFault> {
        let found = self.0.rows(sql, values, |row| row.int("found"))?;
        Ok(found == [1])
    }
}

impl<S: Sql> ProductRepo for SqlRepos<'_, S> {
    fn all(&self) -> Result<Vec<ProductRow>, DbFault> {
        self.products(false)
    }

    fn with_archived(&self) -> Result<Vec<ProductRow>, DbFault> {
        self.products(true)
    }

    fn terms(&self, product: &Id<Product>) -> Result<Option<ProductTerms>, DbFault> {
        let terms = self.0.rows(
            "SELECT terms_json FROM products WHERE product_id = ?",
            &[product.as_str().into()],
            |row| json(row, "terms_json"),
        )?;
        Ok(first(terms))
    }

    fn add(&self, product: &ProductRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO products
               (product_id, merchant_id, kind, copy_json, terms_json, digital, client_level_id,
                tax_rate_id, on_sale, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                product.id.as_str().into(),
                product.merchant.as_str().into(),
                word(&product.terms.kind())?,
                as_json(&product.copy)?,
                as_json(&product.terms)?,
                word(&product.digital)?,
                maybe_id(product.level.as_ref()),
                maybe_id(product.tax_rate.as_ref()),
                i64::from(product.on_sale).into(),
                i64::from(product.version).into(),
            ],
        )?;
        self.cover(product)
    }

    fn change(&self, product: &ProductRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE products
             SET copy_json = ?, terms_json = ?, digital = ?, client_level_id = ?, tax_rate_id = ?,
               on_sale = ?, version = version + 1
             WHERE product_id = ? AND version = ?",
            &[
                as_json(&product.copy)?,
                as_json(&product.terms)?,
                word(&product.digital)?,
                maybe_id(product.level.as_ref()),
                maybe_id(product.tax_rate.as_ref()),
                i64::from(product.on_sale).into(),
                product.id.as_str().into(),
                i64::from(product.version).into(),
            ],
        )?;
        if saved(changed) == Saved::Yes {
            self.0.run(
                "DELETE FROM product_coverage WHERE product_id = ?",
                &[product.id.as_str().into()],
            )?;
            self.cover(product)?;
        }
        Ok(saved(changed))
    }

    fn name(&self, product: &Id<Product>) -> Result<BTreeMap<String, String>, DbFault> {
        let found = self.0.rows(
            "SELECT copy_json FROM products WHERE product_id = ?",
            &[product.as_str().into()],
            |row| json::<BTreeMap<String, ProductCopy>>(row, "copy_json"),
        )?;
        let copy = first(found).unwrap_or_default().into_iter();
        Ok(copy
            .map(|(language, copy)| (language, copy.name.as_typed().to_owned()))
            .collect())
    }

    fn tax_of(&self, product: &Id<Product>) -> Result<Option<Id<TaxRateKind>>, DbFault> {
        let found = self.0.rows(
            "SELECT tax_rate_id FROM products WHERE product_id = ?",
            &[product.as_str().into()],
            |row| maybe_parsed(row, "tax_rate_id"),
        )?;
        first(found).ok_or(DbFault::Corrupt {
            column: "product_id",
        })
    }

    fn archive(&self, product: &Id<Product>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE products SET archived_at = ?, on_sale = 0 WHERE product_id = ?",
            &[at(now), product.as_str().into()],
        )?;
        Ok(())
    }

    fn is_sold(&self, product: &Id<Product>, now: Timestamp) -> Result<bool, DbFault> {
        self.finds(
            "SELECT EXISTS (SELECT 1 FROM entitlements WHERE product_id = ?1)
               OR EXISTS (SELECT 1 FROM order_lines JOIN orders USING (order_id)
                 WHERE product_id = ?1 AND state <> 'void'
                   AND NOT (state = 'open' AND channel = 'desk' AND expires_at <= ?2))
               OR EXISTS (SELECT 1 FROM auto_email_offers JOIN auto_emails USING (studio_id, occasion)
                 WHERE product_id = ?1 AND is_on = 1)
               OR EXISTS (SELECT 1 FROM auto_email_promises WHERE product_id = ?1) AS found",
            &[product.as_str().into(), at(now)],
        )
    }

    fn is_asked_for(&self, product: &Id<Product>) -> Result<bool, DbFault> {
        self.finds(
            "SELECT EXISTS (SELECT 1 FROM appointment_options
               WHERE product_id = ?1 AND archived_at IS NULL
               UNION ALL SELECT 1 FROM appointment_staff JOIN appointment_options
                 USING (appointment_option_id)
               WHERE own_product_id = ?1 AND archived_at IS NULL) AS found",
            &[product.as_str().into()],
        )
    }

    fn is_there(&self, named: Named<'_>) -> Result<bool, DbFault> {
        match named {
            Named::Coverage(line) => self.finds(
                "SELECT (?1 IS NULL OR EXISTS
                    (SELECT 1 FROM services WHERE service_id = ?1 AND archived_at IS NULL))
                  AND (?2 IS NULL OR EXISTS
                    (SELECT 1 FROM tags
                     WHERE tag_id = ?2 AND kind = 'content' AND archived_at IS NULL))
                  AND (?3 IS NULL OR EXISTS
                    (SELECT 1 FROM appointment_options
                     WHERE appointment_option_id = ?3 AND archived_at IS NULL
                       AND (?1 IS NULL OR service_id = ?1)))
                  AND (?4 IS NULL OR EXISTS (SELECT 1 FROM studios WHERE studio_id = ?4))
                  AS found",
                &[
                    maybe_id(line.service_id.as_ref()),
                    maybe_id(line.service_tag_id.as_ref()),
                    maybe_id(line.appointment_option_id.as_ref()),
                    maybe_id(line.studio_id.as_ref()),
                ],
            ),
            Named::CourseRun(run) => self.finds(
                "SELECT EXISTS (SELECT 1 FROM course_runs
                   WHERE course_run_id = ? AND state IN ('draft', 'open')) AS found",
                &[run.as_str().into()],
            ),
            Named::RunToJoin(run, now) => self.finds(
                "SELECT EXISTS (SELECT 1 FROM course_runs
                   WHERE course_run_id = ? AND state = 'open' AND join_until_at > ?) AS found",
                &[run.as_str().into(), at(now)],
            ),
        }
    }

    fn prices(&self, now: Timestamp) -> Result<Vec<PriceRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM prices
             WHERE until_at IS NULL OR (until_at > ? AND until_at > from_at)
             ORDER BY product_id, from_at, price_id",
            &[at(now)],
            price,
        )
    }

    fn add_price(&self, row: &PriceRow) -> Result<(), DbFault> {
        let (audience, tag) = match &row.price.audience {
            Audience::Everyone => ("everyone", None),
            Audience::NewClients => ("new_clients", None),
            Audience::Tagged(tag) => ("tagged", Some(tag)),
        };
        self.0.run(
            "INSERT INTO prices
               (price_id, product_id, amount_cents, from_at, until_at, audience, audience_tag_id,
                label)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.product.as_str().into(),
                row.price.amount.get().into(),
                at(row.price.from),
                maybe_at(row.price.until),
                audience.into(),
                maybe_id(tag),
                row.label.as_deref().into(),
            ],
        )?;
        Ok(())
    }

    fn end_price(&self, price: &Id<PriceKind>, until: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE prices SET until_at = ? WHERE price_id = ?",
            &[at(until), price.as_str().into()],
        )?;
        Ok(())
    }

    fn tax_rates(&self) -> Result<Vec<TaxRateRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM tax_rates ORDER BY merchant_id, from_on, tax_rate_id",
            &[],
            tax_rate,
        )
    }

    fn add_tax_rate(&self, row: &TaxRateRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO tax_rates
               (tax_rate_id, merchant_id, name, rate_millionths, from_on, until_on)
             VALUES (?, ?, ?, ?, ?, NULL)",
            &[
                row.id.as_str().into(),
                row.merchant.as_str().into(),
                row.name.as_str().into(),
                i64::from(row.days.rate.get()).into(),
                row.days.from.to_string().as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn end_tax_rate(&self, rate: &Id<TaxRateKind>, until: Date) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE tax_rates SET until_on = ? WHERE tax_rate_id = ?",
            &[until.to_string().as_str().into(), rate.as_str().into()],
        )?;
        Ok(())
    }
}
