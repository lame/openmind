//! A place in a class is kept while someone pays for it.

use std::num::{NonZeroU8, NonZeroU16};

use openmind_contract::bookings::{
    BookForClient, BookingMade, BookingOptions, Bookings, CancelBooking, GetBookingOptions,
    ListMyBookings, Outlook,
};
use openmind_contract::checkout::{Checkout, LeaveCheckout, StartCheckout};
use openmind_contract::products::{CoverageLine, CreateProduct, ForSale};
use openmind_core::booking::BookingState;
use openmind_core::booking::policy::{BookingPolicy, WithoutPass};
use openmind_core::id::{Booking, Order, Product, Session};
use openmind_core::money::Cents;
use openmind_core::order::OrderState;
use openmind_core::product::{
    BillingInterval, FreezePolicy, Lasts, MembershipTerms, ProductTerms, StartsOn, UsesPerPeriod,
    Validity,
};
use openmind_testkit::stripe::GOOD_CARD;

use super::super::booking::{Desk, EVE, booking};
use super::super::office::CY;
use super::super::products::on_sale;
use super::boxed::{Frame, at_box, in_box, on_site};
use super::buying::{PAID, Shop, minutes, stands};
use super::*;
use crate::products::ListForSale;
use openmind_contract::payment_box::StartSavedCard;

/// Bo at a studio where a pack for $100 pays for any class, and whoever has no pass pays at once.
/// Its classes have one place each.
struct Studio {
    shop: Shop,
    classes: Vec<Id<Session>>,
}

fn any_class() -> CreateProduct {
    let anything = CoverageLine {
        service_id: None,
        service_tag_id: None,
        appointment_option_id: None,
        studio_id: None,
        includes_video: false,
    };
    CreateProduct {
        coverage: vec![anything],
        ..on_sale(10_000)
    }
}

fn open(classes: usize) -> Studio {
    let desk = Desk::open();
    let days = ["2027-01-08", "2027-01-09", "2027-01-10", "2027-01-11"];
    let classes = days.iter().take(classes);
    let classes = classes.map(|day| desk.class(day, 1)).collect();
    desk.classes
        .office
        .studio
        .script("DELETE FROM session_staff; DELETE FROM role_grants WHERE role = 'instructor';");
    let pack = desk.classes.office.sells(&any_class());
    let shop = Shop::of(desk.classes.office, pack);
    let desk = Studio { shop, classes };
    desk.pays_online();
    desk
}

impl Studio {
    fn pays_online(&self) {
        self.without_a_pass(WithoutPass::PayOnline);
    }

    fn without_a_pass(&self, without_pass: WithoutPass) {
        let office = &self.shop.till.office;
        let version = "SELECT version AS n FROM studios WHERE slug = 'x'";
        let policy = BookingPolicy {
            without_pass,
            ..BookingPolicy::default()
        };
        let rules = openmind_contract::bookings::SetBookingRules {
            studio_id: id(1),
            rules: policy.into(),
            version: u32::try_from(office.studio.count(version)).unwrap(),
        };
        assert!(self.shop.till.act(ANA, &rules).is_ok());
    }

    fn books(&self, person: u8, class: usize) -> Outcome {
        self.shop.till.act(person, &booking(&self.classes[class]))
    }

    /// Keeps a place for Bo.
    fn keeps(&self, class: usize) -> Id<Booking> {
        let made: BookingMade = read(self.books(BO, class));
        assert_eq!(made.state, BookingState::Held);
        assert!(made.kept_until.is_some());
        made.booking_id
    }

    fn wants(&self, booking: &Id<Booking>) -> StartCheckout {
        StartCheckout {
            booking_id: Some(booking.clone()),
            ..self.shop.wants()
        }
    }

    fn starts(&self, booking: &Id<Booking>) -> Id<Order> {
        let begun: Checkout = read(self.shop.till.act(BO, &self.wants(booking)));
        assert_eq!(begun.order.state, OrderState::AwaitingPayment);
        begun.order.order_id
    }

    fn pays(&self, order: &Id<Order>) {
        self.shop.till.works();
        assert!(self.shop.till.stripe.fills_in("pi_000", GOOD_CARD));
        assert_eq!(stands(&self.shop.checks(order)), PAID);
    }

    fn state(&self, person: u8) -> Option<BookingState> {
        let all: Bookings = read(self.shop.till.asks::<ListMyBookings>(person, ""));
        all.coming.first().map(|one| one.state)
    }

    fn visits_left(&self) -> Option<u32> {
        let passes: openmind_contract::bookings::Passes = read(
            self.shop
                .till
                .asks::<openmind_contract::bookings::ListMyPasses>(BO, ""),
        );
        passes.items.first().and_then(|pass| pass.left)
    }

    /// Bo's own pass with five visits, from the staff.
    fn gives_bo_a_pass(&self) {
        self.shop.till.office.studio.script(
            "INSERT INTO entitlements
             SELECT 'pas' || substr(person_id, 4), person_id, 'prd_00000000010000000000000000',
               'mer_00000000010000000000000000', 'courtesy', NULL, 5, 0, '2027-01-01', NULL,
               'active', 0
             FROM people WHERE given_name = 'Bo';",
        );
    }

    fn gives_eve_and_cy_passes(&self) {
        self.shop.till.office.studio.script(
            "INSERT INTO entitlements
             SELECT 'pas' || substr(person_id, 4), person_id, 'prd_00000000010000000000000000',
               'mer_00000000010000000000000000', 'courtesy', NULL, 5, 0, '2027-01-01', NULL,
               'active', 0
             FROM people WHERE given_name IN ('Eve', 'Cy');",
        );
    }

    fn options(&self, class: usize) -> BookingOptions {
        let asked = format!("session_id={}", self.classes[class]);
        read(self.shop.till.asks::<GetBookingOptions>(BO, &asked))
    }
}

#[test]
fn paid_means_booked() {
    let studio = open(1);
    let options = studio.options(0);
    let pack = studio.shop.wants().lines[0].product_id.clone();
    assert_eq!(
        (options.outlook, &options.offers),
        (Outlook::PayNow, &vec![pack])
    );
    let place = studio.keeps(0);
    assert_eq!(studio.options(0).offers, options.offers);
    // Nobody else gets it meanwhile.
    assert_eq!(code(studio.books(EVE, 0)), Some(ProblemCode::SessionFull));
    let order = studio.starts(&place);
    assert_eq!(studio.state(BO), Some(BookingState::Held));
    studio.pays(&order);
    assert_eq!(studio.state(BO), Some(BookingState::Booked));
    assert_eq!(studio.visits_left(), Some(9));
    studio.shop.waits(minutes(15));
    assert_eq!(studio.state(BO), Some(BookingState::Booked));
}

#[test]
fn the_page_that_takes_the_money_knows_about_the_place() {
    let studio = open(1);
    let order = studio.starts(&studio.keeps(0));
    let before = studio.shop.checks(&order).place.unwrap();
    assert_eq!(before.state, BookingState::Held);
    assert!(before.kept_until.is_some());
    studio.pays(&order);
    let after = studio.shop.checks(&order).place.unwrap();
    assert_eq!(
        (after.state, after.kept_until),
        (BookingState::Booked, None)
    );
}

#[test]
fn credit_that_is_enough_books_at_once() {
    let studio = open(1);
    let office = &studio.shop.till.office;
    assert!(office.gives_credit(BO, 10_000).is_ok());
    let wanted = StartCheckout {
        use_credit: true,
        ..studio.wants(&studio.keeps(0))
    };
    let done: Checkout = read(studio.shop.till.act(BO, &wanted));
    assert_eq!(done.order.state, OrderState::Paid);
    assert_eq!(studio.state(BO), Some(BookingState::Booked));
}

#[test]
fn what_does_not_pay_for_the_place_is_refused_before_any_money_moves() {
    let studio = open(1);
    let place = studio.keeps(0);
    let till = &studio.shop.till;
    let other = CoverageLine {
        service_id: Some(id(9)),
        ..any_class().coverage[0].clone()
    };
    till.office.studio.script(
        "INSERT INTO services VALUES ('svc_00000000090000000000000000', 'class', 'other', '{}',
           60, 10, 'in_person', NULL, NULL, 1)",
    );
    let elsewhere = till.office.sells(&CreateProduct {
        coverage: vec![other],
        ..on_sale(500)
    });
    let mut wrong = studio.wants(&place);
    wrong.lines[0].product_id = elsewhere;
    assert_eq!(code(till.act(BO, &wrong)), Some(ProblemCode::DoesNotFit));
    // Nor for a place of someone else, or for one that is not there.
    let theirs = till.act(EVE, &studio.wants(&place));
    assert_eq!(code(theirs), Some(ProblemCode::DoesNotFit));
    let nothing = till.act(BO, &studio.wants(&id(9)));
    assert_eq!(code(nothing), Some(ProblemCode::DoesNotFit));
    till.clock.pass(minutes(10));
    let late = till.act(BO, &studio.wants(&place));
    assert_eq!(code(late), Some(ProblemCode::WrongMoment));
}

#[test]
fn who_pays_after_the_ten_minutes_still_gets_a_free_place() {
    let studio = open(1);
    let order = studio.starts(&studio.keeps(0));
    studio.shop.waits(minutes(11));
    assert_eq!(studio.state(BO), None);
    studio.pays(&order);
    assert_eq!(studio.state(BO), Some(BookingState::Booked));
    assert_eq!(studio.visits_left(), Some(9));
}

#[test]
fn who_pays_when_the_place_is_gone_is_first_in_line() {
    let studio = open(1);
    let order = studio.starts(&studio.keeps(0));
    studio.shop.waits(minutes(11));
    // Eve and Cy have passes.
    studio.gives_eve_and_cy_passes();
    let taken: BookingMade = read(studio.books(EVE, 0));
    let mut waits = booking(&studio.classes[0]);
    waits.wait = true;
    assert!(studio.shop.till.act(CY, &waits).is_ok());
    studio.pays(&order);
    assert_eq!(studio.state(BO), Some(BookingState::Waitlisted));
    let place = studio.shop.checks(&order).place.unwrap();
    assert_eq!(place.state, BookingState::Waitlisted);
    assert_eq!(studio.visits_left(), Some(10));
    let booking_id = taken.booking_id;
    let gone = studio.shop.till.act(EVE, &CancelBooking { booking_id });
    assert!(gone.is_ok());
    assert_eq!(studio.state(BO), Some(BookingState::Booked));
    assert_eq!(studio.state(CY), Some(BookingState::Waitlisted));
}

#[test]
fn a_place_that_was_given_up_does_not_come_back_with_the_payment() {
    let studio = open(1);
    let place = studio.keeps(0);
    let order = studio.starts(&place);
    let left = CancelBooking { booking_id: place };
    assert!(studio.shop.till.act(BO, &left).is_ok());
    studio.pays(&order);
    assert_eq!(studio.state(BO), None);
    assert_eq!(studio.visits_left(), Some(10));
}

#[test]
fn one_place_has_one_order_at_a_time() {
    let studio = open(1);
    let place = studio.keeps(0);
    let first = studio.starts(&place);
    assert_eq!(studio.starts(&place), first);
    studio.shop.till.works();
    let mut two = studio.wants(&place);
    two.lines[0].quantity = 2;
    let second: Checkout = read(studio.shop.till.act(BO, &two));
    assert_ne!(second.order.order_id, first);
    studio.shop.till.works();
    // The form of the first takes no money any more.
    assert!(!studio.shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    let left = studio.shop.checks(&first);
    assert_eq!(left.order.state, OrderState::Void);
    assert!(studio.shop.till.stripe.fills_in("pi_001", GOOD_CARD));
    let paid = studio.shop.checks(&second.order.order_id);
    assert_eq!(stands(&paid), PAID);
    assert_eq!(studio.state(BO), Some(BookingState::Booked));
}

#[test]
fn nobody_keeps_more_than_three_places() {
    let studio = open(4);
    for class in 0..3 {
        studio.keeps(class);
    }
    let fourth = studio.books(BO, 3);
    assert_eq!(code(fourth), Some(ProblemCode::TooManyRequests));
    // Nothing of the try is left.
    assert!(studio.books(EVE, 3).is_ok());
    studio.shop.till.clock.pass(minutes(10));
    let again: BookingMade = read(studio.books(BO, 2));
    assert_eq!(again.state, BookingState::Held);
}

#[test]
fn what_a_website_writes_with_an_order_comes_back() {
    let studio = open(1);
    let office = &studio.shop.till.office;
    office.lists_the_website();
    let mut wanted = studio.shop.wants();
    wanted
        .site_data
        .insert("campaign".to_owned(), "spring".to_owned());
    let refused = office.act(BO, &wanted);
    assert_eq!(wrong(refused)[0].0, "site_data");
    let begun: Checkout = read(office.act_on_site(BO, &wanted));
    let site = begun.order.site.unwrap();
    assert_eq!((site.site_id, site.data), (id(1), wanted.site_data.clone()));
    for more in 0..10 {
        wanted.site_data.insert(more.to_string(), String::new());
    }
    let refused = office.act_on_site(BO, &wanted);
    assert_eq!(wrong(refused)[0].0, "site_data");
}

/// Something else that would pay for any class, if it is good for long enough.
fn sells(studio: &Studio, terms: ProductTerms) -> Id<Product> {
    studio.shop.till.office.sells(&CreateProduct {
        terms,
        ..any_class()
    })
}

fn drop_in(lasts: Lasts, starts: StartsOn) -> ProductTerms {
    ProductTerms::DropIn {
        valid: Validity { lasts, starts },
    }
}

#[test]
fn only_what_is_good_on_the_day_of_the_class_is_offered() {
    let studio = open(1);
    let one = NonZeroU16::MIN;
    let days = |count| Lasts::Days(NonZeroU16::new(count).unwrap());
    let too_short = sells(&studio, drop_in(days(1), StartsOn::Purchase));
    let from_use = sells(&studio, drop_in(days(1), StartsOn::FirstUse));
    let long = sells(&studio, drop_in(days(60), StartsOn::Purchase));
    let member = |weeks| {
        ProductTerms::Membership(MembershipTerms {
            every: BillingInterval::Weeks(NonZeroU8::new(weeks).unwrap()),
            uses: UsesPerPeriod::Count(one),
            commitment: None,
            freeze: FreezePolicy::Never,
            sign_up_fee: Cents::ZERO,
            rollover: None,
        })
    };
    let member = sells(&studio, member(4));
    let offers = studio.options(0).offers;
    assert!(!offers.contains(&too_short));
    for good in [&from_use, &long, &member] {
        assert!(offers.contains(good), "{good}");
    }
    let mut wanted = studio.wants(&studio.keeps(0));
    wanted.lines[0].product_id = too_short;
    let refused = studio.shop.till.act(BO, &wanted);
    assert_eq!(code(refused), Some(ProblemCode::DoesNotFit));
    // Nobody has the same membership twice.
    studio.shop.till.office.studio.script(
        "INSERT INTO memberships SELECT 'mem_00000000010000000000000000', p.person_id, p.person_id,
           product_id, r.merchant_id, 'stu_00000000010000000000000000', 'active', '{}', NULL,
           1, '2027-01-01', '2027-02-01', NULL, NULL, NULL, NULL, 0, 1
         FROM products AS r, people AS p WHERE r.kind = 'membership' AND p.given_name = 'Bo'",
    );
    assert!(!studio.options(0).offers.contains(&member));
}

#[test]
fn whoever_keeps_the_place_again_pays_once() {
    let studio = open(1);
    let first = studio.starts(&studio.keeps(0));
    studio.shop.till.works();
    studio.shop.waits(minutes(11));
    let second = studio.starts(&studio.keeps(0));
    assert_ne!(first, second);
    studio.shop.till.works();
    // The form of the first order is still open, and that is the one they pay.
    assert!(studio.shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    assert_eq!(stands(&studio.shop.checks(&first)), PAID);
    assert_eq!(studio.state(BO), Some(BookingState::Booked));
    studio.shop.till.works();
    assert!(!studio.shop.till.stripe.fills_in("pi_001", GOOD_CARD));
    let left = studio.shop.checks(&second);
    assert_eq!(left.order.state, OrderState::Void);
    assert_eq!(studio.visits_left(), Some(9));
}

#[test]
fn an_order_that_is_being_given_up_still_books_if_it_is_paid() {
    let studio = open(1);
    let place = studio.keeps(0);
    let first = studio.starts(&place);
    studio.shop.till.works();
    let mut two = studio.wants(&place);
    two.lines[0].quantity = 2;
    assert!(studio.shop.till.act(BO, &two).is_ok());
    // Nobody has told Stripe yet.
    assert!(studio.shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    assert_eq!(stands(&studio.shop.checks(&first)), PAID);
    assert_eq!(studio.state(BO), Some(BookingState::Booked));
    studio.shop.till.works();
    assert_eq!(studio.shop.till.stripe.paid(), 1);
    assert_eq!(studio.shop.till.stripe.open(), 0);
}

#[test]
fn a_pass_that_comes_another_way_books_the_place_too() {
    let studio = open(2);
    studio.keeps(0);
    studio.shop.buys(None);
    assert_eq!(studio.state(BO), Some(BookingState::Booked));
    assert_eq!(studio.visits_left(), Some(9));
    // Or they press again, with a pass that staff gave them.
    let studio = open(1);
    let order = studio.starts(&studio.keeps(0));
    studio.shop.till.works();
    studio.gives_bo_a_pass();
    assert_eq!(studio.options(0).outlook, Outlook::UsesPass);
    let made: BookingMade = read(studio.books(BO, 0));
    assert_eq!(made.state, BookingState::Booked);
    assert_eq!(studio.visits_left(), Some(4));
    studio.shop.till.works();
    assert_eq!(studio.shop.checks(&order).order.state, OrderState::Void);
}

#[test]
fn whoever_gave_up_the_form_can_begin_again() {
    let studio = open(1);
    let place = studio.keeps(0);
    let first = studio.starts(&place);
    studio.shop.till.works();
    let order_id = first.clone();
    assert!(
        studio
            .shop
            .till
            .act(BO, &LeaveCheckout { order_id })
            .is_ok()
    );
    let again = studio.starts(&place);
    assert_ne!(again, first);
    studio.shop.till.works();
    assert!(studio.shop.till.stripe.fills_in("pi_001", GOOD_CARD));
    assert_eq!(stands(&studio.shop.checks(&again)), PAID);
    assert_eq!(studio.state(BO), Some(BookingState::Booked));
}

#[test]
fn a_place_given_up_after_its_time_does_not_come_back_either() {
    let studio = open(1);
    let place = studio.keeps(0);
    let order = studio.starts(&place);
    studio.shop.waits(minutes(11));
    let left = CancelBooking { booking_id: place };
    assert!(studio.shop.till.act(BO, &left).is_ok());
    studio.pays(&order);
    assert_eq!(studio.state(BO), None);
    assert_eq!(studio.visits_left(), Some(10));
}

#[test]
fn whoever_needs_a_pass_first_hears_which_ones_they_can_buy() {
    let studio = open(1);
    studio.without_a_pass(WithoutPass::Refuse);
    let options = studio.options(0);
    assert_eq!(options.problem, Some(ProblemCode::NoUsablePass));
    let pack = std::slice::from_ref(&studio.shop.pack);
    assert_eq!(options.offers, pack);
    let office = &studio.shop.till.office;
    let all: ForSale = read(office.look::<ListForSale>(BO));
    assert!(all.takes_cards);
    office
        .studio
        .script("UPDATE connections SET state = 'needs_sign_in'");
    assert_eq!(studio.options(0).offers, []);
    let all: ForSale = read(office.look::<ListForSale>(BO));
    assert!(!all.takes_cards);
}

#[test]
fn nobody_keeps_a_place_that_can_not_be_paid() {
    let studio = open(1);
    studio
        .shop
        .till
        .office
        .studio
        .script("UPDATE connections SET state = 'needs_sign_in'");
    assert_eq!(studio.options(0).outlook, Outlook::NotPossible);
    let refused = studio.books(BO, 0);
    assert_eq!(code(refused), Some(ProblemCode::NoUsablePass));
    // And the owner can still change the other rules.
    studio.pays_online();
}

#[test]
fn a_line_waits_while_cards_are_not_taken() {
    let studio = open(1);
    studio.gives_eve_and_cy_passes();
    let taken: BookingMade = read(studio.books(EVE, 0));
    let mut waits = booking(&studio.classes[0]);
    waits.wait = true;
    assert!(studio.shop.till.act(BO, &waits).is_ok());
    let office = &studio.shop.till.office.studio;
    office.script("UPDATE connections SET state = 'needs_sign_in'");
    let booking_id = taken.booking_id;
    let gone = studio.shop.till.act(EVE, &CancelBooking { booking_id });
    assert!(gone.is_ok());
    assert_eq!(studio.state(BO), Some(BookingState::Waitlisted));
}

#[test]
fn money_on_its_way_pays_for_what_the_desk_booked_meanwhile() {
    let studio = open(1);
    let order = studio.starts(&studio.keeps(0));
    studio.shop.till.works();
    assert!(studio.shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    let at_desk = BookForClient {
        session_id: studio.classes[0].clone(),
        person_id: id(BO),
        ..BookForClient::example()
    };
    let made: BookingMade = read(studio.shop.till.act(ANA, &at_desk));
    assert_eq!(made.state, BookingState::Booked);
    assert_eq!(stands(&studio.shop.checks(&order)), PAID);
    assert_eq!(studio.visits_left(), Some(9), "the visit is not paid twice");
    let place = studio.shop.checks(&order).place.unwrap();
    assert_eq!(place.state, BookingState::Booked);
}

#[test]
fn a_place_that_ran_out_and_is_booked_again_is_not_paid_twice() {
    let studio = open(1);
    let order = studio.starts(&studio.keeps(0));
    studio.shop.till.works();
    studio.shop.waits(minutes(11));
    studio.gives_bo_a_pass();
    let made: BookingMade = read(studio.books(BO, 0));
    assert_eq!(made.state, BookingState::Booked);
    studio.shop.till.works();
    assert_eq!(studio.shop.checks(&order).order.state, OrderState::Void);
}

#[test]
fn the_place_that_is_kept_is_the_one_they_get() {
    let studio = open(1);
    studio.keeps(0);
    let sql = "UPDATE bookings SET attendance_mode = 'online'";
    studio.shop.till.office.studio.script(sql);
    studio.gives_bo_a_pass();
    let made: BookingMade = read(studio.books(BO, 0));
    assert_eq!(made.state, BookingState::Booked);
    let online = "SELECT count(*) AS n FROM bookings WHERE attendance_mode = 'online'";
    assert_eq!(studio.shop.till.office.studio.count(online), 1);
}

#[test]
fn a_place_is_paid_in_the_box_on_a_website_too() {
    let studio = open(1);
    studio.shop.till.office.lists_the_website();
    let place = studio.keeps(0);
    let begins = || read::<Checkout>(on_site(&studio.shop, &studio.wants(&place)));
    let begun = begins();
    assert!(begun.payment_box.is_some());
    assert_eq!(begun.place.as_ref().unwrap().state, BookingState::Held);
    let order = begun.order.order_id;
    assert_eq!(
        begins().order.order_id,
        order,
        "a page that is loaded again"
    );
    // Our own page has no box, so it begins another one.
    let ours = studio.starts(&place);
    assert_ne!(ours, order);
    assert_eq!(studio.shop.checks(&order).order.state, OrderState::Void);
    let again = begins();
    assert_ne!(again.order.order_id, order);
    studio.gives_bo_a_pass();
    let made: BookingMade = read(studio.books(BO, 0));
    assert_eq!(made.state, BookingState::Booked);
    let left = studio.shop.checks(&again.order.order_id);
    assert_eq!(left.order.state, OrderState::Void, "nobody pays in it now");
    assert!(left.payment_box.is_none());
}

#[test]
fn no_second_order_begins_while_a_card_is_asked() {
    let studio = open(1);
    studio.shop.till.office.lists_the_website();
    let mut wanted = studio.wants(&studio.keeps(0));
    let frame = Frame::of(studio.shop, &wanted);
    frame.presses("ctoken_good");
    wanted.lines[0].quantity = 2;
    let second = on_site(&frame.shop, &wanted);
    assert_eq!(code(second), Some(ProblemCode::WrongMoment));
    frame.shop.till.works();
    assert_eq!(frame.shop.till.stripe.paid(), 1);
}

#[test]
fn a_place_is_kept_longer_once_for_someone_who_reads_an_email() {
    let studio = open(1);
    let office = &studio.shop.till.office;
    office.lists_the_website();
    office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         VALUES ('cpt_00000000090000000000000000', 'per_00000000020000000000000000', 'email',
           'bo@example.com', 1);
         INSERT INTO payment_methods (payment_method_id, person_id, merchant_id, provider_ref,
           kind, brand, last4, expires, is_default, state)
         VALUES ('pmt_00000000010000000000000000', 'per_00000000020000000000000000',
           'mer_00000000010000000000000000', 'pm_000', 'card', 'visa', '4242', '2030-01', 1,
           'usable');",
    );
    let place = studio.keeps(0);
    let ends = || {
        let ends = "SELECT hold_expires_at AS n FROM bookings WHERE state = 'held'";
        studio.shop.till.office.studio.count(ends)
    };
    let first = ends();
    let begun: Checkout = read(on_site(&studio.shop, &studio.wants(&place)));
    let later = |passed: i64| {
        studio.shop.till.clock.pass(minutes(passed));
        assert!(in_box(&studio.shop, &at_box(&begun), &StartSavedCard {}).is_ok());
        ends()
    };
    let longer = later(6);
    assert!(longer > first);
    assert_eq!(later(3), longer);
    // Another order for the place does not begin it anew.
    let mut wanted = studio.wants(&place);
    wanted.lines[0].quantity = 2;
    let begun: Checkout = read(on_site(&studio.shop, &wanted));
    studio.shop.till.clock.pass(minutes(6));
    assert!(in_box(&studio.shop, &at_box(&begun), &StartSavedCard {}).is_ok());
    assert_eq!(ends() - first, 600_000);
}
