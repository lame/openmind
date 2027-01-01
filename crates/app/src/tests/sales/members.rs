//! Memberships from the first day to the last, with what the books say on the way.

use std::num::NonZeroU8;

use jiff::civil::Date;
use openmind_contract::memberships::{
    EndMembership, EndMyMembership, FreezeMembership, FreezeMyMembership, KeepMyMembership,
    LeaveWhen, ListMyMemberships, ListOwed, MembershipInfo, Memberships, ResumeBilling,
    UnfreezeMyMembership, WaivePeriod,
};
use openmind_core::id::{Membership, Person};
use openmind_core::membership::MembershipState;
use openmind_core::product::{BillingInterval, FreezePolicy, MembershipTerms, UsesPerPeriod};
use openmind_core::zone::Zone;

use super::super::telling::{give_bo_an_address, mail};
use super::*;

mod edges;
mod restored;

/// A shop that sells a month for $100 and $20 for signing up, both with 10% tax.
struct Club {
    till: Till,
    month: Id<Product>,
}

fn monthly() -> MembershipTerms {
    MembershipTerms {
        every: BillingInterval::Months(NonZeroU8::MIN),
        uses: UsesPerPeriod::Unlimited,
        commitment: None,
        freeze: FreezePolicy::DaysInAYear(NonZeroU16::new(30).unwrap()),
        sign_up_fee: cents(2_000),
        rollover: None,
    }
}

fn visits(count: u16) -> UsesPerPeriod {
    UsesPerPeriod::Count(NonZeroU16::new(count).unwrap())
}

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

impl Club {
    fn open(terms: MembershipTerms) -> Self {
        let till = Till::open();
        let month = till.office.sells(&CreateProduct {
            terms: ProductTerms::Membership(terms),
            tax_rate_id: Some(id(1)),
            client_level_id: Some(id(1)),
            ..on_sale(10_000)
        });
        Self { till, month }
    }

    /// Bo joined today, and paid in cash.
    fn joined(terms: MembershipTerms) -> Self {
        let club = Self::open(terms);
        club.till.sells(vec![line(&club.month, 1)]);
        club
    }

    /// Ten in the morning of that day, after the jobs ran.
    fn on(&mut self, day: &str) {
        self.till.office.now = format!("{day}T15:00:00Z").parse().unwrap();
        self.works();
    }

    /// Runs the jobs on each day until then.
    fn each_day_until(&mut self, last: &str) {
        let zone: Zone = "America/New_York".parse().unwrap();
        let mut today = zone.day(self.till.office.now);
        while today < day(last) {
            today = today.tomorrow().unwrap();
            self.on(&today.to_string());
        }
    }

    fn works(&self) {
        let studio = &self.till.office.studio;
        let ask = Ask {
            now: self.till.office.now,
            ..studio.ask(&Actor::Job(OwnWork::TimedJobs))
        };
        studio.script("DELETE FROM jobs;");
        assert!(crate::jobs::run_at_once(&studio.store, &ask).is_ok());
        let faults = "SELECT count(*) AS n FROM jobs WHERE faults_in_a_row > 0";
        assert_eq!(self.till.office.studio.count(faults), 0);
    }

    fn all(&self, by: u8) -> Vec<MembershipInfo> {
        let all: Memberships = read(self.till.office.ask::<ListMyMemberships>(by, pairs("")));
        all.items
    }

    fn one(&self) -> MembershipInfo {
        self.all(BO).into_iter().next().unwrap()
    }

    fn id(&self) -> Id<Membership> {
        self.one().membership_id
    }

    fn freezes(&self, from: &str, until: &str) -> Outcome {
        let freeze = FreezeMyMembership {
            membership_id: self.id(),
            from: day(from),
            until: day(until),
        };
        self.till.office.act(BO, &freeze)
    }

    fn unfreezes(&self) -> Outcome {
        let membership_id = self.id();
        let stop = UnfreezeMyMembership { membership_id };
        self.till.office.act(BO, &stop)
    }

    fn stays(&self) -> Outcome {
        let membership_id = self.id();
        self.till
            .office
            .act(BO, &KeepMyMembership { membership_id })
    }

    fn leaves(&self) -> Outcome {
        let membership_id = self.id();
        self.till.office.act(BO, &EndMyMembership { membership_id })
    }

    fn ends(&self, when: LeaveWhen) -> Outcome {
        let membership_id = self.id();
        let end = EndMembership {
            membership_id,
            when,
        };
        self.till.office.act(ANA, &end)
    }

    /// The states and last days of the passes, in the order they were made.
    fn passes(&self) -> Vec<(PassState, String)> {
        let passes = self.till.passes().into_iter();
        let passes = passes.map(|pass| (pass.state, pass.until.unwrap().to_string()));
        passes.collect()
    }

    fn pays(&self) -> Outcome {
        let owed = self.one().owed;
        let first = owed.last().unwrap();
        self.till
            .pays(&first.order_id, vec![cash(first.total.get())])
    }

    fn income(&self) -> i64 {
        self.till
            .holds("revenue_memberships")
            .checked_neg()
            .unwrap()
    }

    fn deferred(&self) -> i64 {
        self.till.holds("deferred_revenue").checked_neg().unwrap()
    }

    /// What the periods say is still to be earned, which is what the books hold back.
    fn is_balanced(&self) {
        let left = "SELECT coalesce(sum(amount_cents - earned_cents), 0) AS n FROM billing_periods";
        assert_eq!(self.deferred(), self.till.office.studio.count(left));
    }
}

const fn active(until: &'static str) -> (PassState, &'static str) {
    (PassState::Active, until)
}

fn are(passes: &[(PassState, String)], expected: &[(PassState, &str)]) {
    let found: Vec<_> = passes
        .iter()
        .map(|(state, until)| (*state, until.as_str()))
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn someone_joins_at_the_desk() {
    let club = Club::open(monthly());
    let order = club.till.starts(&cart(vec![line(&club.month, 1)]));
    let totals: Vec<_> = order.lines.iter().map(|line| line.total.get()).collect();
    assert_eq!(totals, [11_000, 2_200], "the month and signing up");
    assert_eq!(club.all(BO), []);
    assert!(club.till.pays(&order.order_id, vec![cash(13_200)]).is_ok());

    let one = club.one();
    assert_eq!(one.state, MembershipState::Active);
    assert_eq!((one.price, one.owed.len()), (Some(cents(10_000)), 0));
    let days = (one.started_on, one.next_bill_on);
    assert_eq!(days, (day("2027-01-05"), day("2027-02-05")));
    // The next month too, so that a class in February can be booked now.
    are(
        &club.passes(),
        &[active("2027-02-04"), active("2027-03-04")],
    );
    assert_eq!(club.till.holds("revenue_fees"), -2_000);
    assert_eq!((club.income(), club.deferred()), (0, 10_000));
    assert_eq!(
        club.till.office.me(BO).level.map(|level| level.name),
        Some("Gold".to_owned())
    );
}

#[test]
fn nobody_joins_twice() {
    let club = Club::open(monthly());
    let sale = cart(vec![line(&club.month, 1)]);
    let field = |sale: &StartSale| wrong(club.till.office.act(ANA, sale))[0].0.clone();
    let two = cart(vec![line(&club.month, 2)]);
    assert_eq!(field(&two), "lines.quantity");
    let twice = cart(vec![line(&club.month, 1), line(&club.month, 1)]);
    assert_eq!(field(&twice), "lines.for_person_id");
    let nameless = StartSale {
        buyer_id: None,
        ..sale.clone()
    };
    assert_eq!(field(&nameless), "lines.for_person_id");
    let (first, second) = (club.till.starts(&sale), club.till.starts(&sale));
    assert!(club.till.pays(&first.order_id, vec![cash(13_200)]).is_ok());
    let refused = club.till.pays(&second.order_id, vec![cash(13_200)]);
    assert_eq!(code(refused), Some(ProblemCode::ChangedMeanwhile));
    assert_eq!(field(&sale), "lines.for_person_id");
}

#[test]
fn a_month_is_billed_paid_and_earned_by_the_day() {
    let mut club = Club::joined(monthly());
    club.on("2027-01-06");
    assert_eq!(club.income(), 323);
    club.is_balanced();
    club.each_day_until("2027-02-04");
    assert_eq!(club.one().owed, []);
    club.on("2027-02-05");
    assert_eq!((club.income(), club.deferred()), (10_000, 10_000));
    let owed = club.one().owed;
    assert_eq!((owed.len(), owed[0].total), (1, cents(11_000)));
    assert_eq!(owed[0].from, day("2027-02-05"));
    assert_eq!(club.till.holds("receivable"), 11_000);
    club.works();
    assert_eq!(club.one().owed.len(), 1, "billed once");
    assert!(club.pays().is_ok());
    club.on("2027-02-06");
    assert_eq!(club.income(), 10_357);
    club.is_balanced();
}

#[test]
fn a_bill_stays_until_it_is_paid() {
    let mut club = Club::joined(monthly());
    club.on("2027-02-05");
    let owed = club.one().owed;
    let studio_id: Id<openmind_core::id::Studio> = id(1);
    let asked = format!("studio_id={studio_id}");
    let list = club.till.office.ask::<ListOwed>(ANA, pairs(&asked));
    assert_eq!(read::<Orders>(list).items.len(), 1);
    let drop = DropSale {
        order_id: owed[0].order_id.clone(),
    };
    let dropped = club.till.office.act(ANA, &drop);
    assert_eq!(code(dropped), Some(ProblemCode::NotAllowed));
    assert!(club.pays().is_ok());
    assert_eq!(club.one().owed, []);
    assert_eq!(club.till.holds("receivable"), 0);
}

#[test]
fn a_price_for_new_clients_is_for_the_first_period() {
    let club = Club::open(monthly());
    let intro = price(&club.month, 4_000, Audience::NewClients);
    assert!(club.till.office.act(ANA, &intro).is_ok());
    let order = club.till.sells(vec![line(&club.month, 1)]);
    assert_eq!(order.lines[0].unit, cents(4_000));
    assert_eq!(club.one().price, Some(cents(10_000)));
    // What was agreed stays when the price goes up.
    let dearer = price(&club.month, 12_000, Audience::Everyone);
    assert!(club.till.office.act(ANA, &dearer).is_ok());
    let mut club = club;
    club.on("2027-02-05");
    assert_eq!(club.one().owed[0].total, cents(11_000));
}

#[test]
fn who_does_not_pay_cannot_use_it_until_they_do() {
    let mut club = Club::joined(monthly());
    club.each_day_until("2027-02-11");
    assert_eq!(club.one().state, MembershipState::Active);
    club.on("2027-02-12");
    assert_eq!(club.one().state, MembershipState::PastDue);
    assert_eq!(club.till.office.me(BO).level, None);
    let paused = |until| (PassState::Paused, until);
    let expired = (PassState::Expired, "2027-02-04");
    are(
        &club.passes(),
        &[expired, paused("2027-03-04"), paused("2027-04-04")],
    );
    club.on("2027-03-06");
    assert_eq!(club.one().owed.len(), 1, "nothing more is billed");
    assert!(club.pays().is_ok());
    assert_eq!(club.one().state, MembershipState::Active);
    club.works();
    assert_eq!(club.one().owed.len(), 1, "and now it goes on");
    club.is_balanced();
}

#[test]
fn staff_let_go_of_what_is_owed() {
    let mut club = Club::joined(monthly());
    club.on("2027-02-05");
    club.each_day_until("2027-02-15");
    assert_eq!(club.one().state, MembershipState::PastDue);
    assert!(club.income() > 10_000);
    let order_id = club.one().owed[0].order_id.clone();
    let waive = WaivePeriod { order_id };
    let by_client = club.till.office.act(BO, &waive);
    assert_eq!(code(by_client), Some(ProblemCode::NotAllowed));
    assert!(club.till.office.act(ANA, &waive).is_ok());
    let again = club.till.office.act(ANA, &waive);
    assert_eq!(code(again), Some(ProblemCode::NotOpen));
    let one = club.one();
    assert_eq!((one.state, one.owed), (MembershipState::Active, vec![]));
    // Nobody paid for those days, so they are no income.
    let books = (
        club.income(),
        club.deferred(),
        club.till.holds("receivable"),
    );
    assert_eq!(books, (10_000, 0, 0));
    assert_eq!(club.till.holds("tax_payable"), -1_200);
    are(&club.passes()[1..2], &[active("2027-03-04")]);
}

#[test]
fn a_freeze_gives_back_the_days_it_took() {
    let mut club = Club::joined(monthly());
    club.on("2027-01-15");
    let earned = club.income();
    assert!(club.freezes("2027-01-15", "2027-01-25").is_ok());
    club.each_day_until("2027-01-24");
    assert_eq!(club.income(), earned, "no day of it was used");
    club.on("2027-01-25");
    let one = club.one();
    assert_eq!((one.state, one.freeze), (MembershipState::Active, None));
    assert_eq!(one.next_bill_on, day("2027-02-15"));
    are(
        &club.passes(),
        &[active("2027-02-14"), active("2027-03-14")],
    );
    club.each_day_until("2027-02-14");
    assert_eq!((club.one().owed, club.deferred()), (vec![], 323));
    club.on("2027-02-15");
    assert_eq!(club.income(), 10_000);
    assert_eq!(club.one().owed[0].from, day("2027-02-15"));
    club.is_balanced();
}

#[test]
fn a_freeze_pauses_the_pass() {
    let club = Club::joined(monthly());
    assert!(club.freezes("2027-01-05", "2027-01-25").is_ok());
    let one = club.one();
    assert_eq!(one.state, MembershipState::Frozen);
    assert_eq!(one.freeze.unwrap().until, day("2027-01-25"));
    assert_eq!(club.till.passes()[0].state, PassState::Paused);
}

#[test]
fn a_planned_freeze_can_be_called_off() {
    let club = Club::joined(monthly());
    assert_eq!(code(club.unfreezes()), Some(ProblemCode::NotOpen));
    assert!(club.freezes("2027-01-20", "2027-02-10").is_ok());
    assert_eq!(club.one().state, MembershipState::Active);
    let second = club.freezes("2027-01-21", "2027-01-22");
    assert_eq!(code(second), Some(ProblemCode::InUse));
    assert!(club.unfreezes().is_ok());
    assert_eq!(club.one().freeze, None);
}

#[test]
fn a_freeze_can_be_cut_short() {
    let mut club = Club::joined(monthly());
    assert!(club.freezes("2027-01-20", "2027-02-10").is_ok());
    club.each_day_until("2027-01-20");
    assert_eq!(club.one().state, MembershipState::Frozen);
    // On the day it began, it never was.
    assert!(club.unfreezes().is_ok());
    assert_eq!(club.one().next_bill_on, day("2027-02-05"));
    assert!(club.freezes("2027-01-20", "2027-02-10").is_ok());
    club.each_day_until("2027-01-23");
    assert!(club.unfreezes().is_ok());
    assert_eq!(club.one().next_bill_on, day("2027-02-08"));
    club.each_day_until("2027-02-08");
    assert_eq!((club.income(), club.one().owed.len()), (10_000, 1));
}

#[test]
fn a_member_freezes_as_far_as_the_rules_allow_and_staff_further() {
    let club = Club::joined(monthly());
    let refused = |from, until| wrong(club.freezes(from, until))[0].0.clone();
    assert_eq!(refused("2027-01-04", "2027-01-10"), "from");
    assert_eq!(refused("2027-01-10", "2027-02-10"), "until");
    // Nobody paid for that day yet.
    assert_eq!(refused("2027-02-06", "2027-02-10"), "from");
    let long = FreezeMembership {
        membership_id: club.id(),
        from: day("2027-01-10"),
        until: day("2027-04-10"),
    };
    let by_client = club.till.office.act(BO, &long);
    assert_eq!(code(by_client), Some(ProblemCode::NotAllowed));
    assert!(club.till.office.act(ANA, &long).is_ok());

    let never = Club::joined(MembershipTerms {
        freeze: FreezePolicy::Never,
        ..monthly()
    });
    let refused = never.freezes("2027-01-10", "2027-01-12");
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
}

#[test]
fn someone_who_leaves_can_think_again() {
    let mut club = Club::joined(monthly());
    club.on("2027-01-10");
    assert!(club.leaves().is_ok());
    let one = club.one();
    let end = (one.state, one.end_on);
    assert_eq!(end, (MembershipState::Ending, Some(day("2027-02-05"))));
    are(&club.passes(), &[active("2027-02-04")]);
    assert!(club.stays().is_ok());
    are(
        &club.passes(),
        &[active("2027-02-04"), active("2027-03-04")],
    );
}

#[test]
fn someone_leaves_after_the_paid_days() {
    let mut club = Club::joined(monthly());
    assert!(club.leaves().is_ok());
    club.each_day_until("2027-02-04");
    assert_eq!(club.one().state, MembershipState::Ending);
    club.on("2027-02-05");
    let one = club.one();
    assert_eq!((one.state, one.owed), (MembershipState::Ended, vec![]));
    assert_eq!((club.income(), club.deferred()), (10_000, 0));
    assert_eq!(club.till.office.me(BO).level, None);
    // The desk can still set the last visit right.
    assert_eq!(club.passes().len(), 1);
    assert_eq!(code(club.stays()), Some(ProblemCode::NotOpen));
}

#[test]
fn someone_who_agreed_to_stay_is_billed_until_then() {
    let mut club = Club::joined(MembershipTerms {
        commitment: NonZeroU8::new(3),
        ..monthly()
    });
    assert_eq!(club.one().committed_until, Some(day("2027-04-05")));
    assert!(club.leaves().is_ok());
    assert_eq!(club.one().end_on, Some(day("2027-04-05")));
    for bill in ["2027-02-05", "2027-03-05"] {
        club.each_day_until(bill);
        assert_eq!(club.one().owed.len(), 1);
        assert!(club.pays().is_ok());
    }
    club.each_day_until("2027-04-05");
    let one = club.one();
    assert_eq!((one.state, one.owed), (MembershipState::Ended, vec![]));
    assert_eq!((club.income(), club.deferred()), (30_000, 0));
}

#[test]
fn staff_let_someone_go_before_the_agreed_day() {
    let club = Club::joined(MembershipTerms {
        commitment: NonZeroU8::new(3),
        ..monthly()
    });
    assert!(club.ends(LeaveWhen::PaidDaysOver).is_ok());
    assert_eq!(club.one().end_on, Some(day("2027-02-05")));
}

#[test]
fn a_membership_that_ends_today_leaves_nothing_open() {
    let mut club = Club::joined(monthly());
    club.each_day_until("2027-02-08");
    assert!(club.ends(LeaveWhen::Today).is_ok());
    let one = club.one();
    assert_eq!((one.state, one.owed), (MembershipState::Ended, vec![]));
    are(&club.passes(), &[(PassState::Expired, "2027-02-04")]);
    let books = (
        club.income(),
        club.deferred(),
        club.till.holds("receivable"),
    );
    assert_eq!(books, (10_000, 0, 0));
    club.till.sells(vec![line(&club.month, 1)]);
    assert_eq!(club.all(BO).len(), 2, "they can join again");
}

#[test]
fn a_booking_keeps_the_pass_it_needs() {
    let club = Club::joined(monthly());
    club.till.office.studio.script(rules::CLASS);
    club.till.office.studio.script(rules::BOOKING);
    club.till.office.studio.script(
        "INSERT INTO entitlement_uses (use_id, entitlement_id, booking_id, uses, reason,
           value_cents, at)
         SELECT 'use_00000000010000000000000000', entitlement_id,
           'bkg_00000000010000000000000000', 1, 'booking', 0, 0
         FROM entitlements WHERE expires_on = '2027-03-04';",
    );
    assert_eq!(code(club.leaves()), Some(ProblemCode::InUse));
    assert_eq!(club.one().state, MembershipState::Active, "nothing changed");
}

#[test]
fn some_visits_move_on_to_the_next_period() {
    let mut club = Club::joined(MembershipTerms {
        uses: visits(8),
        rollover: NonZeroU16::new(3),
        ..monthly()
    });
    let left = |club: &Club| -> Vec<_> {
        let passes = club.till.passes().into_iter();
        passes.map(|pass| pass.left.unwrap()).collect()
    };
    assert_eq!(left(&club), [8, 8]);
    let mut passes = club.till.passes().into_iter();
    assert!(passes.all(|pass| pass.of_membership));
    let begins: Vec<_> = club.till.passes().iter().map(|pass| pass.from).collect();
    assert_eq!(begins, [None, Some(day("2027-02-05"))], "the next is ahead");
    club.on("2027-02-05");
    assert_eq!(left(&club), [8, 11, 8]);
    club.till.uses_visits(&club.till.passes()[1].pass_id, 9, 0);
    assert!(club.pays().is_ok());
    club.on("2027-03-05");
    assert_eq!(left(&club)[2], 10);
}

#[test]
fn months_that_nobody_billed_wait_for_a_person() {
    let mut club = Club::joined(monthly());
    club.on("2027-04-20");
    let one = club.one();
    assert!(one.is_on_hold && one.owed.is_empty());
    let resume = ResumeBilling {
        membership_id: club.id(),
    };
    assert!(club.till.office.act(ANA, &resume).is_ok());
    let one = club.one();
    assert_eq!((one.is_on_hold, one.owed.len()), (false, 1));
    assert_eq!(one.owed[0].from, day("2027-04-05"));
    let again = club.till.office.act(ANA, &resume);
    assert_eq!(code(again), Some(ProblemCode::NotOpen));
}

#[test]
fn a_paused_owner_bills_nobody_but_goes_on_earning() {
    let mut club = Club::joined(monthly());
    club.till
        .office
        .studio
        .script("UPDATE merchants SET state = 'paused';");
    club.on("2027-02-05");
    assert_eq!((club.one().owed, club.income()), (vec![], 10_000));
    assert_eq!(code(club.leaves()), Some(ProblemCode::NotLive));
}

#[test]
fn a_refund_of_a_month_ends_the_membership_or_makes_it_cheaper() {
    let mut club = Club::open(monthly());
    let order = club.till.sells(vec![line(&club.month, 1)]);
    club.on("2027-01-15");
    let earned = club.income();
    let cheaper = back(&order, 0, 5_500);
    club.till.refunds(&cheaper);
    club.is_balanced();
    assert_eq!(club.one().state, MembershipState::Active);
    assert!((club.income() * 2 - earned).abs() <= 1);
    let ends = RefundOrder {
        after: AfterRefund::Ends,
        ..back(&order, 0, 2_200)
    };
    club.till.refunds(&ends);
    assert_eq!(club.one().state, MembershipState::Ended);
    assert_eq!((club.deferred(), club.income()), (0, 3_000));
    let rest = RefundOrder {
        after: AfterRefund::Ends,
        ..back(&order, 0, 3_300)
    };
    club.till.refunds(&rest);
    assert_eq!((club.deferred(), club.income()), (0, 0));
    let fee = back(&order, 1, 2_200);
    club.till.refunds(&fee);
    assert_eq!(club.till.holds("revenue_fees"), 0);
    assert_eq!(club.till.holds("cash_on_hand"), 0);
}

#[test]
fn a_membership_is_changed_by_the_member_who_pays_or_a_guardian() {
    let club = Club::open(monthly());
    let for_cy = SaleLine {
        for_person_id: Some(id(CY)),
        ..line(&club.month, 1)
    };
    club.till.sells(vec![for_cy]);
    let whose = |by| -> Vec<Id<Person>> {
        let all = club.all(by).into_iter();
        all.map(|one| one.person_id).collect()
    };
    assert_eq!((whose(BO), whose(CY)), (vec![id(CY)], vec![id(CY)]));
    let membership_id = club.id();
    let end = EndMyMembership { membership_id };
    let stranger = club.till.office.act(ANA, &end);
    assert_eq!(code(stranger), Some(ProblemCode::NotFound));
    assert!(club.till.office.act(CY, &end).is_ok());
    let membership_id = club.id();
    let keep = KeepMyMembership { membership_id };
    assert!(club.till.office.act(BO, &keep).is_ok(), "who pays, too");
}

/// Numbers that look random and are the same each time.
fn roll(dice: &mut u64, sides: u64) -> u64 {
    *dice ^= *dice << 13;
    *dice ^= *dice >> 7;
    *dice ^= *dice << 17;
    dice.checked_rem(sides).unwrap()
}

/// Some of the money for one of the periods, or for signing up.
fn refunds_something(club: &Club, dice: &mut u64) -> Outcome {
    let office = &club.till.office;
    let person_id: Id<Person> = id(BO);
    let asked = format!("person_id={person_id}");
    let orders: Orders = read(office.ask::<ListClientOrders>(ANA, pairs(&asked)));
    let paid = orders
        .items
        .into_iter()
        .filter(|one| !one.payments.is_empty());
    let paid: Vec<_> = paid.collect();
    let one = roll(dice, u64::try_from(paid.len()).unwrap());
    let order = &paid[usize::try_from(one).unwrap()];
    let refund = RefundOrder {
        after: if roll(dice, 6) == 0 {
            AfterRefund::Ends
        } else {
            AfterRefund::Keeps
        },
        ..back(order, 0, 1_234)
    };
    office.act(ANA, &refund)
}

/// Something a member or the desk may do on a day. It may be refused, and then nothing changes.
fn does_something(club: &Club, dice: &mut u64) {
    let today = club.till.office.now.to_string();
    let today = day(&today[..10]);
    let later = |days: u64| {
        let days = i64::try_from(days).unwrap();
        today
            .checked_add(jiff::Span::new().days(days))
            .unwrap()
            .to_string()
    };
    let membership_id = club.id();
    let office = &club.till.office;
    let outcome = match roll(dice, 24) {
        0..3 => {
            let from = roll(dice, 6);
            let until = from.saturating_add(roll(dice, 20)).saturating_add(1);
            club.freezes(&later(from), &later(until))
        }
        3 | 4 => office.act(BO, &UnfreezeMyMembership { membership_id }),
        5 => club.leaves(),
        6 | 7 => office.act(BO, &KeepMyMembership { membership_id }),
        8..13 if !club.one().owed.is_empty() => club.pays(),
        13 if !club.one().owed.is_empty() => {
            let order_id = club.one().owed[0].order_id.clone();
            office.act(ANA, &WaivePeriod { order_id })
        }
        15 | 16 => refunds_something(club, dice),
        14 if roll(dice, 4) == 0 => club.ends(LeaveWhen::Today),
        _ => return,
    };
    let refused = outcome.err().map(|refused| refused.problem.code);
    assert_ne!(refused, Some(ProblemCode::Unavailable));
}

#[test]
fn whatever_members_do_the_books_say_what_they_have_and_owe() {
    let weeks = MembershipTerms {
        every: BillingInterval::Weeks(NonZeroU8::new(2).unwrap()),
        uses: visits(4),
        rollover: NonZeroU16::new(2),
        ..monthly()
    };
    for seed in 1_u64..=12 {
        let mut dice = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut club = Club::joined(if seed % 2 == 0 {
            weeks.clone()
        } else {
            monthly()
        });
        for _ in 0..120 {
            // Now and then nothing runs for some days.
            let days = if roll(&mut dice, 12) == 0 { 9 } else { 1 };
            let tomorrow = club.till.office.now;
            let tomorrow = tomorrow
                .checked_add(jiff::SignedDuration::from_hours(24 * days))
                .unwrap()
                .to_string();
            club.on(&tomorrow[..10]);
            does_something(&club, &mut dice);
            club.is_balanced();
            let owed: i64 = club.one().owed.iter().map(|one| one.total.get()).sum();
            assert_eq!(club.till.holds("receivable"), owed, "seed {seed}");
            let count = |sql| club.till.office.studio.count(sql);
            let good_twice = "SELECT count(*) AS n FROM entitlements AS a JOIN entitlements AS b
                ON a.entitlement_id < b.entitlement_id AND a.starts_on <= b.expires_on
                  AND b.starts_on <= a.expires_on
                WHERE a.state IN ('active', 'paused') AND b.state IN ('active', 'paused')";
            assert_eq!(count(good_twice), 0, "seed {seed}");
        }
    }
}

#[test]
fn a_receipt_tells_the_fee_for_joining_from_the_month() {
    let mut club = Club::open(monthly());
    give_bo_an_address(&club.till.office);
    club.till.sells(vec![line(&club.month, 1)]);
    let letters = mail(&mut club.till.office);
    let text = &letters[0].text;
    assert_eq!(letters.len(), 1);
    assert!(
        text.contains("10 classes: $100.00\nJoining 10 classes, once: $20.00\n"),
        "{text}"
    );
}
