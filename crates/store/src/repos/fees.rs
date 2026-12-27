//! Fees for late cancels and missed visits.

use jiff::Timestamp;
use openmind_core::booking::policy::FeeReason;
use openmind_core::id::{Booking, Id, Merchant, Product};
use openmind_core::money::Cents;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::fees::{AgreementRow, DueFeeRow, FeeRepo};

use super::SqlRepos;
use crate::columns::{at, cents, chosen, first, maybe_cents, parsed, time, word};

fn agreement(row: &dyn Row) -> Result<AgreementRow, DbFault> {
    Ok(AgreementRow {
        booking: parsed(row, "booking_id")?,
        person: parsed(row, "person_id")?,
        late_cancel: maybe_cents(row, "late_cancel_cents")?,
        no_show: maybe_cents(row, "no_show_cents")?,
        at: time(row, "agreed_at")?,
    })
}

fn due(row: &dyn Row) -> Result<DueFeeRow, DbFault> {
    Ok(DueFeeRow {
        booking: parsed(row, "booking_id")?,
        reason: chosen(row, "reason")?,
        amount: cents(row, "amount_cents")?,
        due_at: time(row, "due_at")?,
    })
}

impl<S: Sql> FeeRepo for SqlRepos<'_, S> {
    fn agree(&self, row: &AgreementRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT OR REPLACE INTO fee_agreements
               (booking_id, person_id, late_cancel_cents, no_show_cents, agreed_at)
             VALUES (?, ?, ?, ?, ?)",
            &[
                row.booking.as_str().into(),
                row.person.as_str().into(),
                row.late_cancel.map(Cents::get).into(),
                row.no_show.map(Cents::get).into(),
                at(row.at),
            ],
        )?;
        Ok(())
    }

    fn agreement(&self, booking: &Id<Booking>) -> Result<Option<AgreementRow>, DbFault> {
        let sql = "SELECT * FROM fee_agreements WHERE booking_id = ?";
        Ok(first(self.0.rows(
            sql,
            &[booking.as_str().into()],
            agreement,
        )?))
    }

    fn owe(&self, row: &DueFeeRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT OR REPLACE INTO fees_due (booking_id, reason, amount_cents, due_at)
             VALUES (?, ?, ?, ?)",
            &[
                row.booking.as_str().into(),
                word(&row.reason)?,
                row.amount.get().into(),
                at(row.due_at),
            ],
        )?;
        Ok(())
    }

    fn waits(&self, booking: &Id<Booking>) -> Result<Option<DueFeeRow>, DbFault> {
        let sql = "SELECT * FROM fees_due WHERE booking_id = ?";
        Ok(first(self.0.rows(sql, &[booking.as_str().into()], due)?))
    }

    fn forget(&self, booking: &Id<Booking>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM fees_due WHERE booking_id = ?",
            &[booking.as_str().into()],
        )?;
        Ok(())
    }

    fn due(&self, now: Timestamp, most: u32) -> Result<Vec<DueFeeRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM fees_due WHERE due_at <= ? ORDER BY due_at, booking_id LIMIT ?",
            &[at(now), i64::from(most).into()],
            due,
        )
    }

    fn product(
        &self,
        merchant: &Id<Merchant>,
        reason: FeeReason,
    ) -> Result<Option<Id<Product>>, DbFault> {
        let found = self.0.rows(
            "SELECT product_id FROM fee_products WHERE merchant_id = ? AND reason = ?",
            &[merchant.as_str().into(), word(&reason)?],
            |row| parsed(row, "product_id"),
        )?;
        Ok(first(found))
    }

    fn set_product(
        &self,
        merchant: &Id<Merchant>,
        reason: FeeReason,
        product: &Id<Product>,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO fee_products (merchant_id, reason, product_id) VALUES (?, ?, ?)",
            &[
                merchant.as_str().into(),
                word(&reason)?,
                product.as_str().into(),
            ],
        )?;
        Ok(())
    }
}
