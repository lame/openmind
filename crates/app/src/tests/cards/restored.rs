//! A refund to a card, and a backup from before that comes back.

use openmind_contract::sales::{GetOrder, OrderInfo, RefundInfo, RefundOrder};
use openmind_core::payment::RefundState;
use openmind_ports::backups::{HeldGoes, Replacer};

use super::super::office::wrong;
use super::super::restore::Copy;
use super::super::sales::back;
use super::buying::{Shop, minutes};
use super::*;

impl Shop {
    fn copy(&self) -> Copy {
        self.till.office.studio.copy(self.till.clock.now())
    }

    /// And a person has looked at what is held.
    fn goes_back_to(&self, copy: &Copy) {
        let now = self.till.clock.now();
        self.till.office.studio.put_back(copy, now);
        self.till.office.restored_whole();
        let store = &self.till.office.studio.store;
        assert_eq!(store.let_go(HeldGoes::Away, now), Ok(()));
        self.waits(minutes(20));
    }

    fn states(&self, order: &OrderInfo) -> Vec<RefundState> {
        let input = format!("order_id={}", order.order_id);
        let order: OrderInfo = read(self.till.asks::<GetOrder>(ANA, &input));
        let state = |refund: &RefundInfo| refund.state;
        order.refunds.iter().map(state).collect()
    }
}

/// The office may ask for the rest, and for no more.
fn asks_for_the_rest(shop: &Shop, order: &OrderInfo) {
    let more: RefundOrder = back(order, 0, 6_001);
    assert_eq!(wrong(shop.till.act(ANA, &more))[0].0, "amount");
    assert!(shop.till.act(ANA, &back(order, 0, 6_000)).is_ok());
    shop.waits(minutes(20));
    assert_eq!(shop.till.stripe.refunded(), 10_000);
}

#[test]
fn a_refund_that_was_not_sent_yet_is_sent_once() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    let copy = shop.copy();
    assert!(shop.till.act(ANA, &back(&order, 0, 4_000)).is_ok());
    assert_eq!(shop.states(&order), [RefundState::Starting]);
    shop.goes_back_to(&copy);
    assert_eq!(shop.states(&order), [RefundState::Succeeded]);
    assert_eq!(shop.till.stripe.refunded(), 4_000);
    asks_for_the_rest(&shop, &order);
}

#[test]
fn a_refund_that_arrived_is_known_and_one_on_its_way_is_followed() {
    for on_its_way in [false, true] {
        let shop = Shop::open(&[]);
        let order = shop.buys(None);
        let copy = shop.copy();
        if on_its_way {
            shop.till.stripe.takes_time();
        }
        assert!(shop.till.act(ANA, &back(&order, 0, 4_000)).is_ok());
        shop.waits(minutes(5));
        if on_its_way {
            assert_eq!(shop.states(&order), [RefundState::Processing]);
            shop.till.stripe.settles("succeeded");
        }
        shop.goes_back_to(&copy);
        assert_eq!(shop.states(&order), [RefundState::Succeeded]);
        assert_eq!(shop.till.stripe.refunded(), 4_000);
        asks_for_the_rest(&shop, &order);
    }
}
