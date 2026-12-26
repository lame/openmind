//! Shares of an amount, with no cent lost or made.

use std::cmp::Reverse;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::money::Cents;

/// Hundredths of a percent, from 0 to 10,000.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(try_from = "u16", into = "u16")]
pub struct Bps(u16);

impl TryFrom<u16> for Bps {
    type Error = ShareError;

    fn try_from(bps: u16) -> Result<Self, ShareError> {
        Self::new(bps)
    }
}

impl From<Bps> for u16 {
    fn from(bps: Bps) -> Self {
        bps.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareError {
    /// More than the whole.
    OverTheWhole,
    /// No part has any weight, so there is nobody to give the amount to.
    NoWeight,
}

impl fmt::Display for ShareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OverTheWhole => "a share is at most 100%",
            Self::NoWeight => "no part has any weight",
        })
    }
}

impl std::error::Error for ShareError {}

impl Bps {
    pub const WHOLE: Self = Self(10_000);

    pub fn new(bps: u16) -> Result<Self, ShareError> {
        if bps > Self::WHOLE.0 {
            return Err(ShareError::OverTheWhole);
        }
        Ok(Self(bps))
    }

    pub fn get(self) -> u16 {
        self.0
    }
}

/// How a share that is not a whole cent is rounded. It looks at the size only, so the share of a
/// refund is the same number of cents as the share of the sale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    HalfUp,
    Down,
}

impl Cents {
    #[must_use]
    pub fn share(self, bps: Bps, rounding: Rounding) -> Self {
        let whole = i128::from(Bps::WHOLE.get());
        let nudge = match rounding {
            Rounding::HalfUp => whole / 2,
            Rounding::Down => 0,
        };
        let size = i128::from(self.get())
            .abs()
            .saturating_mul(i128::from(bps.get()))
            .saturating_add(nudge)
            / 10_000;
        self.with_size(size)
    }

    /// The share of `part` in `whole`, rounded half up. All of it when the part is the whole or
    /// more, or when there is no whole. As the part grows the share never shrinks, so what was
    /// given so far can be taken off the next share, and the last one gets the rest.
    #[must_use]
    pub fn portion(self, part: u64, whole: u64) -> Self {
        if part >= whole {
            return self;
        }
        let whole = i128::from(whole);
        let doubled = i128::from(self.get())
            .abs()
            .saturating_mul(i128::from(part))
            .saturating_mul(2)
            .saturating_add(whole);
        let size = doubled.checked_div(whole.saturating_mul(2)).unwrap_or(0);
        self.with_size(size)
    }

    /// An amount no larger than this one, with the same sign.
    fn with_size(self, size: i128) -> Self {
        let signed = size.saturating_mul(i128::from(self.get().signum()));
        i64::try_from(signed)
            .ok()
            .and_then(|cents| Self::new(cents).ok())
            .unwrap_or(self)
    }
}

/// Splits an amount by weight. Each part gets its whole cents, and the cents left over go to the
/// largest fractions first, then to the earlier part. The parts always add up to the total.
pub fn allocate(total: Cents, weights: &[u32]) -> Result<Vec<Cents>, ShareError> {
    let sum: i128 = weights.iter().map(|weight| i128::from(*weight)).sum();
    let size = i128::from(total.get()).abs();
    let mut parts = Vec::with_capacity(weights.len());
    for (place, weight) in weights.iter().enumerate() {
        let shared = size.saturating_mul(i128::from(*weight));
        let whole = shared.checked_div(sum).ok_or(ShareError::NoWeight)?;
        let fraction = shared.checked_rem(sum).ok_or(ShareError::NoWeight)?;
        parts.push((place, whole, fraction));
    }
    if parts.is_empty() {
        return Err(ShareError::NoWeight);
    }
    let given: i128 = parts.iter().map(|(_, whole, _)| whole).sum();
    let left = usize::try_from(size.saturating_sub(given)).unwrap_or(0);
    parts.sort_unstable_by_key(|(place, _, fraction)| (Reverse(*fraction), *place));
    for (_, whole, _) in parts.iter_mut().take(left) {
        *whole = whole.saturating_add(1);
    }
    parts.sort_unstable_by_key(|(place, _, _)| *place);
    Ok(parts
        .into_iter()
        .map(|(_, whole, _)| total.with_size(whole))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn cents(amount: i64) -> Cents {
        Cents::new(amount).unwrap()
    }

    fn split(total: i64, weights: &[u32]) -> Vec<i64> {
        let parts = allocate(cents(total), weights).unwrap();
        parts.into_iter().map(Cents::get).collect()
    }

    #[test]
    fn a_share_rounds_as_asked_and_the_same_way_for_a_refund() {
        let bps = |n| Bps::new(n).unwrap();
        for (amount, share, half_up, down) in [
            (10_000, 250, 250, 250),
            (1_999, 5_000, 1_000, 999),
            (-1_999, 5_000, -1_000, -999),
            (1, 4_999, 0, 0),
            (7, 10_000, 7, 7),
        ] {
            let amount = cents(amount);
            assert_eq!(amount.share(bps(share), Rounding::HalfUp), cents(half_up));
            assert_eq!(amount.share(bps(share), Rounding::Down), cents(down));
        }
        assert_eq!(Bps::new(10_001), Err(ShareError::OverTheWhole));
    }

    #[test]
    fn cents_left_over_go_to_the_largest_fraction_then_the_earlier_part() {
        assert_eq!(split(100, &[1, 1, 1]), [34, 33, 33]);
        assert_eq!(split(-100, &[1, 1, 1]), [-34, -33, -33]);
        assert_eq!(split(10, &[1, 5]), [2, 8]);
        assert_eq!(split(5, &[0, 3]), [0, 5]);
        assert_eq!(split(0, &[2, 3]), [0, 0]);
    }

    #[test]
    fn nobody_to_give_to_is_refused() {
        assert_eq!(allocate(cents(5), &[]), Err(ShareError::NoWeight));
        assert_eq!(allocate(cents(5), &[0, 0]), Err(ShareError::NoWeight));
    }

    #[test]
    fn the_parts_add_up_and_each_is_within_a_cent() {
        proptest!(|(total in -Cents::MAX.get()..=Cents::MAX.get(), weights in prop::collection::vec(any::<u32>(), 1..20))| {
            prop_assume!(weights.iter().any(|weight| *weight > 0));
            let parts = split(total, &weights);
            prop_assert_eq!(parts.iter().sum::<i64>(), total);
            let sum: i128 = weights.iter().map(|weight| i128::from(*weight)).sum();
            for (part, weight) in parts.iter().zip(&weights) {
                let exact = i128::from(total).saturating_mul(i128::from(*weight));
                let given = i128::from(*part).saturating_mul(sum);
                prop_assert!(given.abs_diff(exact) < sum.unsigned_abs());
            }
        });
    }

    #[test]
    fn shares_of_what_is_left_use_up_the_amount() {
        for (part, whole, expected) in [(1, 3, 33), (1, 2, 50), (1, 8, 13), (0, 4, 0), (4, 4, 100)]
        {
            assert_eq!(cents(100).portion(part, whole), cents(expected));
            assert_eq!(cents(-100).portion(part, whole), cents(-expected));
        }
        assert_eq!(cents(100).portion(0, 0), cents(100));
        proptest!(|(total in 0..=Cents::MAX.get(), count in 1_u64..60)| {
            let mut left = cents(total);
            for uses_left in (1..=count).rev() {
                let share = left.portion(1, uses_left);
                prop_assert!((0..=left.get()).contains(&share.get()));
                left = left.minus(share).unwrap();
            }
            prop_assert_eq!(left.get(), 0);
        });
    }

    #[test]
    fn a_share_is_never_more_than_the_whole() {
        proptest!(|(total in -Cents::MAX.get()..=Cents::MAX.get(), bps in 0_u16..=10_000)| {
            let share = cents(total).share(Bps::new(bps).unwrap(), Rounding::HalfUp);
            prop_assert!(share.get().abs() <= total.abs());
        });
    }
}
