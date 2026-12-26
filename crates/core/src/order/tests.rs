use proptest::prelude::*;

use super::*;

fn cents(amount: i64) -> Cents {
    Cents::new(amount).unwrap()
}

fn line(sold: SoldAs, unit: i64, quantity: u32, tax: u32) -> LineAsk {
    LineAsk {
        sold,
        unit: cents(unit),
        quantity: NonZeroU32::new(quantity).unwrap(),
        tax: TaxRate::new(tax).unwrap(),
    }
}

fn order(lines: Vec<LineAsk>) -> OrderAsk {
    OrderAsk {
        lines,
        discount: None,
        tax: TaxMode::Exclusive,
        tip: Cents::ZERO,
    }
}

#[test]
fn tax_is_added_to_the_price_or_taken_out_of_it() {
    // New York City: 8.875%.
    let mat = line(SoldAs::Retail, 4_000, 2, 88_750);
    let with = |tax| {
        let priced = price_order(&OrderAsk {
            tax,
            ..order(vec![mat])
        });
        let priced = priced.unwrap();
        (priced.tax.get(), priced.total.get())
    };
    assert_eq!(with(TaxMode::Exclusive), (710, 8_710));
    assert_eq!(with(TaxMode::Inclusive), (652, 8_000));
    assert_eq!(with(TaxMode::None), (0, 8_000));
}

#[test]
fn a_discount_is_spread_and_no_cent_is_lost() {
    let class = |unit| line(SoldAs::Classes, unit, 1, 0);
    let ask = OrderAsk {
        discount: Some(Discount::Amount(cents(100))),
        tip: cents(50),
        ..order(vec![class(1_000), class(1_000), class(1_000), class(0)])
    };
    let priced = price_order(&ask).unwrap();
    let each: Vec<_> = priced
        .lines
        .iter()
        .map(|line| line.discount.get())
        .collect();
    assert_eq!(each, [33, 34, 33, 0]);
    assert_eq!((priced.discount, priced.total), (cents(100), cents(2_950)));
}

#[test]
fn a_gift_card_has_no_discount_and_no_tax() {
    let ask = OrderAsk {
        discount: Some(Discount::Percent(Bps::new(5_000).unwrap())),
        ..order(vec![
            line(SoldAs::GiftCard, 5_000, 1, 70_000),
            line(SoldAs::Classes, 2_000, 1, 0),
        ])
    };
    let priced = price_order(&ask).unwrap();
    assert_eq!(priced.lines[0].total, cents(5_000));
    assert_eq!(priced.lines[1].total, cents(1_000));
}

#[test]
fn a_discount_is_never_more_than_the_goods() {
    let ask = OrderAsk {
        discount: Some(Discount::Amount(cents(9_999))),
        ..order(vec![line(SoldAs::Classes, 2_000, 1, 70_000)])
    };
    assert_eq!(price_order(&ask).unwrap().total, Cents::ZERO);
}

#[test]
fn orders_that_make_no_sense_are_refused() {
    let class = line(SoldAs::Classes, 2_000, 1, 0);
    assert_eq!(price_order(&order(vec![])), Err(OrderRefusal::Empty));
    let below = LineAsk {
        unit: cents(-1),
        ..class
    };
    let tip = OrderAsk {
        tip: cents(-1),
        ..order(vec![class])
    };
    for ask in [order(vec![below]), tip] {
        assert_eq!(price_order(&ask), Err(OrderRefusal::BelowZero));
    }
    let huge = order(vec![line(SoldAs::Classes, Cents::MAX.get(), 2, 0)]);
    assert_eq!(
        price_order(&huge),
        Err(OrderRefusal::Amount(AmountError::TooLarge))
    );
    assert_eq!(TaxRate::new(1_000_001), Err(NotATaxRate));
}

#[test]
fn a_code_works_in_its_time_and_up_to_its_limits() {
    let (start, end) = (Timestamp::constant(10, 0), Timestamp::constant(20, 0));
    let facts = DiscountFacts {
        from: start,
        until: Some(end),
        most: NonZeroU32::new(5),
        most_each: NonZeroU32::new(1),
        used: 4,
        used_by_buyer: 0,
    };
    assert_eq!(check_discount(&facts, start), Ok(()));
    assert_eq!(
        check_discount(&facts, Timestamp::UNIX_EPOCH),
        Err(DiscountProblem::NotYet)
    );
    assert_eq!(check_discount(&facts, end), Err(DiscountProblem::Over));
    let used_up = DiscountFacts { used: 5, ..facts };
    assert_eq!(
        check_discount(&used_up, start),
        Err(DiscountProblem::UsedUp)
    );
    let again = DiscountFacts {
        used_by_buyer: 1,
        ..facts
    };
    assert_eq!(
        check_discount(&again, start),
        Err(DiscountProblem::UsedByYou)
    );
}

#[test]
fn an_order_meets_every_event() {
    use OrderState as O;
    let row = |event| {
        [
            O::Open,
            O::AwaitingPayment,
            O::Paid,
            O::PartRefunded,
            O::Refunded,
            O::Void,
        ]
        .map(|state| state.next(event).ok())
    };
    let (paid, void) = (Some(O::Paid), Some(O::Void));
    let (part, full) = (Some(O::PartRefunded), Some(O::Refunded));
    for (event, expected) in [
        (
            OrderEvent::PaymentStarted,
            [Some(O::AwaitingPayment), None, None, None, None, None],
        ),
        (OrderEvent::Paid, [paid, paid, None, None, None, None]),
        (OrderEvent::GivenUp, [void, void, None, None, None, None]),
        (
            OrderEvent::RefundedInPart,
            [None, None, part, part, part, None],
        ),
        (
            OrderEvent::RefundedInFull,
            [None, None, full, full, None, None],
        ),
        (
            OrderEvent::NothingRefunded,
            [None, None, None, paid, paid, None],
        ),
    ] {
        assert_eq!(row(event), expected, "{event:?}");
    }
}

/// A ten-pack for $120 and $12 tax, with three visits used.
const PACK: RefundableLine = RefundableLine {
    sold: SoldAs::Classes,
    paid: amount(13_200),
    tax: amount(1_200),
    refunded: Cents::ZERO,
    tax_refunded: Cents::ZERO,
    unearned: amount(8_400),
};

const fn amount(cents: i64) -> Cents {
    match Cents::new(cents) {
        Ok(cents) => cents,
        Err(_) => Cents::ZERO,
    }
}

fn parts(line: &RefundableLine, amount: i64, after: AfterRefund) -> [i64; 3] {
    let parts = refund_line(line, cents(amount), after).unwrap();
    [parts.tax, parts.unearned, parts.earned].map(Cents::get)
}

#[test]
fn a_partly_used_pack_is_refunded() {
    let ends = |amount| parts(&PACK, amount, AfterRefund::Ends);
    // Exactly the visits that are left, with their tax.
    assert_eq!(ends(9_240), [840, 8_400, 0]);
    // All of it: the visits that took place are given for nothing.
    assert_eq!(ends(13_200), [1_200, 8_400, 3_600]);
    // Less than what is left. The rest stays on the pass that ended.
    assert_eq!(ends(5_500), [500, 5_000, 0]);
    // A lower price for the whole pack, which the client keeps.
    let keeps = parts(&PACK, 6_600, AfterRefund::Keeps);
    assert_eq!(keeps, [600, 4_200, 1_800]);
}

#[test]
fn nobody_gets_back_more_than_they_paid() {
    let refused = |line: &RefundableLine, amount| {
        refund_line(line, cents(amount), AfterRefund::Ends).unwrap_err()
    };
    assert_eq!(refused(&PACK, 0), RefundRefusal::NotAboveZero);
    let most = cents(3_200);
    let before = RefundableLine {
        refunded: cents(10_000),
        tax_refunded: cents(909),
        ..PACK
    };
    assert_eq!(
        refused(&before, 3_201),
        RefundRefusal::MoreThanPaid { most }
    );
}

proptest! {
    #[test]
    fn an_order_adds_up(
        lines in prop::collection::vec((0_i64..100_000, 1_u32..5, 0_u32..200_000), 1..6),
        percent in 0_u16..=10_000,
        inclusive: bool,
    ) {
        let ask = OrderAsk {
            discount: Some(Discount::Percent(Bps::new(percent).unwrap())),
            tax: if inclusive { TaxMode::Inclusive } else { TaxMode::Exclusive },
            ..order(lines.iter().map(|(unit, n, tax)| line(SoldAs::Retail, *unit, *n, *tax)).collect())
        };
        let priced = price_order(&ask).unwrap();
        let after = priced.subtotal.minus(priced.discount).unwrap();
        let expected = if inclusive { after } else { after.plus(priced.tax).unwrap() };
        prop_assert_eq!(priced.total, expected);
        for line in &priced.lines {
            prop_assert!(line.discount <= line.subtotal && line.goods().unwrap() >= Cents::ZERO);
        }
        let share = priced.subtotal.share(Bps::new(percent).unwrap(), Rounding::HalfUp);
        prop_assert_eq!(priced.discount, share);
    }

    /// Any number of refunds, one after the other, never makes an amount below zero, and once all
    /// is paid back, nothing is left in any account.
    #[test]
    fn refunds_in_steps_end_where_one_refund_does(
        goods in 1_i64..50_000, tax in 0_i64..5_000, used in 0_i64..=100, steps in prop::collection::vec(1_i64..20_000, 0..6),
    ) {
        let mut line = RefundableLine {
            sold: SoldAs::Classes,
            paid: cents(goods.saturating_add(tax)),
            tax: cents(tax),
            refunded: Cents::ZERO,
            tax_refunded: Cents::ZERO,
            unearned: cents(goods).portion(used.unsigned_abs(), 100),
        };
        for step in steps.into_iter().map(cents).chain([line.paid]) {
            let most = line.paid.minus(line.refunded).unwrap();
            if most.is_zero() { break; }
            let step = step.min(most);
            let parts = refund_line(&line, step, AfterRefund::Keeps).unwrap();
            let all = [parts.tax, parts.unearned, parts.earned];
            prop_assert!(all.iter().all(|part| *part >= Cents::ZERO));
            prop_assert_eq!(Cents::sum(all), Ok(step));
            line.refunded = line.refunded.plus(step).unwrap();
            line.tax_refunded = line.tax_refunded.plus(parts.tax).unwrap();
            line.unearned = line.unearned.minus(parts.unearned).unwrap();
        }
        prop_assert_eq!((line.refunded, line.tax_refunded), (line.paid, line.tax));
        prop_assert_eq!(line.unearned, Cents::ZERO);
    }
}

#[test]
fn after_a_refund_that_did_not_arrive_tax_is_never_taken_twice() {
    // A small one before took a cent of tax, and one before that did not arrive.
    let line = RefundableLine {
        paid: amount(10_000),
        tax: amount(909),
        refunded: amount(1),
        tax_refunded: amount(1),
        unearned: amount(9_091),
        ..PACK
    };
    let parts = refund_line(&line, amount(1), AfterRefund::Keeps).unwrap();
    assert_eq!(parts.tax, Cents::ZERO);
}
