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

/// One change of the credit of a client, in the order they came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    /// Below zero when it went.
    pub amount: Cents,
    pub reason: CreditReason,
    /// How much of it came from money that a bank took back since.
    pub doubtful: Cents,
}

/// What stands still of what a client has. Spending takes what is certain first. What staff take away
/// takes what is doubtful first, because that is how they write it off.
pub fn standing_still(moves: &[Moved]) -> Result<Cents, AmountError> {
    let (mut certain, mut doubtful) = (Cents::ZERO, Cents::ZERO);
    for one in moves {
        if one.amount >= Cents::ZERO {
            let part = one.doubtful.min(one.amount);
            doubtful = doubtful.plus(part)?;
            certain = certain.plus(one.amount.minus(part)?)?;
            continue;
        }
        let gone = one.amount.negated();
        let (first, then) = if one.reason == CreditReason::Given {
            (&mut doubtful, &mut certain)
        } else {
            (&mut certain, &mut doubtful)
        };
        let of_first = gone.min(*first);
        *first = first.minus(of_first)?;
        *then = then.minus(gone.minus(of_first)?)?.max(Cents::ZERO);
    }
    Ok(doubtful)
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
    fn only_what_is_still_there_of_doubtful_credit_stands_still() {
        use CreditReason::{GiftCard, Given, Refund, Spent};
        let still = |moves: &[(i64, CreditReason, i64)]| {
            let moves = moves.iter().map(|&(amount, reason, doubtful)| Moved {
                amount: cents(amount),
                reason,
                doubtful: cents(doubtful),
            });
            standing_still(&moves.collect::<Vec<_>>()).unwrap().get()
        };
        let card = (5_000, GiftCard, 5_000);
        assert_eq!(still(&[]), 0);
        assert_eq!(still(&[card, (700, Given, 0)]), 5_000);
        // What came after it was spent, or was written off, is good.
        assert_eq!(still(&[card, (-5_000, Spent, 0), (3_000, Refund, 0)]), 0);
        assert_eq!(still(&[card, (-5_000, Given, 0), (2_000, Given, 0)]), 0);
        // Spending takes the rest first, before and after.
        assert_eq!(still(&[(700, Given, 0), card, (-700, Spent, 0)]), 5_000);
        assert_eq!(still(&[(700, Given, 0), card, (-1_000, Spent, 0)]), 4_700);
        // Writing off takes what is doubtful first.
        assert_eq!(still(&[(700, Given, 0), card, (-1_000, Given, 0)]), 4_000);
        // Only a part of it was taken back.
        assert_eq!(still(&[(5_000, GiftCard, 100)]), 100);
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
