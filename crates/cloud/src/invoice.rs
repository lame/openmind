//! What a company's use comes to. Every price and cost is data with a day it begins on, and a use
//! without one is an error, never free.

use std::collections::BTreeMap;

use jiff::civil::Date;
use openmind_core::money::{AmountError, Cents};
use serde::{Deserialize, Serialize};

use crate::words::words;

/// What is counted. The words are those of `usage_days`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Meter {
    Requests,
    Emails,
    VideoMinutesStored,
    VideoMinutesWatched,
    LiveMinutes,
    Push,
    FileMb,
    DatabaseMb,
    RowsRead,
    RowsWritten,
    ObjectSeconds,
    CpuMs,
    Hostnames,
    Sms,
}

words! {
    Meter {
        Requests = "requests",
        Emails = "emails",
        VideoMinutesStored = "video_minutes_stored",
        VideoMinutesWatched = "video_minutes_watched",
        LiveMinutes = "live_minutes",
        Push = "push",
        FileMb = "file_mb",
        DatabaseMb = "database_mb",
        RowsRead = "rows_read",
        RowsWritten = "rows_written",
        ObjectSeconds = "object_seconds",
        CpuMs = "cpu_ms",
        Hostnames = "hostnames",
        Sms = "sms",
    }; read
}

/// For 1,000 units, in millionths of a dollar, from a day on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    pub meter: Meter,
    pub from_on: Date,
    pub micros_per_thousand: u64,
}

/// Of one studio on one day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Use {
    pub on: Date,
    pub meter: Meter,
    pub amount: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terms {
    /// For the month, whatever is used.
    pub monthly: Cents,
    pub prices: Vec<Rate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub meter: Meter,
    pub amount: u64,
    pub price: Cents,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invoice {
    pub lines: Vec<Line>,
    pub cost: Cents,
    pub total: Cents,
    /// It is below what it costs us, so a person looks before it goes out.
    pub is_held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvoiceFault {
    /// Nobody said what this is on that day.
    NoRate(Meter, Date),
    TooLarge,
}

impl InvoiceFault {
    pub fn word(self) -> &'static str {
        match self {
            Self::NoRate(_, _) => "no_rate",
            Self::TooLarge => "too_large",
        }
    }
}

impl From<AmountError> for InvoiceFault {
    fn from(_: AmountError) -> Self {
        Self::TooLarge
    }
}

/// Units times millionths of a dollar for each 1,000 of them, in one cent.
const PER_CENT: u128 = 10_000_000;

fn rate_on(rates: &[Rate], meter: Meter, on: Date) -> Result<u64, InvoiceFault> {
    let known = rates.iter().filter(|rate| rate.meter == meter);
    let begun = known.filter(|rate| rate.from_on <= on);
    let newest = begun.max_by_key(|rate| rate.from_on);
    let newest = newest.ok_or(InvoiceFault::NoRate(meter, on))?;
    Ok(newest.micros_per_thousand)
}

/// Rounded up once for each meter, and not for each day.
fn priced(uses: &[Use], rates: &[Rate]) -> Result<Vec<Line>, InvoiceFault> {
    let mut sums: BTreeMap<Meter, (u64, u128)> = BTreeMap::new();
    for one in uses {
        let rate = rate_on(rates, one.meter, one.on)?;
        let price = u128::from(one.amount).checked_mul(u128::from(rate));
        let (amount, sum) = sums.entry(one.meter).or_default();
        *amount = amount
            .checked_add(one.amount)
            .ok_or(InvoiceFault::TooLarge)?;
        *sum = price
            .and_then(|price| sum.checked_add(price))
            .ok_or(InvoiceFault::TooLarge)?;
    }
    let lines = sums.into_iter().map(|(meter, (amount, sum))| {
        let cents = i64::try_from(sum.div_ceil(PER_CENT)).map_err(|_| InvoiceFault::TooLarge)?;
        Ok(Line {
            meter,
            amount,
            price: Cents::new(cents)?,
        })
    });
    lines.collect()
}

fn sum(lines: &[Line]) -> Result<Cents, AmountError> {
    Cents::sum(lines.iter().map(|line| line.price))
}

/// A month so far. `paid_before` is what earlier parts of the same month came to.
pub fn invoice(
    uses: &[Use],
    terms: &Terms,
    costs: &[Rate],
    paid_before: Cents,
) -> Result<Invoice, InvoiceFault> {
    let lines = priced(uses, &terms.prices)?;
    let cost = sum(&priced(uses, costs)?)?;
    let whole = sum(&lines)?.plus(terms.monthly)?;
    Ok(Invoice {
        is_held: whole < cost,
        total: whole.minus(paid_before)?.max(Cents::ZERO),
        lines,
        cost,
    })
}

/// Whether large use is charged now, and not at the end of the month.
pub fn is_charged_now(open: Cents, our_limit: Cents, owner_limit: Option<Cents>) -> bool {
    open >= owner_limit.map_or(our_limit, |own| own.min(our_limit))
}

/// Whether a provider's bill is not what our meters say it should be. Then no invoice goes out before
/// a person has looked. A cent for each line is only rounding.
pub fn differs_from_meters(bill: Cents, metered: Cents, lines: u32) -> Result<bool, AmountError> {
    Ok(bill.minus(metered)?.size() > u64::from(lines))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn cents(amount: i64) -> Cents {
        Cents::new(amount).unwrap()
    }

    fn rate(meter: Meter, day: i8, micros_per_thousand: u64) -> Rate {
        Rate {
            meter,
            from_on: date(2027, 1, day),
            micros_per_thousand,
        }
    }

    fn used(meter: Meter, day: i8, amount: u64) -> Use {
        Use {
            on: date(2027, 1, day),
            meter,
            amount,
        }
    }

    /// Made-up numbers.
    fn terms() -> Terms {
        Terms {
            monthly: cents(1000),
            prices: vec![
                rate(Meter::Emails, 1, 500_000),
                rate(Meter::Emails, 16, 800_000),
                rate(Meter::Requests, 1, 1_000),
            ],
        }
    }

    fn costs() -> Vec<Rate> {
        vec![
            rate(Meter::Emails, 1, 400_000),
            rate(Meter::Requests, 1, 900),
        ]
    }

    #[test]
    fn a_month_with_a_new_price_is_what_a_hand_calculation_says() {
        let uses = [
            // 2,000 at $0.50 and 1,001 at $0.80 for each 1,000: $1.00 and $0.8008.
            used(Meter::Emails, 15, 2_000),
            used(Meter::Emails, 16, 1_001),
            // $0.000003, which is a cent.
            used(Meter::Requests, 2, 3),
        ];
        let made = invoice(&uses, &terms(), &costs(), Cents::ZERO).unwrap();
        let prices: Vec<_> = made.lines.iter().map(|line| line.price.get()).collect();
        assert_eq!(prices, [1, 181]);
        // 3,001 emails at $0.40 are $1.2004.
        assert_eq!((made.cost, made.total), (cents(122), cents(1182)));
        assert!(!made.is_held);
        let rest = invoice(&uses, &terms(), &costs(), cents(182)).unwrap();
        assert_eq!(rest.total, cents(1000));
        let nothing = invoice(&uses, &terms(), &costs(), cents(5000)).unwrap();
        assert_eq!(nothing.total, Cents::ZERO);
    }

    #[test]
    fn use_that_nobody_priced_is_never_free() {
        let uses = [used(Meter::Sms, 1, 1)];
        let missing = Err(InvoiceFault::NoRate(Meter::Sms, date(2027, 1, 1)));
        assert_eq!(invoice(&uses, &terms(), &costs(), Cents::ZERO), missing);
        let huge = [
            used(Meter::Emails, 1, u64::MAX),
            used(Meter::Emails, 1, u64::MAX),
        ];
        let too_large = invoice(&huge, &terms(), &costs(), Cents::ZERO);
        assert_eq!(too_large, Err(InvoiceFault::TooLarge));
    }

    #[test]
    fn an_invoice_below_its_cost_is_held() {
        let low = Terms {
            monthly: Cents::ZERO,
            prices: vec![rate(Meter::Emails, 1, 100_000)],
        };
        let uses = [used(Meter::Emails, 3, 10_000)];
        let made = invoice(&uses, &low, &costs(), Cents::ZERO).unwrap();
        assert!(made.is_held);
        // What was paid before does not make a good month look bad.
        let paid = invoice(&uses, &terms(), &costs(), cents(1400)).unwrap();
        assert!(!paid.is_held);
    }

    #[test]
    fn the_lower_limit_counts_and_another_bill_is_noticed() {
        assert!(is_charged_now(cents(500), cents(5000), Some(cents(500))));
        assert!(!is_charged_now(cents(499), cents(5000), Some(cents(500))));
        assert!(is_charged_now(cents(5000), cents(5000), Some(cents(9000))));
        for (bill, differs) in [(96, true), (97, false), (103, false), (104, true)] {
            let found = differs_from_meters(cents(bill), cents(100), 3);
            assert_eq!(found, Ok(differs), "{bill}");
        }
    }
}
