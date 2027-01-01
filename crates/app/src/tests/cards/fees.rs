//! Fees for late cancels and missed visits: who owes one, when, and what a card pays by itself.

use openmind_contract::bookings::{
    AgreedFees, BookSession, BookingCancelled, BookingMade, CancelBooking, CheckIn, FeeTerms,
    ForgiveBooking, GetFeeTerms, GetRoster, MarkNoShow, Roster, SetBookingRules, UsePass,
};
use openmind_contract::sales::{Bills, LetBillGo, ListMyBills};
use openmind_contract::schedule::CancelSession;
use openmind_core::access::ApiScope;
use openmind_core::booking::policy::{BookingPolicy, FeeFor, LateRule, MissedRule};
use openmind_core::id::{ApiGrant, Booking, Session};
use openmind_core::money::Cents;
use openmind_testkit::stripe::{EMPTY_CARD, GOOD_CARD};

use super::super::booking::{Desk, booking};
use super::super::office::wrong;
use super::super::products::cents;
use super::boxed::on_site;
use super::buying::{Shop, minutes};
use super::*;

/// The class is on Friday the 8th at six in the evening.
const TOO_LATE: &str = "2027-01-08T15:00:00Z";
const AFTER_IT: &str = "2027-01-09T00:30:00Z";
const SETTLED: &str = "2027-01-10";

/// Bo at a studio where a late cancel costs $15 and a missed visit $20.
struct Studio {
    shop: Shop,
    class: Id<Session>,
}

fn fees(fee_for: FeeFor) -> BookingPolicy {
    BookingPolicy {
        late_cancel: LateRule::Fee,
        no_show: MissedRule::Fee,
        late_fee: cents(1_500),
        no_show_fee: cents(2_000),
        fee_for,
        ..BookingPolicy::default()
    }
}

fn open_with(fee_for: FeeFor, is_unlimited: bool) -> Studio {
    let desk = Desk::open();
    let class = desk.class("2027-01-08", 3);
    let office = desk.classes.office;
    office.studio.script(
        "DELETE FROM session_staff; DELETE FROM role_grants WHERE role = 'instructor';
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         VALUES ('cpt_00000000090000000000000000', 'per_00000000020000000000000000', 'email',
           'bo@example.com', 1);",
    );
    office.studio.script(
        "INSERT INTO entitlements
         SELECT 'pas' || substr(person_id, 4), person_id, 'prd_00000000010000000000000000',
           'mer_00000000010000000000000000', 'courtesy', NULL, 5, 0, '2027-01-01', NULL,
           'active', 0
         FROM people WHERE given_name = 'Bo';",
    );
    if is_unlimited {
        let no_limit = "UPDATE entitlements SET uses_granted = NULL;";
        office.studio.script(no_limit);
    }
    let studio = Studio {
        shop: Shop::of(office, id(1)),
        class,
    };
    studio.rules(fees(fee_for));
    studio
}

/// Where everyone pays a fee, and Bo has five visits.
fn open() -> Studio {
    open_with(FeeFor::Everyone, false)
}

/// A visit split off from a membership whose visits have no limit.
const SPLIT_OF_UNLIMITED: &str = r#"UPDATE products SET kind = 'membership',
  terms_json = '{"type":"membership","every":{"type":"months","count":1},"uses":{"type":"unlimited"},"commitment":null,"freeze":{"type":"never"},"sign_up_fee":0,"rollover":null}'
  WHERE product_id = 'prd_00000000010000000000000000';"#;

/// A visit split off from a membership whose visits are counted.
const SPLIT_OF_COUNTED: &str = r#"UPDATE products SET kind = 'membership',
  terms_json = '{"type":"membership","every":{"type":"months","count":1},"uses":{"type":"count","count":10},"commitment":null,"freeze":{"type":"never"},"sign_up_fee":0,"rollover":null}'
  WHERE product_id = 'prd_00000000010000000000000000';"#;

/// The pass of Bo's visit, as a split off of the pass that paid for it.
const SPLIT_OFF: &str = "UPDATE entitlements SET source = 'import',
  source_id = CASE WHEN uses_granted IS NULL THEN 'split/unlimited/'
    ELSE 'split/' END || (SELECT booking_id FROM bookings
    WHERE person_id = 'per_00000000020000000000000000' ORDER BY booking_id LIMIT 1),
  uses_granted = 1
  WHERE person_id = 'per_00000000020000000000000000';";

impl Studio {
    fn act<C: Command>(&self, person: u8, command: &C) {
        assert_eq!(code(self.shop.till.act(person, command)), None);
    }

    fn rules(&self, policy: BookingPolicy) {
        let version = "SELECT version AS n FROM studios WHERE slug = 'x'";
        let version = self.shop.till.office.studio.count(version);
        self.act(
            ANA,
            &SetBookingRules {
                studio_id: id(1),
                rules: policy.into(),
                version: u32::try_from(version).unwrap(),
            },
        );
    }

    fn has_a_card(&self, card: &'static str) {
        self.shop.saves_another();
        self.shop.till.stripe.turns(card);
        assert_eq!(self.shop.checks_cards().len(), 1);
    }

    fn books(&self, agrees_to_fees: Option<AgreedFees>) -> Id<Booking> {
        let wish = BookSession {
            agrees_to_fees,
            ..booking(&self.class)
        };
        read::<BookingMade>(self.shop.till.act(BO, &wish)).booking_id
    }

    /// What stands beside the button.
    fn agrees(&self) -> AgreedFees {
        let terms = self.terms();
        AgreedFees {
            late_cancel: terms.late_cancel,
            no_show: terms.no_show,
        }
    }

    fn terms(&self) -> FeeTerms {
        let asked = format!("studio_id={}", self.shop.studio());
        read(self.shop.till.asks::<GetFeeTerms>(BO, &asked))
    }

    fn goes_to(&self, moment: &str) {
        let clock = &self.shop.till.clock;
        let moment: Timestamp = moment.parse().unwrap();
        clock.pass(moment.duration_since(clock.now()));
    }

    fn cancels_late(&self, booking: &Id<Booking>) -> BookingCancelled {
        self.goes_to(TOO_LATE);
        let booking_id = booking.clone();
        read(self.shop.till.act(BO, &CancelBooking { booking_id }))
    }

    fn is_missing(&self, booking: &Id<Booking>) -> BookingCancelled {
        self.goes_to(AFTER_IT);
        let missing = MarkNoShow {
            studio_id: id(1),
            booking_id: booking.clone(),
        };
        read(self.shop.till.act(ANA, &missing))
    }

    fn forgives(&self, booking: &Id<Booking>) {
        let forgive = ForgiveBooking {
            studio_id: id(1),
            booking_id: booking.clone(),
        };
        self.act(ANA, &forgive);
    }

    fn bills(&self) -> Bills {
        read(self.shop.till.asks::<ListMyBills>(BO, ""))
    }

    fn owes(&self) -> Vec<i64> {
        let bills = self.bills().items;
        bills.iter().map(|bill| bill.order.total.get()).collect()
    }

    /// What is owed, what came by card, and what is income.
    fn books_hold(&self) -> [i64; 3] {
        ["receivable", "provider_clearing", "revenue_fees"].map(|one| self.shop.holds(one))
    }

    fn visits_used(&self) -> i64 {
        let used = "SELECT coalesce(sum(uses), 0) AS n FROM entitlement_uses";
        self.shop.till.office.studio.count(used)
    }
}

#[test]
fn a_late_cancel_is_a_bill_once_the_visit_is_settled() {
    let studio = open();
    let booking = studio.books(None);
    let ended = studio.cancels_late(&booking);
    assert_eq!(
        (ended.fee, ended.visit_returned),
        (Some(cents(1_500)), true)
    );
    studio.shop.jobs();
    assert_eq!((studio.owes(), studio.visits_used()), (vec![], 0));
    studio.shop.on(SETTLED);
    assert_eq!(studio.owes(), [1_500]);
    assert_eq!(studio.books_hold(), [1_500, 0, -1_500]);
    let name = &studio.bills().items[0].order.lines[0].name;
    assert_eq!(name["en"], "Fee for a late cancel");
    assert_eq!(studio.shop.letters("Your bill, $15.00"), 1);
    // One day more, and it is still one fee.
    studio.shop.on("2027-01-11");
    assert_eq!(studio.owes(), [1_500]);
    studio.shop.till.office.books_agree();
}

#[test]
fn a_card_pays_the_fee_by_itself_if_they_agreed_to_as_much() {
    let studio = open();
    studio.has_a_card(GOOD_CARD);
    assert!(studio.terms().card.is_some());
    let booking = studio.books(Some(studio.agrees()));
    assert_eq!(studio.is_missing(&booking).fee, Some(cents(2_000)));
    studio.shop.on(SETTLED);
    assert_eq!(studio.owes(), Vec::<i64>::new());
    assert_eq!(studio.books_hold(), [0, 2_000, -2_000]);
    studio.shop.on("2027-01-12");
    assert_eq!(
        (
            studio.shop.tries(),
            studio.shop.letters("Your bill, $20.00")
        ),
        (1, 0)
    );
    studio.shop.till.office.books_agree();
}

#[test]
fn without_a_yes_to_as_much_no_card_is_charged() {
    let less = AgreedFees {
        late_cancel: Some(cents(1_499)),
        no_show: Some(cents(2_000)),
    };
    let nothing = AgreedFees {
        late_cancel: None,
        no_show: None,
    };
    for agreed in [None, Some(nothing), Some(less)] {
        let studio = open();
        studio.has_a_card(GOOD_CARD);
        let booking = studio.books(agreed);
        studio.cancels_late(&booking);
        studio.shop.on(SETTLED);
        assert_eq!((studio.owes(), studio.shop.tries()), (vec![1_500], 0));
    }
}

#[test]
fn a_card_that_is_declined_leaves_a_bill_and_is_not_tried_again() {
    let studio = open();
    studio.has_a_card(EMPTY_CARD);
    let booking = studio.books(Some(studio.agrees()));
    studio.cancels_late(&booking);
    for day in [SETTLED, "2027-01-11", "2027-01-20"] {
        studio.shop.on(day);
    }
    assert_eq!((studio.owes(), studio.shop.tries()), (vec![1_500], 1));
    assert_eq!(studio.shop.letters("Your bill, $15.00"), 1);
}

#[test]
fn only_a_pass_without_a_limit_costs_a_fee_where_the_studio_wants_that() {
    for (is_unlimited, fee, used) in [(true, Some(cents(2_000)), 0), (false, None, 1)] {
        let studio = open_with(FeeFor::NoLimit, is_unlimited);
        let booking = studio.books(None);
        let ended = studio.is_missing(&booking);
        assert_eq!((ended.fee, ended.visit_returned), (fee, fee.is_some()));
        assert_eq!(studio.visits_used(), used);
        studio.shop.on(SETTLED);
        assert_eq!(studio.owes().len(), usize::from(fee.is_some()));
    }
}

#[test]
fn a_visit_split_off_a_membership_without_a_limit_counts_as_one() {
    for (product, is_unlimited) in [
        (Some(SPLIT_OF_UNLIMITED), true),
        (Some(SPLIT_OF_COUNTED), false),
        (None, false),
    ] {
        let studio = open_with(FeeFor::NoLimit, is_unlimited);
        let booking = studio.books(None);
        if let Some(product) = product {
            studio.shop.till.office.studio.script(product);
        }
        studio.shop.till.office.studio.script(SPLIT_OFF);
        let ended = studio.is_missing(&booking);
        let fee = is_unlimited.then_some(cents(2_000));
        assert_eq!((ended.fee, ended.visit_returned), (fee, is_unlimited));
        assert_eq!(studio.visits_used(), i64::from(!is_unlimited));
        studio.shop.on(SETTLED);
        assert_eq!(studio.owes().len(), usize::from(is_unlimited));
    }
}

#[test]
fn whoever_was_not_checked_in_owes_it_without_anyone_marking_them() {
    let studio = open();
    studio.books(None);
    studio.shop.on(SETTLED);
    assert_eq!((studio.owes(), studio.visits_used()), (vec![2_000], 0));
}

#[test]
fn a_fee_is_gone_when_the_desk_lets_it_pass_or_they_came_after_all() {
    let studio = open();
    let booking = studio.books(None);
    studio.is_missing(&booking);
    studio.act(
        ANA,
        &CheckIn {
            studio_id: id(1),
            booking_id: booking,
        },
    );
    studio.shop.on(SETTLED);
    assert_eq!((studio.owes(), studio.visits_used()), (vec![], 1));

    let studio = open();
    let booking = studio.books(None);
    studio.cancels_late(&booking);
    studio.forgives(&booking);
    studio.shop.on(SETTLED);
    assert_eq!((studio.owes(), studio.visits_used()), (vec![], 0));
}

#[test]
fn a_fee_can_be_let_go_or_given_back_later() {
    let studio = open();
    let booking = studio.books(None);
    studio.cancels_late(&booking);
    studio.shop.on(SETTLED);
    let order_id = studio.bills().items.remove(0).order.order_id;
    studio.act(ANA, &LetBillGo { order_id });
    assert_eq!((studio.owes(), studio.books_hold()), (vec![], [0, 0, 0]));

    let studio = open();
    studio.has_a_card(GOOD_CARD);
    let booking = studio.books(Some(studio.agrees()));
    studio.cancels_late(&booking);
    studio.shop.on(SETTLED);
    assert_eq!(studio.books_hold(), [0, 1_500, -1_500]);
    studio.forgives(&booking);
    studio.shop.waits(minutes(2));
    assert_eq!(studio.shop.till.stripe.refunded(), 1_500);
    studio.shop.till.office.books_agree();
}

#[test]
fn whoever_takes_the_place_again_owes_nothing_and_a_cancelled_class_costs_nobody() {
    let studio = open();
    let booking = studio.books(None);
    studio.cancels_late(&booking);
    let again = studio.books(None);
    studio.goes_to(AFTER_IT);
    studio.act(
        ANA,
        &CheckIn {
            studio_id: id(1),
            booking_id: again,
        },
    );
    studio.shop.on(SETTLED);
    assert_eq!((studio.owes(), studio.visits_used()), (vec![], 1));

    let studio = open();
    let booking = studio.books(None);
    studio.cancels_late(&booking);
    let cancel = CancelSession {
        session_id: studio.class.clone(),
        ..CancelSession::example()
    };
    studio.act(ANA, &cancel);
    studio.shop.on(SETTLED);
    assert_eq!(studio.owes(), Vec::<i64>::new());
}

#[test]
fn a_fee_has_an_amount_and_its_tax_stands_beside_the_button() {
    let studio = open();
    let without = BookingPolicy {
        late_fee: Cents::ZERO,
        ..fees(FeeFor::Everyone)
    };
    let version = "SELECT version AS n FROM studios WHERE slug = 'x'";
    let version = studio.shop.till.office.studio.count(version);
    let set = SetBookingRules {
        studio_id: id(1),
        rules: without.into(),
        version: u32::try_from(version).unwrap(),
    };
    let refused = wrong(studio.shop.till.act(ANA, &set));
    assert_eq!(refused[0].0, "rules.late_fee");
    studio.shop.till.office.studio.script(
        "UPDATE merchants SET tax_mode = 'exclusive';
         INSERT INTO tax_rates (tax_rate_id, merchant_id, name, rate_millionths, from_on)
         VALUES ('tax_00000000010000000000000000', 'mer_00000000010000000000000000', 'Sales',
           100000, '2026-01-01');
         UPDATE products SET tax_rate_id = 'tax_00000000010000000000000000' WHERE kind = 'fee';",
    );
    let terms = studio.terms();
    assert_eq!(
        (terms.late_cancel, terms.no_show, terms.card),
        (Some(cents(1_650)), Some(cents(2_200)), None)
    );
    let booking = studio.books(None);
    studio.cancels_late(&booking);
    studio.shop.on(SETTLED);
    assert_eq!(studio.owes(), [1_650]);
}

#[test]
fn a_yes_that_comes_from_a_website_charges_no_card() {
    let studio = open();
    studio.has_a_card(GOOD_CARD);
    let wish = BookSession {
        agrees_to_fees: Some(studio.agrees()),
        ..booking(&studio.class)
    };
    let made: BookingMade = read(on_site(&studio.shop, &wish));
    studio.cancels_late(&made.booking_id);
    studio.shop.on(SETTLED);
    assert_eq!((studio.owes(), studio.shop.tries()), (vec![1_500], 0));
}

#[test]
fn a_no_takes_an_earlier_yes_back() {
    let studio = open();
    studio.has_a_card(GOOD_CARD);
    let booking = studio.books(Some(studio.agrees()));
    // Who opens the class again and leaves the box empty said no.
    let no = AgreedFees {
        late_cancel: None,
        no_show: None,
    };
    studio
        .shop
        .till
        .office
        .studio
        .script("UPDATE bookings SET state = 'offered', hold_expires_at = 1799500000000;");
    assert_eq!(studio.books(Some(no)), booking);
    studio.cancels_late(&booking);
    studio.shop.on(SETTLED);
    assert_eq!((studio.owes(), studio.shop.tries()), (vec![1_500], 0));
}

#[test]
fn an_assistant_hears_the_fees_and_nothing_of_the_card() {
    let studio = open();
    studio.has_a_card(GOOD_CARD);
    let office = &studio.shop.till.office;
    let actor = Actor::Agent {
        person: id(BO),
        roles: Vec::new(),
        held_back: Vec::new(),
        grant: id::<ApiGrant>(1),
        scopes: vec![ApiScope::MySchedule],
    };
    let ask = Ask {
        now: studio.shop.till.clock.now(),
        ..office.studio.ask(&actor)
    };
    let sent = Sent {
        input: Input::Pairs(&format!("studio_id={}", studio.shop.studio())),
        idempotency_key: None,
    };
    let terms: FeeTerms = read(answer::<GetFeeTerms>(&office.studio.store, &ask, sent));
    assert_eq!((terms.no_show, terms.card), (Some(cents(2_000)), None));
}

#[test]
fn a_fee_waits_for_a_session_that_was_moved_to_another_day() {
    let studio = open();
    let booking = studio.books(None);
    studio.cancels_late(&booking);
    studio.shop.till.office.studio.script(
        "UPDATE sessions SET starts_at = starts_at + 604800000, ends_at = ends_at + 604800000;",
    );
    studio.shop.on(SETTLED);
    assert_eq!(studio.owes(), Vec::<i64>::new());
    studio.shop.on("2027-01-17");
    assert_eq!(studio.owes(), [1_500]);
}

#[test]
fn who_is_no_client_any_more_is_not_charged() {
    let studio = open();
    studio.has_a_card(GOOD_CARD);
    let booking = studio.books(Some(studio.agrees()));
    studio.cancels_late(&booking);
    let office = &studio.shop.till.office;
    office
        .studio
        .script("UPDATE people SET state = 'archived' WHERE given_name = 'Bo';");
    studio.shop.on(SETTLED);
    assert_eq!(studio.shop.tries(), 0);
    assert_eq!(studio.books_hold(), [1_500, 0, -1_500]);
}

#[test]
fn the_desk_sees_what_it_can_still_let_pass() {
    let studio = open();
    let booking = studio.books(None);
    studio.cancels_late(&booking);
    let asked = format!(
        "studio_id={}&session_id={}",
        studio.shop.studio(),
        studio.class
    );
    let roster = || read::<Roster>(studio.shop.till.asks::<GetRoster>(ANA, &asked)).items;
    let fee = roster().remove(0).fee.unwrap();
    assert_eq!((fee.amount, fee.currency.as_str()), (cents(1_500), "USD"));
    assert_eq!(fee.due_at, "2027-01-10T00:00:00Z".parse().unwrap());
    let use_pass = UsePass {
        studio_id: id(1),
        booking_id: booking.clone(),
        pass_id: None,
    };
    let refused = studio.shop.till.act(ANA, &use_pass);
    assert_eq!(code(refused), Some(ProblemCode::NotOpen));
    studio.forgives(&booking);
    assert_eq!(roster(), []);
}
