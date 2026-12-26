//! What becomes of a bill when the card, the key of the studio or the answer of Stripe fails, and
//! when a member brings another card.

use openmind_contract::memberships::{EndMyMembership, FreezeMembership, ResumeBilling};
use openmind_contract::saved_cards::{CheckMyCards, RemoveMyCard, SavedCards, UseMyCard};
use openmind_core::membership::MembershipState;
use openmind_testkit::stripe::{EMPTY_CARD, GOOD_CARD, STOLEN_CARD};

use super::super::products::shop;
use super::buying::{Shop, membership, minutes};
use super::saved::{DECLINED, STANDS_STILL, club};
use super::*;

const IS_DUE: &str = "Your membership is due";
const ENDED: &str = "Your membership has ended with an open bill";

impl Shop {
    /// Ten in the morning of that day.
    fn comes_to(&self, day: &str) {
        let at: Timestamp = format!("{day}T15:00:00Z").parse().unwrap();
        let clock = &self.till.clock;
        clock.pass(at.duration_since(clock.now()));
    }

    /// Each of these days of February.
    fn days(&self, days: std::ops::Range<u8>) {
        for day in days {
            self.on(&format!("2027-02-{day:02}"));
        }
    }

    fn hours(&self, hours: u8) {
        for _ in 0..hours {
            self.jobs();
            self.waits(minutes(60));
        }
    }

    fn sql(&self, sql: &'static str) {
        self.till.office.studio.script(sql);
    }

    fn uses_the_other(&self) {
        let other = self.cards().into_iter().find(|card| !card.is_in_use);
        let card_id = other.unwrap().card_id;
        assert!(self.till.act(BO, &UseMyCard { card_id }).is_ok());
    }

    fn removes_the_used(&self) {
        let used = self.cards().into_iter().find(|card| card.is_in_use);
        let card_id = used.unwrap().card_id;
        assert!(self.till.act(BO, &RemoveMyCard { card_id }).is_ok());
    }

    fn leaves_stripe(&self, even_if_open: bool) {
        let gone = DisconnectCardAccount {
            connection_id: self.till.account().unwrap().connection_id,
            even_if_open,
        };
        assert!(self.till.act(ANA, &gone).is_ok());
    }

    fn stands(&self) -> (i64, usize, MembershipState) {
        (self.tries(), self.till.stripe.paid(), self.member().state)
    }
}

/// Two cards, of which the one saved last is used.
fn club_with_two() -> Shop {
    let shop = club();
    shop.saves_another();
    shop.waits(minutes(16));
    shop
}

#[test]
fn a_key_that_was_refused_for_a_week_does_not_use_up_the_tries() {
    let shop = club();
    shop.till.stripe.closes("payment_intents");
    shop.days(5..14);
    assert_eq!(shop.member().state, MembershipState::Active);
    shop.till.stripe.opens();
    shop.till.connects(ANA, KEYS).unwrap();
    shop.till.stripe.turns(EMPTY_CARD);
    let before = shop.tries();
    shop.comes_to("2027-02-14");
    shop.hours(8);
    assert_eq!((shop.tries(), shop.letters(DECLINED)), (before + 1, 1));
    shop.days(15..21);
    assert_eq!(shop.member().state, MembershipState::Active);
    shop.days(21..23);
    assert_eq!(shop.member().state, MembershipState::PastDue);
    assert_eq!(shop.tries(), before + 5);
}

#[test]
fn after_a_pause_the_tries_do_not_come_at_once() {
    let shop = club();
    shop.till.stripe.turns(EMPTY_CARD);
    shop.on("2027-02-05");
    shop.sql("UPDATE merchants SET state = 'paused'");
    shop.comes_to("2027-02-15");
    shop.jobs();
    shop.sql("UPDATE merchants SET state = 'live'");
    shop.hours(24);
    assert_eq!((shop.tries(), shop.letters(DECLINED)), (2, 2));
}

#[test]
fn a_bill_made_without_an_account_is_charged_when_there_is_one_again() {
    let shop = club();
    shop.comes_to("2027-02-04");
    shop.leaves_stripe(false);
    shop.days(5..9);
    shop.till.connects(ANA, KEYS).unwrap();
    shop.on("2027-02-09");
    assert_eq!(shop.stands(), (1, 2, MembershipState::Active));
    assert_eq!(shop.till.mail.sent.borrow().len(), 0);
}

#[test]
fn an_account_that_never_comes_back_is_not_waited_for_for_ever() {
    let shop = club();
    shop.comes_to("2027-02-04");
    shop.leaves_stripe(false);
    shop.on("2027-02-05");
    shop.on("2027-03-05");
    assert_eq!(shop.member().state, MembershipState::Active);
    shop.on("2027-03-08");
    shop.on("2027-03-16");
    assert_eq!(shop.member().state, MembershipState::PastDue);
}

#[test]
fn a_charge_that_was_lost_with_the_account_waits_for_a_person() {
    let shop = club();
    let mut lost = vec![Mishap::None, Mishap::LoseAnswer];
    lost.extend([Mishap::LoseRequest; 30]);
    shop.till.stripe.meets(&lost);
    shop.comes_to("2027-02-05");
    shop.jobs();
    shop.till.works();
    shop.till.stripe.meets(&[]);
    shop.leaves_stripe(true);
    assert_eq!(shop.held(), 1);
    shop.till.connects(ANA, KEYS).unwrap();
    for day in ["2027-02-06", "2027-02-20"] {
        shop.comes_to(day);
        shop.jobs();
        shop.waits(minutes(60));
    }
    // It was paid, and we do not know. So it is not charged again, and nobody loses their passes.
    assert_eq!(shop.stands(), (1, 2, MembershipState::Active));
    let by_hand = shop.pays(&shop.owes().order_id);
    assert_eq!(refused(by_hand), ProblemCode::WrongMoment);
    // A new card does not change that.
    shop.saves_another();
    assert_eq!(shop.checks_cards().len(), 2);
    shop.waits(minutes(5));
    assert_eq!(shop.tries(), 1);
    // Once someone looked, the bill waits for its money as any other.
    let membership_id = shop.member().membership_id;
    assert!(shop.till.act(ANA, &ResumeBilling { membership_id }).is_ok());
    shop.on("2027-02-21");
    assert_eq!(shop.member().state, MembershipState::Active);
    shop.on("2027-02-28");
    assert_eq!(shop.member().state, MembershipState::PastDue);
}

#[test]
fn a_card_that_was_declined_before_the_account_went_is_tried_later() {
    let shop = club();
    shop.till.stripe.turns(EMPTY_CARD);
    shop.comes_to("2027-02-05");
    shop.jobs();
    shop.till.stripe.closes("cancel");
    shop.till.works();
    shop.leaves_stripe(true);
    assert_eq!(shop.held(), 0);
    shop.till.stripe.opens();
    shop.till.stripe.turns(GOOD_CARD);
    shop.till.connects(ANA, KEYS).unwrap();
    shop.days(6..8);
    assert_eq!(shop.stands(), (2, 2, MembershipState::Active));
}

#[test]
fn the_other_card_pays_a_failed_bill_when_it_is_chosen_or_left_over() {
    for choose in [Shop::uses_the_other, Shop::removes_the_used] {
        let shop = club_with_two();
        shop.till.stripe.turns(STOLEN_CARD);
        shop.on("2027-02-05");
        shop.till.stripe.turns(GOOD_CARD);
        choose(&shop);
        shop.waits(minutes(5));
        assert_eq!(shop.stands(), (2, 2, MembershipState::Active));
        assert_eq!(shop.member().owed, []);
    }
}

#[test]
fn choosing_the_same_card_again_does_not_charge_it() {
    let shop = club_with_two();
    shop.till.stripe.turns(STOLEN_CARD);
    shop.on("2027-02-05");
    let used = shop.cards().into_iter().find(|card| card.is_in_use);
    let card_id = used.unwrap().card_id;
    assert!(shop.till.act(BO, &UseMyCard { card_id }).is_ok());
    shop.waits(minutes(5));
    assert_eq!(shop.tries(), 1);
}

#[test]
fn a_new_card_counts_while_the_old_one_is_still_being_given_up() {
    let shop = club();
    shop.till.stripe.turns(STOLEN_CARD);
    shop.comes_to("2027-02-05");
    shop.jobs();
    shop.till.stripe.closes("cancel");
    shop.till.works();
    shop.till.stripe.opens();
    shop.till.stripe.turns(GOOD_CARD);
    shop.till.connects(ANA, KEYS).unwrap();
    shop.saves_another();
    assert_eq!(shop.checks_cards().len(), 2);
    assert_eq!(shop.tries(), 1);
    shop.waits(minutes(60));
    assert_eq!(shop.stands(), (2, 2, MembershipState::Active));
    assert_eq!(shop.till.mail.sent.borrow().len(), 0);
}

#[test]
fn a_new_card_wakes_a_membership_that_stands_still() {
    let shop = club();
    shop.till.stripe.turns(STOLEN_CARD);
    shop.on("2027-02-05");
    shop.on("2027-02-13");
    assert_eq!(shop.member().state, MembershipState::PastDue);
    // The new one is empty first.
    shop.till.stripe.turns(EMPTY_CARD);
    shop.saves_another();
    shop.checks_cards();
    shop.waits(minutes(5));
    assert_eq!((shop.tries(), shop.letters(DECLINED)), (2, 1));
    shop.till.stripe.turns(GOOD_CARD);
    shop.comes_to("2027-02-16");
    shop.jobs();
    shop.waits(minutes(5));
    assert_eq!(shop.stands(), (3, 2, MembershipState::Active));
    assert_eq!(shop.letters(STANDS_STILL), 1);
}

#[test]
fn who_brought_an_empty_card_too_late_hears_when_it_is_given_up() {
    let shop = club();
    shop.till.stripe.turns(STOLEN_CARD);
    shop.on("2027-02-05");
    shop.on("2027-02-13");
    shop.till.stripe.turns(EMPTY_CARD);
    shop.saves_another();
    shop.checks_cards();
    shop.waits(minutes(5));
    shop.days(14..24);
    assert_eq!((shop.tries(), shop.letters(DECLINED)), (5, 4));
    let last = shop.till.mail.sent.borrow().last().unwrap().text.clone();
    assert!(last.contains("we will not try it again"), "{last}");
    assert_eq!(shop.letters(STANDS_STILL), 1);
}

#[test]
fn who_left_is_not_charged_for_an_old_bill() {
    let shop = club();
    shop.till.stripe.turns(EMPTY_CARD);
    shop.on("2027-02-05");
    let membership_id = shop.member().membership_id;
    assert!(
        shop.till
            .act(BO, &EndMyMembership { membership_id })
            .is_ok()
    );
    shop.days(6..14);
    assert_eq!(shop.member().state, MembershipState::Ended);
    assert_eq!((shop.letters(ENDED), shop.letters(STANDS_STILL)), (1, 0));
    shop.till.stripe.turns(GOOD_CARD);
    let tries = shop.tries();
    shop.saves_another();
    shop.checks_cards();
    shop.waits(minutes(5));
    assert_eq!((shop.tries(), shop.till.stripe.paid()), (tries, 1));
}

#[test]
fn a_card_that_stripe_no_longer_has_is_forgotten_and_the_member_hears_of_the_bill() {
    let shop = club();
    let other = shop.till.stripe.saves_card("cus_else");
    let renamed = format!("UPDATE payment_methods SET provider_ref = '{other}'");
    shop.sql(Box::leak(renamed.into_boxed_str()));
    // The list is read again after the try, and shows the real one instead.
    shop.till.stripe.turns(GOOD_CARD);
    shop.on("2027-02-05");
    assert_eq!((shop.cards().len(), shop.till.stripe.paid()), (1, 2));

    let shop = club();
    shop.till.stripe.forgets_cards();
    shop.on("2027-02-05");
    assert_eq!(shop.cards(), []);
    shop.days(6..8);
    assert_eq!(shop.letters(IS_DUE), 1);
    shop.on("2027-02-13");
    assert_eq!(shop.member().state, MembershipState::Active);
    shop.on("2027-02-14");
    assert_eq!(shop.member().state, MembershipState::PastDue);
}

#[test]
fn a_card_that_could_not_be_read_is_found_with_the_next_key() {
    let office = shop();
    let month = office.sells(&membership());
    let shop = Shop::of(office, month);
    shop.buys(None);
    shop.till.stripe.closes("payment_methods");
    shop.waits(minutes(30));
    assert_eq!(shop.cards(), []);
    shop.till.stripe.opens();
    // The plan to read them is lost, such as after two weeks without a key.
    shop.sql("DELETE FROM effects WHERE kind = 'ReadCards'");
    shop.till.connects(ANA, KEYS).unwrap();
    shop.waits(minutes(5));
    assert_eq!(shop.cards().len(), 1);
}

#[test]
fn a_card_is_taken_away_at_stripe_once_the_key_works_again() {
    let shop = club();
    shop.till.stripe.closes("detach");
    shop.removes_the_used();
    shop.waits(minutes(5));
    assert_eq!(shop.till.stripe.cards(), 1);
    shop.till.stripe.opens();
    shop.waits(minutes(24 * 60));
    assert_eq!(shop.till.stripe.cards(), 0);
}

#[test]
fn an_old_answer_does_not_take_a_new_card_away_for_ever() {
    let shop = club();
    let check = CheckMyCards { studio_id: id(1) };
    let input = serde_json::to_string(&check).unwrap();
    let key = shop.till.office.studio.ids.next("press-of-a-button");
    let old = shop
        .till
        .first(BO, (CheckMyCards::FACTS.path, &input), |ask| {
            shop.till.stripe.saves_card("cus_000");
            assert_eq!(shop.checks_cards().len(), 2);
            let sent = Sent {
                input: Input::Json(&input),
                idempotency_key: Some(&key),
            };
            execute::<CheckMyCards>(&shop.till.office.studio.store, ask, sent)
        });
    assert_eq!(read::<SavedCards>(old).items.len(), 1);
    shop.waits(minutes(2));
    let cards = shop.cards();
    assert_eq!((cards.len(), cards[0].is_in_use), (2, true));
}

#[test]
fn a_bill_without_a_card_is_announced_where_cards_are_taken() {
    let shop = club();
    shop.removes_the_used();
    shop.on("2027-02-05");
    assert_eq!((shop.letters(IS_DUE), shop.tries()), (1, 0));
    shop.days(6..12);
    assert_eq!(shop.letters(IS_DUE), 1);

    let shop = club();
    shop.removes_the_used();
    shop.waits(minutes(5));
    shop.leaves_stripe(false);
    shop.on("2027-02-05");
    assert_eq!(shop.letters(IS_DUE), 0);
}

#[test]
fn a_card_saved_during_a_pause_pays_after_it() {
    let shop = club();
    shop.till.stripe.turns(STOLEN_CARD);
    shop.on("2027-02-05");
    shop.sql("UPDATE merchants SET state = 'paused'");
    shop.comes_to("2027-02-07");
    shop.till.stripe.turns(GOOD_CARD);
    shop.saves_another();
    shop.checks_cards();
    shop.waits(minutes(5));
    assert_eq!(shop.tries(), 1);
    shop.sql("UPDATE merchants SET state = 'live'");
    shop.on("2027-02-08");
    assert_eq!(shop.stands(), (2, 2, MembershipState::Active));
}

/// A bill of February failed, and in April a person has to look at the membership, because all of
/// March went by during a pause.
fn held_with_a_failed_bill() -> Shop {
    let shop = club();
    shop.till.stripe.turns(EMPTY_CARD);
    shop.on("2027-02-05");
    shop.sql("UPDATE merchants SET state = 'paused'");
    shop.comes_to("2027-04-10");
    shop.sql("UPDATE merchants SET state = 'live'");
    shop.jobs();
    shop.waits(minutes(5));
    assert_eq!((shop.held(), shop.tries()), (1, 2));
    shop
}

#[test]
fn a_held_membership_is_not_charged() {
    let shop = held_with_a_failed_bill();
    for day in 11..20 {
        shop.comes_to(&format!("2027-04-{day}"));
        shop.jobs();
        shop.waits(minutes(5));
    }
    assert_eq!((shop.tries(), shop.letters(DECLINED)), (2, 2));
    let membership_id = shop.member().membership_id;
    let goes_on = ResumeBilling { membership_id };
    shop.till.stripe.turns(GOOD_CARD);
    assert!(shop.till.act(ANA, &goes_on).is_ok());
    shop.waits(minutes(5));
    shop.on("2027-04-20");
    assert_eq!(shop.member().owed, []);
}

#[test]
fn a_card_saved_while_a_membership_is_held_pays_once_it_goes_on() {
    let shop = held_with_a_failed_bill();
    shop.till.stripe.turns(GOOD_CARD);
    shop.saves_another();
    shop.checks_cards();
    shop.waits(minutes(5));
    assert_eq!(shop.tries(), 2);
    let membership_id = shop.member().membership_id;
    let goes_on = ResumeBilling { membership_id };
    assert!(shop.till.act(ANA, &goes_on).is_ok());
    shop.waits(minutes(5));
    shop.on("2027-04-11");
    assert_eq!(shop.member().owed, []);
}

#[test]
fn a_decline_that_is_heard_late_leaves_a_day_to_pay() {
    let shop = club();
    shop.till.stripe.turns(STOLEN_CARD);
    shop.comes_to("2027-02-05");
    shop.jobs();
    shop.till.stripe.closes("cancel");
    shop.till.works();
    shop.days(6..14);
    shop.till.stripe.opens();
    shop.till.connects(ANA, KEYS).unwrap();
    shop.hours(12);
    assert_eq!(shop.letters("Your card no longer works"), 1);
    assert_eq!(shop.member().state, MembershipState::Active);
    shop.hours(24);
    assert_eq!(shop.member().state, MembershipState::PastDue);
}

#[test]
fn a_new_card_for_an_old_bill_outlasts_a_broken_key() {
    let shop = club();
    shop.till.stripe.turns(STOLEN_CARD);
    shop.on("2027-02-05");
    shop.on("2027-02-13");
    shop.comes_to("2027-03-10");
    shop.till.stripe.turns(GOOD_CARD);
    shop.till.stripe.closes("payment_intents");
    shop.saves_another();
    shop.checks_cards();
    shop.waits(minutes(5));
    shop.till.stripe.opens();
    shop.till.connects(ANA, KEYS).unwrap();
    shop.on("2027-03-12");
    assert_eq!(shop.member().state, MembershipState::Active);
    assert_eq!(shop.till.stripe.paid(), 2);
}

#[test]
fn nobody_takes_a_break_while_a_card_is_tried_again() {
    let shop = club();
    shop.till.stripe.turns(EMPTY_CARD);
    shop.on("2027-02-05");
    let freeze = FreezeMembership {
        membership_id: shop.member().membership_id,
        from: "2027-02-06".parse().unwrap(),
        until: "2027-02-20".parse().unwrap(),
    };
    assert_eq!(refused(shop.till.act(ANA, &freeze)), ProblemCode::InUse);
}
