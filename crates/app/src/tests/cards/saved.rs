//! Cards that are kept, and memberships that are charged to them each month.

use openmind_contract::card_accounts::DisconnectCardAccount;
use openmind_contract::checkout::Checkout;
use openmind_contract::joining::JoinRecords;
use openmind_contract::memberships::{
    ListMyMemberships, MembershipInfo, Memberships, OwedPeriod, WaivePeriod,
};
use openmind_contract::people::LetClientIn;
use openmind_contract::saved_cards::{
    CheckMyCards, GetSaveCardForm, PayMyBill, RemoveMyCard, SaveCardForm, SavedCard, SavedCards,
    UseMyCard,
};
use openmind_core::access::OwnWork;
use openmind_core::id::Order;
use openmind_core::membership::MembershipState;
use openmind_core::order::{Fulfilment, OrderState};
use openmind_core::payment::PaymentFailure;
use openmind_testkit::stripe::{CAREFUL_BANK, EMPTY_CARD, GOOD_CARD, STOLEN_CARD};

use super::super::office::CY;
use super::super::products::{cents, shop};
use super::buying::{PAID, Shop, membership, minutes, stands};
use super::*;
use crate::saved_cards::ListMyCards;

/// Bo joined with a card on January 5th, and pays $100 each month.
pub(super) fn club() -> Shop {
    let office = shop();
    let month = office.sells(&membership());
    office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         VALUES ('cnt_00000000090000000000000000', 'per_00000000020000000000000000', 'email',
           'bo@example.com', 1)",
    );
    let shop = Shop::of(office, month);
    shop.buys(None);
    shop.waits(minutes(1));
    shop
}

impl Shop {
    /// Ten in the morning of that day, and ten minutes later. The jobs run once.
    pub(super) fn on(&self, day: &str) {
        let at: Timestamp = format!("{day}T15:00:00Z").parse().unwrap();
        let clock = &self.till.clock;
        clock.pass(at.duration_since(clock.now()));
        self.jobs();
        assert_eq!(self.held(), 0);
        self.waits(minutes(10));
    }

    pub(super) fn jobs(&self) {
        let studio = &self.till.office.studio;
        let ask = Ask {
            now: self.till.clock.now(),
            ..studio.ask(&Actor::Job(OwnWork::TimedJobs))
        };
        studio.script("DELETE FROM jobs;");
        assert!(crate::jobs::run_at_once(&studio.store, &ask).is_ok());
        let faults = "SELECT count(*) AS n FROM jobs WHERE faults_in_a_row > 0";
        assert_eq!(studio.count(faults), 0);
    }

    /// How many memberships wait for a person to look at them.
    pub(super) fn held(&self) -> i64 {
        let held = "SELECT count(*) AS n FROM memberships WHERE billing_hold IS NOT NULL";
        self.till.office.studio.count(held)
    }

    pub(super) fn member(&self) -> MembershipInfo {
        let all: Memberships = read(self.till.asks::<ListMyMemberships>(BO, ""));
        all.items.into_iter().next().unwrap()
    }

    pub(super) fn owes(&self) -> OwedPeriod {
        self.member().owed.into_iter().next().unwrap()
    }

    pub(super) fn cards(&self) -> Vec<SavedCard> {
        read::<SavedCards>(self.till.asks::<ListMyCards>(BO, "")).items
    }

    pub(super) fn checks_cards(&self) -> Vec<SavedCard> {
        let check = CheckMyCards { studio_id: id(1) };
        read::<SavedCards>(self.till.act(BO, &check)).items
    }

    /// Bo fills in the form to save another card.
    pub(super) fn saves_another(&self) {
        let form: SaveCardForm = read(
            self.till
                .asks::<GetSaveCardForm>(BO, &format!("studio_id={}", self.studio())),
        );
        assert_eq!(form.public_key, KEYS.1);
        self.till.stripe.saves_card("cus_000");
    }

    pub(super) fn studio(&self) -> String {
        self.wants().studio_id.to_string()
    }

    pub(super) fn pays(&self, order_id: &Id<Order>) -> Outcome {
        let order_id = order_id.clone();
        self.till.act(BO, &PayMyBill { order_id })
    }

    /// How many letters begin like this.
    pub(super) fn letters(&self, about: &str) -> usize {
        let sent = self.till.mail.sent.borrow();
        sent.iter()
            .filter(|one| one.subject.ends_with(about))
            .count()
    }

    /// Letters about anything but what was paid.
    pub(super) fn troubles(&self) -> usize {
        let sent = self.till.mail.sent.borrow();
        let troubles = sent
            .iter()
            .filter(|one| !one.subject.contains("Your receipt"));
        troubles.count()
    }

    pub(super) fn tries(&self) -> i64 {
        let tries = "SELECT count(*) AS n FROM saved_card_payments";
        self.till.office.studio.count(tries)
    }
}

pub(super) const DECLINED: &str = "Your card was declined";
pub(super) const STANDS_STILL: &str = "Your membership is on hold";

#[test]
fn a_membership_is_charged_each_month_to_the_card_it_began_with() {
    let shop = club();
    let cards = shop.cards();
    assert_eq!((cards.len(), cards[0].is_in_use), (1, true));
    assert_eq!(
        (cards[0].brand.as_str(), cards[0].last4.as_str()),
        ("visa", "4242")
    );
    assert_eq!(shop.member().card.as_ref(), cards.first());
    shop.on("2027-02-04");
    assert_eq!(shop.till.stripe.paid(), 1);
    for (day, paid) in [("2027-02-05", 2), ("2027-03-05", 3)] {
        shop.on(day);
        let owed = (shop.member().owed.len(), shop.holds("receivable"));
        assert_eq!((shop.till.stripe.paid(), owed), (paid, (0, 0)));
    }
    assert_eq!(shop.taken(), 32_000);
    let receipts = shop.till.mail.sent.borrow().len();
    assert_eq!((shop.till.stripe.customers(), shop.troubles()), (1, 0));
    assert_eq!(receipts, 3);
}

#[test]
fn a_website_does_not_see_the_card_of_a_membership() {
    let shop = club();
    assert!(shop.member().card.is_some());
    // Any script there could read it.
    let on_site: Memberships = read(shop.till.office.ask_on_site::<ListMyMemberships>(BO));
    assert_eq!((on_site.items.len(), &on_site.items[0].card), (1, &None));
}

#[test]
fn the_page_knows_whether_the_card_is_kept() {
    let office = shop();
    let month = office.sells(&membership());
    for (shop, is_kept) in [(Shop::open(&[]), false), (Shop::of(office, month), true)] {
        assert_eq!(shop.form(&shop.starts()).keeps_card, is_kept);
    }
    let shop = club();
    shop.till.stripe.turns(EMPTY_CARD);
    shop.on("2027-02-05");
    let owes = shop.owes();
    assert_eq!(owes.currency, "USD");
    assert!(shop.pays(&owes.order_id).is_ok());
    let form = shop.form(&owes.order_id);
    assert!(form.keeps_card && form.is_bill);
    assert_eq!(form.order.total, owes.total);
}

#[test]
fn the_page_says_what_is_paid_for() {
    let shop = Shop::open(&[]);
    let order_id = shop.starts();
    let form = shop.form(&order_id);
    assert_eq!((form.order.total, form.is_bill), (cents(10_000), false));
    assert_eq!(form.order.lines[0].gives, Fulfilment::Pass);
    // It has nothing to do with the list of what was bought, which has only what is paid.
    shop.waits(minutes(40));
    let form = shop.form(&order_id);
    assert_eq!(form.failure, Some(PaymentFailure::GivenUp));
    assert_eq!(form.client_secret, None);
}

#[test]
fn a_pack_leaves_no_card_behind() {
    let shop = Shop::open(&[]);
    shop.buys(None);
    shop.waits(minutes(20));
    assert_eq!((shop.till.stripe.cards(), shop.cards()), (0, Vec::new()));
}

#[test]
fn an_empty_card_is_tried_five_times_in_a_week() {
    let shop = club();
    shop.till.stripe.turns(EMPTY_CARD);
    shop.on("2027-02-05");
    let owes = shop.owes();
    assert_eq!(owes.failure, Some(PaymentFailure::Declined));
    let next: Timestamp = "2027-02-06T15:00:00Z".parse().unwrap();
    assert_eq!(owes.next_try_at, Some(next));
    for (day, tries) in [(6, 2), (7, 2), (8, 3), (9, 3), (10, 4), (11, 4), (12, 5)] {
        assert_eq!(shop.member().state, MembershipState::Active);
        shop.on(&format!("2027-02-{day:02}"));
        assert_eq!(shop.tries(), tries, "on the {day}th");
        assert_eq!(shop.till.stripe.open(), 0);
    }
    shop.jobs();
    shop.till.works();
    assert_eq!(shop.member().state, MembershipState::PastDue);
    assert_eq!((shop.letters(DECLINED), shop.letters(STANDS_STILL)), (4, 1));
    shop.on("2027-02-20");
    assert_eq!((shop.tries(), shop.till.stripe.paid()), (5, 1));
}

#[test]
fn a_card_with_money_again_brings_the_membership_in_order() {
    let shop = club();
    shop.till.stripe.turns(EMPTY_CARD);
    shop.on("2027-02-05");
    shop.till.stripe.turns(GOOD_CARD);
    shop.on("2027-02-06");
    assert_eq!((shop.till.stripe.paid(), shop.member().owed), (2, vec![]));
    assert_eq!(shop.holds("receivable"), 0);
    shop.on("2027-02-08");
    assert_eq!(shop.tries(), 2);
}

#[test]
fn a_stolen_card_is_not_tried_again_and_another_one_pays_at_once() {
    let shop = club();
    shop.till.stripe.turns(STOLEN_CARD);
    shop.on("2027-02-05");
    let owes = shop.owes();
    let stands = (owes.failure, owes.next_try_at);
    assert_eq!(stands, (Some(PaymentFailure::DeclinedForGood), None));
    shop.on("2027-02-06");
    shop.on("2027-02-08");
    assert_eq!(shop.tries(), 1);
    assert_eq!(shop.letters("Your card no longer works"), 1);
    assert_eq!(shop.member().state, MembershipState::Active);
    shop.till.stripe.turns(GOOD_CARD);
    shop.saves_another();
    let cards = shop.checks_cards();
    let in_use: Vec<_> = cards.iter().map(|card| card.is_in_use).collect();
    assert_eq!(in_use, [true, false]);
    shop.waits(minutes(1));
    assert_eq!((shop.tries(), shop.till.stripe.paid()), (2, 2));
    assert_eq!(shop.member().owed, []);
}

#[test]
fn without_another_card_a_stolen_one_ends_in_a_membership_that_stands_still() {
    let shop = club();
    shop.till.stripe.turns(STOLEN_CARD);
    shop.on("2027-02-05");
    shop.on("2027-02-11");
    assert_eq!(shop.member().state, MembershipState::Active);
    shop.on("2027-02-12");
    assert_eq!(shop.member().state, MembershipState::PastDue);
    // The member pays in the form, and everything is as before.
    let checkout: Checkout = read(shop.pays(&shop.owes().order_id));
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_002", GOOD_CARD));
    assert_eq!(stands(&shop.checks(&checkout.order.order_id)), PAID);
    assert_eq!(shop.member().state, MembershipState::Active);
}

#[test]
fn a_bank_that_wants_to_be_asked_is_asked_in_the_form() {
    let shop = club();
    shop.till.stripe.turns(CAREFUL_BANK);
    shop.on("2027-02-05");
    let owes = shop.owes();
    let letters = shop.letters("Your bank wants you to confirm a payment");
    assert_eq!(
        (owes.failure, letters),
        (Some(PaymentFailure::NeedsPerson), 1)
    );
    let order_id = owes.order_id.clone();
    let of_another = shop.till.act(ANA, &PayMyBill { order_id });
    assert_eq!(refused(of_another), ProblemCode::NotFound);
    let checkout: Checkout = read(shop.pays(&owes.order_id));
    // Pressed twice, it is the same form.
    assert_eq!(read::<Checkout>(shop.pays(&owes.order_id)), checkout);
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_002", GOOD_CARD));
    assert_eq!(stands(&shop.checks(&owes.order_id)), PAID);
    assert_eq!(shop.member().owed, []);
    assert_eq!(refused(shop.pays(&owes.order_id)), ProblemCode::NotOpen);
    // The card of the form is the one that is used from now on.
    shop.waits(minutes(1));
    assert_eq!(shop.cards().len(), 2);
    assert_eq!((shop.tries(), shop.till.stripe.paid()), (1, 2));
}

#[test]
fn a_form_that_nobody_fills_in_does_not_stop_the_tries() {
    let shop = club();
    shop.till.stripe.turns(EMPTY_CARD);
    shop.on("2027-02-05");
    let bill = shop.owes().order_id;
    let clock = &shop.till.clock;
    let before_ten: Timestamp = "2027-02-06T14:50:00Z".parse().unwrap();
    clock.pass(before_ten.duration_since(clock.now()));
    assert!(shop.pays(&bill).is_ok());
    shop.till.works();
    shop.on("2027-02-06");
    // The card is not charged while the form is open.
    assert_eq!((shop.tries(), shop.till.stripe.open()), (1, 1));
    shop.waits(minutes(60));
    assert_eq!(shop.till.stripe.open(), 0);
    shop.jobs();
    shop.waits(minutes(5));
    assert_eq!(shop.tries(), 2);
    assert_eq!(shop.member().owed.len(), 1);
}

#[test]
fn whatever_answer_is_lost_a_month_is_paid_once() {
    use Mishap::{Fail, LoseAnswer, LoseRequest, None as Well};
    for mishaps in [
        &[LoseAnswer][..],
        &[LoseRequest],
        &[Fail],
        &[Well, LoseAnswer],
        &[Well, LoseRequest],
        &[Well, Fail],
        &[LoseAnswer, LoseAnswer, LoseAnswer, LoseAnswer],
        &[Well, LoseAnswer, LoseAnswer, LoseAnswer],
    ] {
        let shop = club();
        shop.till.stripe.meets(mishaps);
        shop.on("2027-02-05");
        shop.waits(minutes(180));
        shop.on("2027-02-06");
        shop.on("2027-02-08");
        assert_eq!(shop.till.stripe.paid(), 2, "{mishaps:?}");
        assert_eq!(shop.member().owed, [], "{mishaps:?}");
        assert_eq!(shop.taken(), 22_000, "{mishaps:?}");
        assert_eq!(shop.till.stripe.refunded(), 0, "{mishaps:?}");
    }
}

#[test]
fn a_card_that_is_removed_is_forgotten_at_stripe_too() {
    let shop = club();
    let card_id = shop.cards()[0].card_id.clone();
    let gone = RemoveMyCard { card_id };
    assert_eq!(refused(shop.till.act(ANA, &gone)), ProblemCode::NotFound);
    assert!(shop.till.act(BO, &gone).is_ok());
    assert_eq!(shop.cards(), []);
    // Stripe does not know yet, and that does not bring it back.
    assert_eq!(shop.checks_cards(), []);
    shop.till.works();
    assert_eq!(shop.till.stripe.cards(), 0);
    assert_eq!(refused(shop.till.act(BO, &gone)), ProblemCode::NotFound);
}

#[test]
fn a_bill_that_no_card_was_there_for_waits_for_the_desk() {
    let shop = club();
    let card_id = shop.cards()[0].card_id.clone();
    assert!(shop.till.act(BO, &RemoveMyCard { card_id }).is_ok());
    shop.on("2027-02-05");
    assert_eq!((shop.tries(), shop.owes().next_try_at), (0, None));
    // A card that comes later does not take what nobody said it should.
    shop.saves_another();
    assert_eq!(shop.checks_cards().len(), 1);
    shop.waits(minutes(5));
    assert_eq!((shop.tries(), shop.member().owed.len()), (0, 1));
    assert!(shop.pays(&shop.owes().order_id).is_ok());
}

#[test]
fn someone_chooses_the_card_to_use() {
    let shop = club();
    shop.saves_another();
    // The page was closed, so we look by ourselves.
    shop.waits(minutes(16));
    let cards = shop.cards();
    assert_eq!((cards.len(), cards[1].is_in_use), (2, false));
    let card_id = cards[1].card_id.clone();
    let choose = UseMyCard {
        card_id: card_id.clone(),
    };
    assert_eq!(refused(shop.till.act(ANA, &choose)), ProblemCode::NotFound);
    assert!(shop.till.act(BO, &choose).is_ok());
    let in_use = |shop: &Shop| shop.cards().into_iter().find(|card| card.is_in_use);
    assert_eq!(
        in_use(&shop).map(|card| card.card_id),
        Some(card_id.clone())
    );
    // Without it, the other takes its place.
    assert!(shop.till.act(BO, &RemoveMyCard { card_id }).is_ok());
    assert_eq!(
        in_use(&shop).map(|card| card.card_id),
        Some(cards[0].card_id.clone())
    );
}

#[test]
fn an_account_that_does_not_work_is_not_the_fault_of_the_member() {
    let shop = club();
    shop.till.stripe.closes("payment_intents");
    let broken = "UPDATE connections SET state = 'needs_sign_in'";
    shop.till.office.studio.script(broken);
    for day in 5..15 {
        shop.on(&format!("2027-02-{day:02}"));
    }
    assert_eq!((shop.tries(), shop.member().owed.len()), (0, 1));
    assert_eq!(shop.member().state, MembershipState::Active);
    assert_eq!(shop.troubles(), 0);
    shop.till.stripe.opens();
    shop.till.connects(ANA, KEYS).unwrap();
    // Now the week begins in which the card is tried.
    shop.till.stripe.turns(EMPTY_CARD);
    shop.on("2027-02-15");
    let next: Timestamp = "2027-02-16T15:00:00Z".parse().unwrap();
    assert_eq!((shop.tries(), shop.owes().next_try_at), (1, Some(next)));
}

#[test]
fn another_account_knows_none_of_the_cards() {
    let shop = club();
    let leaves = |shop: &Shop| {
        let gone = DisconnectCardAccount {
            connection_id: shop.till.account().unwrap().connection_id,
            even_if_open: false,
        };
        assert!(shop.till.act(ANA, &gone).is_ok());
    };
    leaves(&shop);
    shop.till.connects(ANA, KEYS).unwrap();
    assert_eq!(shop.cards().len(), 1, "it is the same account");
    leaves(&shop);
    let other = ("rk_live_53Another", "pk_live_53Another");
    shop.till.connects(ANA, other).unwrap();
    assert_eq!(shop.cards(), []);
}

#[test]
fn a_bill_that_is_let_go_while_it_is_charged_gives_the_money_back() {
    let shop = club();
    let mut lost = vec![Mishap::None, Mishap::LoseAnswer];
    lost.extend([Mishap::LoseRequest; 30]);
    shop.till.stripe.meets(&lost);
    let clock = &shop.till.clock;
    let at: Timestamp = "2027-02-05T15:00:00Z".parse().unwrap();
    clock.pass(at.duration_since(clock.now()));
    shop.jobs();
    shop.till.works();
    let order_id = shop.owes().order_id;
    shop.till.stripe.meets(&[]);
    // The desk cannot take it a second time, and may still let go of it.
    assert_eq!(refused(shop.pays(&order_id)), ProblemCode::WrongMoment);
    let waive = WaivePeriod {
        order_id: order_id.clone(),
    };
    assert!(shop.till.act(ANA, &waive).is_ok());
    shop.waits(minutes(10));
    assert_eq!(
        (shop.till.stripe.paid(), shop.till.stripe.refunded()),
        (2, 10_000)
    );
    assert_eq!(shop.checks(&order_id).order.state, OrderState::Void);
    assert_eq!(shop.holds("receivable"), 0);
}

/// The membership goes along, and the card it was charged to does not, here or at Stripe.
#[test]
fn a_join_forgets_the_card_at_stripe_too() {
    let shop = club();
    let known = "SELECT count(*) AS n FROM payment_customers";
    assert_eq!((shop.cards().len(), shop.till.stripe.cards()), (1, 1));
    let join = JoinRecords {
        keep_id: id(CY),
        other_id: id(BO),
    };
    assert_eq!(shop.till.act(ANA, &join).map(|_| ()), Ok(()));
    shop.waits(minutes(1));
    assert_eq!(shop.till.stripe.cards(), 0);
    assert_eq!(shop.till.office.studio.count(known), 0);
    let cards: SavedCards = read(shop.till.asks::<ListMyCards>(CY, ""));
    assert_eq!(cards.items, []);
    let members: Memberships = read(shop.till.asks::<ListMyMemberships>(CY, ""));
    assert_eq!(members.items.len(), 1);
}

#[test]
fn nobody_is_let_in_while_something_is_being_paid() {
    let shop = club();
    let studio = &shop.till.office.studio;
    let let_in = LetClientIn {
        person_id: id(BO),
        contact_point_id: id(9),
    };
    studio.script("UPDATE payments SET state = 'processing'");
    let refused = shop.till.act(ANA, &let_in);
    assert_eq!(code(refused), Some(ProblemCode::WrongMoment));
    studio.script("UPDATE payments SET state = 'succeeded'");
    assert_eq!(shop.till.act(ANA, &let_in).map(|_| ()), Ok(()));
    shop.waits(minutes(1));
    assert_eq!((shop.cards().len(), shop.till.stripe.cards()), (0, 0));
}

/// A card that was typed in and never read here belongs to whoever had the account before.
#[test]
fn whoever_is_let_in_does_not_get_the_card_that_waited_at_stripe() {
    let shop = club();
    let studio = &shop.till.office.studio;
    studio.script("DELETE FROM payment_methods; DELETE FROM payment_customers;");
    let asked = format!("studio_id={}", shop.studio());
    let customer = || {
        assert!(shop.till.asks::<GetSaveCardForm>(BO, &asked).is_ok());
        let all = studio.store.0.look(|tx| {
            let sql = "SELECT provider_customer AS known FROM payment_customers";
            tx.rows(sql, &[], |row| row.text("known"))
        });
        all.unwrap().remove(0)
    };
    let before = customer();
    assert_eq!(customer(), before);
    // The form stood open for longer than we look.
    shop.waits(minutes(16));
    shop.till.stripe.saves_card(&before);
    let let_in = LetClientIn {
        person_id: id(BO),
        contact_point_id: id(9),
    };
    assert_eq!(shop.till.act(ANA, &let_in).map(|_| ()), Ok(()));
    assert_ne!(customer(), before);
    shop.waits(minutes(16));
    assert_eq!(shop.cards(), []);
}

/// Someone opens the form and leaves it. Once we asked, it counts as no card.
#[test]
fn a_form_that_was_only_opened_is_no_card() {
    let shop = club();
    let unread = "SELECT count(*) AS n FROM payment_customers WHERE read_at IS NULL";
    let studio = &shop.till.office.studio;
    assert_eq!(studio.count(unread), 0);
    let asked = format!("studio_id={}", shop.studio());
    assert!(shop.till.asks::<GetSaveCardForm>(BO, &asked).is_ok());
    assert_eq!(studio.count(unread), 1);
    shop.waits(minutes(16));
    assert_eq!(studio.count(unread), 0);
}
