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
}

/// What credit pays of a total, and what is left to pay in another way.
pub fn split_total(total: Cents, credit: Cents) -> Result<(Cents, Cents), AmountError> {
    let used = total.min(credit).max(Cents::ZERO);
    Ok((used, total.minus(used)?))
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
    }

    #[test]
    fn credit_pays_the_goods_first() {
        let by_card = |credit| goods_by_card(cents(1_000), cents(credit)).unwrap();
        assert_eq!(by_card(300).get(), 700);
        assert_eq!(by_card(1_050).get(), 0);
    }
}
