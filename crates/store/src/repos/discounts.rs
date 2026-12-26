//! Codes that make a sale cheaper.

use std::num::NonZeroU32;

use openmind_core::discount::DiscountCode;
use openmind_core::id::{Discount, Id, Merchant, Order, Person};
use openmind_core::money::Cents;
use openmind_core::order::Discount as Off;
use openmind_core::split::Bps;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::discounts::{DiscountRepo, DiscountRow};

use super::SqlRepos;
use crate::columns::{at, first, maybe_at, maybe_time, number, parsed, saved, time};

macro_rules! discounts {
    ($rest:literal) => {
        concat!(
            "SELECT d.discount_id, d.merchant_id, d.code, d.kind, d.value, d.from_at, d.until_at,
               d.max_uses, d.per_person, d.version,
               (SELECT count(*) FROM discount_uses AS u JOIN orders AS o USING (order_id)
                WHERE u.discount_id = d.discount_id AND o.state <> 'void') AS used
             FROM discounts AS d ",
            $rest
        )
    };
}

pub(super) fn off(row: &dyn Row) -> Result<Off, DbFault> {
    let column = "value";
    if row.text("kind")? == "amount" {
        return Ok(Off::Amount(crate::columns::cents(row, column)?));
    }
    let bps = Bps::new(number(row, column)?);
    Ok(Off::Percent(bps.map_err(|_| DbFault::Corrupt { column })?))
}

fn most(row: &dyn Row, column: &'static str) -> Result<Option<NonZeroU32>, DbFault> {
    let most = row.maybe_int(column)?;
    most.map(|most| {
        let most = u32::try_from(most).ok().and_then(NonZeroU32::new);
        most.ok_or(DbFault::Corrupt { column })
    })
    .transpose()
}

fn discount(row: &dyn Row) -> Result<(DiscountRow, u32), DbFault> {
    let found = DiscountRow {
        id: parsed(row, "discount_id")?,
        merchant: parsed(row, "merchant_id")?,
        code: parsed(row, "code")?,
        off: off(row)?,
        from: time(row, "from_at")?,
        until: maybe_time(row, "until_at")?,
        most: most(row, "max_uses")?,
        most_each: most(row, "per_person")?,
        version: number(row, "version")?,
    };
    Ok((found, number(row, "used")?))
}

pub(super) fn off_values(off: Off) -> [SqlValue; 2] {
    match off {
        Off::Percent(bps) => ["percent".into(), i64::from(bps.get()).into()],
        Off::Amount(amount) => ["amount".into(), amount.get().into()],
    }
}

fn limit(most: Option<NonZeroU32>) -> SqlValue {
    most.map(|most| i64::from(most.get())).into()
}

impl<S: Sql> DiscountRepo for SqlRepos<'_, S> {
    fn all(&self) -> Result<Vec<(DiscountRow, u32)>, DbFault> {
        let sql = discounts!("ORDER BY d.from_at DESC, d.discount_id");
        self.0.rows(sql, &[], discount)
    }

    fn get(&self, id: &Id<Discount>) -> Result<Option<DiscountRow>, DbFault> {
        let sql = discounts!("WHERE d.discount_id = ?");
        let found = self.0.rows(sql, &[id.as_str().into()], discount)?;
        Ok(first(found).map(|(row, _)| row))
    }

    fn by_code(
        &self,
        merchant: &Id<Merchant>,
        code: &DiscountCode,
    ) -> Result<Option<DiscountRow>, DbFault> {
        let sql = discounts!("WHERE d.merchant_id = ? AND d.code = ?");
        let given = [merchant.as_str().into(), code.as_str().into()];
        Ok(first(self.0.rows(sql, &given, discount)?).map(|(row, _)| row))
    }

    fn add(&self, row: &DiscountRow) -> Result<(), DbFault> {
        let [kind, value] = off_values(row.off);
        self.0.run(
            "INSERT INTO discounts (discount_id, merchant_id, code, kind, value, from_at, until_at,
               max_uses, per_person, version) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.merchant.as_str().into(),
                row.code.as_str().into(),
                kind,
                value,
                at(row.from),
                maybe_at(row.until),
                limit(row.most),
                limit(row.most_each),
                i64::from(row.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change(&self, row: &DiscountRow) -> Result<Saved, DbFault> {
        let [kind, value] = off_values(row.off);
        let changed = self.0.run(
            "UPDATE discounts SET code = ?, kind = ?, value = ?, from_at = ?, until_at = ?,
               max_uses = ?, per_person = ?, version = version + 1
             WHERE discount_id = ? AND version = ?",
            &[
                row.code.as_str().into(),
                kind,
                value,
                at(row.from),
                maybe_at(row.until),
                limit(row.most),
                limit(row.most_each),
                row.id.as_str().into(),
                i64::from(row.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn uses(&self, id: &Id<Discount>, buyer: Option<&Id<Person>>) -> Result<(u32, u32), DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS used, count(*) FILTER (WHERE u.person_id = ?) AS used_by_buyer
             FROM discount_uses AS u JOIN orders AS o USING (order_id)
             WHERE u.discount_id = ? AND o.state <> 'void'",
            &[buyer.map(Id::as_str).into(), id.as_str().into()],
            |row| Ok((number(row, "used")?, number(row, "used_by_buyer")?)),
        )?;
        Ok(first(found).unwrap_or_default())
    }

    fn add_use(
        &self,
        id: &Id<Discount>,
        order: &Id<Order>,
        buyer: Option<&Id<Person>>,
        amount: Cents,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO discount_uses (discount_id, order_id, person_id, amount_cents)
             VALUES (?, ?, ?, ?)",
            &[
                id.as_str().into(),
                order.as_str().into(),
                buyer.map(Id::as_str).into(),
                amount.get().into(),
            ],
        )?;
        Ok(())
    }
}
