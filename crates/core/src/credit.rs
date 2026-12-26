//! Money that a merchant owes a client, for them to spend there.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::money::{AmountError, Cents};

/// Why the credit of a client changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CreditReason {
    Spent,
    Refund,
    /// Staff gave it for nothing, or took it back.
    Given,
    GiftCard,
    Import,
    /// They brought a friend.
    Referral,
}

/// A card is asked for at least this much next to credit, in the smallest unit of the currency.
/// Stripe takes no smaller payments, and where its line lies depends on the currency. For most this
/// is above it.
const LEAST_BY_CARD: i64 = 100;

/// What credit pays of a total, and what is left for the card. If only a few cents would be left,
/// credit pays a little less, because no card could pay them.
pub fn split_total(total: Cents, credit: Cents) -> Result<(Cents, Cents), AmountError> {
    if credit >= total {
        return Ok((total, Cents::ZERO));
    }
    let rest = total.minus(credit.max(Cents::ZERO))?;
    let rest = rest.max(Cents::new(LEAST_BY_CARD)?).min(total);
    Ok((total.minus(rest)?, rest))
}

/// The part of a card payment that is for goods. Credit pays the goods first, and then tax and tips.
pub fn goods_by_card(goods: Cents, credit: Cents) -> Result<Cents, AmountError> {
    Ok(goods.minus(credit)?.max(Cents::ZERO))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cents(amount: i64) -> Cents {
        Cents::new(amount).unwrap()
    }

    #[test]
    fn credit_pays_what_it_can_and_never_more_than_the_total() {
        let split = |total, credit| {
            let (used, rest) = split_total(cents(total), cents(credit)).unwrap();
            (used.get(), rest.get())
        };
        assert_eq!(split(1_000, 300), (300, 700));
        assert_eq!(split(1_000, 1_000), (1_000, 0));
        assert_eq!(split(1_000, 5_000), (1_000, 0));
        assert_eq!(split(1_000, 0), (0, 1_000));
        assert_eq!(split(0, 500), (0, 0));
        assert_eq!(split(0, 0), (0, 0));
    }

    #[test]
    fn a_card_is_never_asked_for_a_few_cents() {
        let split = |total, credit| split_total(cents(total), cents(credit)).unwrap();
        assert_eq!(split(5_000, 4_980), (cents(4_900), cents(100)));
        assert_eq!(split(5_000, 4_900), (cents(4_900), cents(100)));
        assert_eq!(split(80, 79), (cents(0), cents(80)));
    }

    #[test]
    fn credit_pays_the_goods_first() {
        let by_card = |credit| goods_by_card(cents(1_000), cents(credit)).unwrap();
        assert_eq!(by_card(300).get(), 700);
        assert_eq!(by_card(1_050).get(), 0);
    }
}
