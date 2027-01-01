//! What a studio lets its desk do without a manager.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::books::SoldAs;
use crate::money::{AmountError, Cents};
use crate::order::PricedOrder;
use crate::split::{Bps, Rounding};

/// What a studio decides about it. Read from what is stored, so a field that is missing there has
/// its usual value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct DeskPolicy {
    /// The most that the desk takes off a sale by hand, in hundredths of a percent: 2000 is 20%.
    /// More takes someone who may give passes away.
    #[schemars(range(min = 0, max = 10000))]
    pub discount_most: u16,
}

impl Default for DeskPolicy {
    fn default() -> Self {
        Self {
            discount_most: 2_000,
        }
    }
}

impl DeskPolicy {
    pub fn is_sound(self) -> bool {
        Bps::new(self.discount_most).is_ok()
    }

    /// Whether the desk may take this much off by itself. A gift card has no discount, so it does
    /// not make the rest of the sale look larger.
    pub fn allows(self, order: &PricedOrder) -> Result<bool, AmountError> {
        let goods = order.lines.iter();
        let goods = goods.filter(|line| line.sold != SoldAs::GiftCard);
        let goods = Cents::sum(goods.map(|line| line.subtotal))?;
        let most = Bps::new(self.discount_most).map(|most| goods.share(most, Rounding::HalfUp));
        Ok(order.discount == Cents::ZERO || most.is_ok_and(|most| order.discount <= most))
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::*;
    use crate::order::{Discount, LineAsk, OrderAsk, TaxMode, TaxRate, price_order};

    fn cents(amount: i64) -> Cents {
        Cents::new(amount).unwrap()
    }

    fn allows(policy: DeskPolicy, lines: &[(SoldAs, i64)], discount: Discount) -> bool {
        let lines = lines.iter().map(|&(sold, unit)| LineAsk {
            sold,
            unit: cents(unit),
            quantity: NonZeroU32::MIN,
            tax: TaxRate::NONE,
        });
        let order = price_order(&OrderAsk {
            lines: lines.collect(),
            discount: Some(discount),
            tax: TaxMode::None,
            tip: cents(100_000),
        });
        policy.allows(&order.unwrap()).unwrap()
    }

    #[test]
    fn a_fifth_is_the_most_unless_a_studio_says_otherwise() {
        let usual = DeskPolicy::default();
        let pass = [(SoldAs::Classes, 10_000)];
        let percent = |bps| Discount::Percent(Bps::new(bps).unwrap());
        for (discount, allowed) in [
            (percent(2_000), true),
            (percent(2_001), false),
            (Discount::Amount(cents(2_000)), true),
            (Discount::Amount(cents(2_001)), false),
            (Discount::Amount(cents(9_999)), false),
        ] {
            assert_eq!(allows(usual, &pass, discount), allowed, "{discount:?}");
        }
        let none = DeskPolicy { discount_most: 0 };
        assert!(!allows(none, &pass, Discount::Amount(cents(1))));
        let all = DeskPolicy {
            discount_most: 10_000,
        };
        assert!(allows(all, &pass, Discount::Amount(cents(10_000))));
    }

    #[test]
    fn a_gift_card_beside_it_allows_no_more() {
        let both = [(SoldAs::GiftCard, 100_000), (SoldAs::Classes, 10_000)];
        let usual = DeskPolicy::default();
        assert!(!allows(usual, &both, Discount::Amount(cents(9_999))));
        assert!(allows(usual, &both, Discount::Amount(cents(2_000))));
    }

    #[test]
    fn what_is_stored_may_be_older_than_a_field() {
        let stored: DeskPolicy = serde_json::from_str("{}").unwrap();
        assert_eq!(stored, DeskPolicy::default());
        let sound = |discount_most| DeskPolicy { discount_most }.is_sound();
        assert_eq!(
            [sound(0), sound(10_000), sound(10_001)],
            [true, true, false]
        );
    }
}
