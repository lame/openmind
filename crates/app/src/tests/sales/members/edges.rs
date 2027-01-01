//! Memberships where they meet something else: a second one, an archive, a class, an outage.

use openmind_contract::levels::ArchiveClientLevel;
use openmind_contract::memberships::ListClientMemberships;
use openmind_contract::people::ArchivePerson;
use openmind_contract::products::ArchiveProduct;
use openmind_contract::schedule::CancelSession;

use openmind_ports::repos::Store;

use super::*;

fn weekly(commitment: Option<u8>) -> MembershipTerms {
    MembershipTerms {
        every: BillingInterval::Weeks(NonZeroU8::MIN),
        commitment: commitment.and_then(NonZeroU8::new),
        ..monthly()
    }
}

fn count(club: &Club, sql: &'static str) -> i64 {
    club.till.office.studio.count(sql)
}

fn for_cy(club: &Club) -> SaleLine {
    SaleLine {
        for_person_id: Some(id(CY)),
        ..line(&club.month, 1)
    }
}

/// A class on a day, booked by Bo with the pass that is good until then.
fn books(club: &Club, day: &str, noon: &str, pass_until: &str) {
    let studio = &club.till.office.studio;
    let at: Timestamp = noon.parse().unwrap();
    let ms = at.as_millisecond();
    let end = ms.saturating_add(3_600_000);
    let sql = format!(
        "INSERT INTO sessions (session_id, studio_id, service_id, starts_at, ends_at,
           local_on, local_time, capacity, state, place, version)
         VALUES ('ses_00000000010000000000000000', 'stu_00000000010000000000000000',
           'svc_00000000010000000000000000', {ms}, {end}, '{day}', '12:00', 10, 'open', 'studio', 1);
         {}
         INSERT INTO entitlement_uses (use_id, entitlement_id, booking_id, uses, reason,
           value_cents, at)
         SELECT 'use_00000000010000000000000000', entitlement_id,
           'bkg_00000000010000000000000000', 1, 'booking', 0, 0
         FROM entitlements WHERE expires_on = '{pass_until}';",
        rules::BOOKING
    );
    studio.script(Box::leak(sql.into_boxed_str()));
}

#[test]
fn two_memberships_in_one_sale_both_begin() {
    let club = Club::open(monthly());
    club.till.sells(vec![line(&club.month, 1), for_cy(&club)]);
    assert_eq!(count(&club, "SELECT count(*) AS n FROM memberships"), 2);
    club.is_balanced();
}

#[test]
fn an_archived_product_is_still_taxed() {
    let mut club = Club::joined(monthly());
    let product_id = club.month.clone();
    assert!(
        club.till
            .office
            .act(ANA, &ArchiveProduct { product_id })
            .is_ok()
    );
    club.on("2027-02-05");
    assert_eq!(club.one().owed[0].total, cents(11_000));
}

#[test]
fn a_level_that_was_removed_is_gone_for_members_too() {
    let club = Club::joined(monthly());
    let client_level_id = id(1);
    assert!(
        club.till
            .office
            .act(ANA, &ArchiveClientLevel { client_level_id })
            .is_ok()
    );
    assert_eq!(club.till.office.me(BO).level, None);
}

#[test]
fn an_archived_person_is_not_billed() {
    let mut club = Club::joined(monthly());
    let archived = club
        .till
        .office
        .act(ANA, &ArchivePerson { person_id: id(BO) });
    club.on("2027-02-05");
    let bills = count(
        &club,
        "SELECT count(*) AS n FROM orders WHERE channel = 'billing'",
    );
    assert!(
        archived.is_err() || bills == 0,
        "archived, and billed {bills} time(s)"
    );
}

#[test]
fn nobody_comes_on_a_day_that_is_given_back() {
    let club = Club::joined(monthly());
    books(&club, "2027-01-20", "2027-01-20T17:00:00Z", "2027-02-04");
    let frozen = club.freezes("2027-01-15", "2027-01-25");
    let live = count(
        &club,
        "SELECT count(*) AS n FROM bookings WHERE state = 'booked'",
    );
    assert!(
        frozen.is_err() || live == 0,
        "frozen, with {live} booking(s) in the freeze"
    );
}

#[test]
fn a_visit_is_not_there_twice_after_a_cancelled_class() {
    let mut club = Club::joined(MembershipTerms {
        uses: visits(8),
        rollover: NonZeroU16::new(8),
        ..monthly()
    });
    books(&club, "2027-02-04", "2027-02-04T17:00:00Z", "2027-02-04");
    club.on("2027-02-03");
    let cancel = CancelSession {
        studio_id: id(1),
        session_id: id(1),
        reason: String::new().into(),
    };
    assert!(club.till.office.act(ANA, &cancel).is_ok());
    club.on("2027-02-05");
    let good: Vec<_> = club
        .till
        .passes()
        .into_iter()
        .map(|pass| (pass.state, pass.until.unwrap().to_string(), pass.left))
        .collect();
    // Eight from January and eight of February.
    let sum: u32 = club
        .till
        .passes()
        .iter()
        .filter(|pass| pass.state == PassState::Active && pass.until.unwrap() < day("2027-03-05"))
        .filter_map(|pass| pass.left)
        .sum();
    assert_eq!(sum, 16, "{good:?}");
}

#[test]
fn a_membership_that_is_over_leaves_no_pass_good() {
    let mut club = Club::joined(monthly());
    books(&club, "2027-02-04", "2027-02-04T17:00:00Z", "2027-02-04");
    assert!(club.leaves().is_ok());
    club.on("2027-02-03");
    let cancel = CancelSession {
        studio_id: id(1),
        session_id: id(1),
        reason: String::new().into(),
    };
    assert!(club.till.office.act(ANA, &cancel).is_ok());
    club.on("2027-02-06");
    assert_eq!(club.one().state, MembershipState::Ended);
    let good: Vec<_> = club
        .passes()
        .into_iter()
        .filter(|it| it.0 == PassState::Active)
        .collect();
    assert_eq!(good, []);
}

#[test]
fn nothing_more_is_billed_once_it_is_past_due() {
    let mut club = Club::joined(weekly(None));
    club.each_day_until("2027-01-19");
    let one = club.one();
    assert_eq!((one.state, one.owed.len()), (MembershipState::PastDue, 1));
}

#[test]
fn staff_can_end_sooner_what_ends_later() {
    let club = Club::joined(MembershipTerms {
        commitment: NonZeroU8::new(3),
        ..monthly()
    });
    assert!(club.leaves().is_ok());
    let sooner = club.ends(LeaveWhen::PaidDaysOver);
    assert_eq!(code(sooner), None);
}

#[test]
fn staff_of_another_owner_do_not_see_what_a_client_owes() {
    let mut club = Club::joined(monthly());
    club.on("2027-02-05");
    club.till.office.studio.script(
        "INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'USD',
           'America/New_York', 'none', 'live', 1, 1);
         INSERT INTO studios VALUES
           ('stu_00000000020000000000000000', 'both', 'mer_00000000020000000000000000', 'y', 'Y',
            'America/New_York', 'en', '{}', 'open', 0, 1);",
    );
    assert!(
        club.till
            .office
            .give(ANA, CY, Role::FrontDesk, Some(2))
            .is_ok()
    );
    let person_id: Id<Person> = id(BO);
    let asked = format!("person_id={person_id}");
    let orders: Orders = read(club.till.office.ask::<ListClientOrders>(CY, pairs(&asked)));
    assert_eq!(orders.items.len(), 0, "orders are kept from them");
    let seen: Memberships = read(
        club.till
            .office
            .ask::<ListClientMemberships>(CY, pairs(&asked)),
    );
    assert!(
        seen.items.iter().all(|it| it.owed.is_empty()),
        "{:?}",
        seen.items[0].owed
    );
}

#[test]
fn the_price_that_was_told_is_the_price_that_is_agreed() {
    let mut club = Club::open(monthly());
    let order = club.till.starts(&cart(vec![line(&club.month, 1)]));
    club.till.office.now = "2027-01-05T14:05:00Z".parse().unwrap();
    let dearer = price(&club.month, 12_000, Audience::Everyone);
    assert!(club.till.office.act(ANA, &dearer).is_ok());
    club.till.office.now = "2027-01-05T14:10:00Z".parse().unwrap();
    assert!(club.till.pays(&order.order_id, vec![cash(13_200)]).is_ok());
    assert_eq!(club.one().price, Some(order.lines[0].unit));
}

#[test]
fn a_freeze_does_not_shorten_what_was_agreed() {
    let mut club = Club::joined(MembershipTerms {
        commitment: NonZeroU8::new(3),
        ..monthly()
    });
    let long = FreezeMembership {
        membership_id: club.id(),
        from: day("2027-01-06"),
        until: day("2027-03-10"),
    };
    assert!(club.till.office.act(ANA, &long).is_ok());
    club.each_day_until("2027-03-10");
    assert!(club.leaves().is_ok());
    let one = club.one();
    // Three months in all: the one that was paid, and two more.
    assert_eq!(one.end_on, Some(day("2027-06-09")));
}

#[test]
fn a_refund_that_ends_it_takes_the_days_that_are_left_first() {
    let mut club = Club::open(monthly());
    let first = club.till.sells(vec![line(&club.month, 1)]);
    club.each_day_until("2027-02-05");
    assert!(club.pays().is_ok());
    let before = club.income();
    let ends = RefundOrder {
        after: AfterRefund::Ends,
        ..back(&first, 0, 5_500)
    };
    club.till.refunds(&ends);
    assert_eq!(club.one().state, MembershipState::Ended);
    club.is_balanced();
    // $100 of February are left. $50 went back, so $50 of them are income.
    assert_eq!((club.income() - before, club.deferred()), (5_000, 0));
}

#[test]
fn the_last_day_of_the_month_and_a_freeze() {
    let mut club = Club::open(monthly());
    club.till.office.now = "2027-01-31T15:00:00Z".parse().unwrap();
    club.till.sells(vec![line(&club.month, 1)]);
    assert_eq!(club.one().next_bill_on, day("2027-02-28"));
    club.each_day_until("2027-02-28");
    assert!(club.pays().is_ok());
    assert_eq!(club.one().next_bill_on, day("2027-03-31"));
    // Over the change of the clocks.
    club.each_day_until("2027-03-10");
    assert!(club.freezes("2027-03-12", "2027-03-16").is_ok());
    club.each_day_until("2027-04-03");
    assert_eq!(club.one().next_bill_on, day("2027-04-04"));
    club.on("2027-04-04");
    assert_eq!((club.income(), club.one().owed.len()), (20_000, 1));
    club.is_balanced();
}

#[test]
fn a_freeze_from_the_first_unpaid_day_and_a_late_job() {
    let mut club = Club::joined(monthly());
    club.on("2027-02-01");
    assert!(club.freezes("2027-02-05", "2027-02-20").is_ok());
    club.on("2027-02-25");
    let one = club.one();
    assert_eq!((one.owed.len(), one.owed[0].from), (1, day("2027-02-20")));
    // All of January, and five days of the 28 of the new period.
    assert_eq!(club.income(), 11_786);
    club.is_balanced();
}

#[test]
fn a_refund_that_ends_it_lets_go_of_the_open_bill() {
    let mut club = Club::open(monthly());
    let first = club.till.sells(vec![line(&club.month, 1)]);
    club.each_day_until("2027-02-08");
    let ends = RefundOrder {
        after: AfterRefund::Ends,
        ..back(&first, 0, 11_000)
    };
    club.till.refunds(&ends);
    let books = (
        club.income(),
        club.deferred(),
        club.till.holds("receivable"),
        club.till.holds("cash_on_hand"),
    );
    assert_eq!(books, (0, 0, 0, 2_200));
    assert_eq!(club.till.holds("tax_payable"), -200);
}

#[test]
fn a_refund_or_an_end_in_a_freeze() {
    for refund in [true, false] {
        let mut club = Club::open(monthly());
        let order = club.till.sells(vec![line(&club.month, 1)]);
        club.on("2027-01-10");
        assert!(club.freezes("2027-01-12", "2027-01-30").is_ok());
        club.each_day_until("2027-01-15");
        if refund {
            let ends = RefundOrder {
                after: AfterRefund::Ends,
                ..back(&order, 0, 5_500)
            };
            club.till.refunds(&ends);
        } else {
            assert!(club.ends(LeaveWhen::Today).is_ok());
        }
        assert_eq!(club.one().state, MembershipState::Ended);
        assert_eq!((club.passes().len(), club.deferred()), (0, 0));
        assert_eq!(club.income(), if refund { 5_000 } else { 10_000 });
        club.is_balanced();
    }
}

#[test]
fn the_day_is_the_one_of_the_owner_and_a_leap_day_comes_back() {
    let mut club = Club::open(MembershipTerms {
        every: BillingInterval::Years(NonZeroU8::MIN),
        ..monthly()
    });
    // Half past eleven in the evening of the 29th of February in New York.
    club.till.office.now = "2028-03-01T04:30:00Z".parse().unwrap();
    club.till.sells(vec![line(&club.month, 1)]);
    let one = club.one();
    assert_eq!(
        (one.started_on, one.next_bill_on),
        (day("2028-02-29"), day("2029-02-28"))
    );
}

#[test]
fn a_refund_of_one_of_two_memberships_leaves_the_other_alone() {
    let mut club = Club::open(monthly());
    let order = club.till.sells(vec![line(&club.month, 1), for_cy(&club)]);
    club.on("2027-01-10");
    let mut lines = order.lines.iter();
    let of_cy = lines.position(|one| one.for_person_id == Some(id(CY)));
    let ends = RefundOrder {
        after: AfterRefund::Ends,
        ..back(&order, of_cy.unwrap(), 11_000)
    };
    club.till.refunds(&ends);
    let states = club
        .all(BO)
        .into_iter()
        .map(|one| (one.person_id, one.state));
    let states: std::collections::BTreeMap<_, _> = states.collect();
    let expected = [
        (id(BO), MembershipState::Active),
        (id(CY), MembershipState::Ended),
    ];
    assert_eq!(states, expected.into());
    club.is_balanced();
}

#[test]
fn a_debt_stays_when_a_member_leaves_without_paying() {
    let mut club = Club::joined(weekly(Some(3)));
    assert!(club.leaves().is_ok());
    club.on("2027-01-12");
    club.till.office.now = "2027-01-19T14:00:00Z".parse().unwrap();
    club.works();
    assert_eq!(
        club.one().owed.len(),
        2,
        "the second bill came an hour before the end"
    );
    // Then nothing ran for a week.
    club.on("2027-01-27");
    let one = club.one();
    assert_eq!((one.state, one.owed.len()), (MembershipState::Ended, 2));
    let books = |club: &Club| {
        let owed = club.till.holds("receivable");
        (club.income(), club.deferred(), owed)
    };
    assert_eq!(books(&club), (30_000, 0, 22_000));
    assert!(club.pays().is_ok());
    let order_id = club.one().owed[0].order_id.clone();
    assert!(club.till.office.act(ANA, &WaivePeriod { order_id }).is_ok());
    assert_eq!(books(&club), (20_000, 0, 0));
    assert_eq!(club.one().state, MembershipState::Ended);
}

#[test]
fn only_staff_let_go_of_a_debt_and_of_the_agreed_months() {
    let mut club = Club::joined(MembershipTerms {
        commitment: NonZeroU8::new(12),
        ..monthly()
    });
    club.each_day_until("2027-02-12");
    assert_eq!(code(club.leaves()), Some(ProblemCode::NotAllowed));
    assert_eq!(club.one().state, MembershipState::PastDue);
    let person_id = id(BO);
    let archived = club.till.office.act(ANA, &ArchivePerson { person_id });
    assert_eq!(code(archived), Some(ProblemCode::InUse));
    assert!(club.ends(LeaveWhen::AsAgreed).is_ok());
    let one = club.one();
    assert_eq!((one.state, one.owed), (MembershipState::Ended, vec![]));
    let archived = club
        .till
        .office
        .act(ANA, &ArchivePerson { person_id: id(BO) });
    assert_eq!(code(archived), None);
}

#[test]
fn who_pays_late_is_not_billed_for_the_days_without_it() {
    let mut club = Club::joined(MembershipTerms {
        commitment: NonZeroU8::new(12),
        ..monthly()
    });
    club.each_day_until("2027-04-03");
    assert_eq!(club.one().state, MembershipState::PastDue);
    assert!(club.pays().is_ok());
    let one = club.one();
    assert_eq!(
        (one.state, one.next_bill_on),
        (MembershipState::Active, day("2027-04-03"))
    );
    // They were without it from 5 March, which is 29 days.
    assert_eq!(one.committed_until, Some(day("2028-02-03")));
    club.works();
    let one = club.one();
    assert_eq!((one.owed.len(), one.owed[0].from), (1, day("2027-04-03")));
    assert_eq!(one.next_bill_on, day("2027-05-03"));
    club.is_balanced();
}

#[test]
fn a_debt_is_let_go_on_the_day_it_was_decided() {
    let mut club = Club::joined(monthly());
    club.each_day_until("2027-03-02");
    let order_id = club.one().owed[0].order_id.clone();
    assert!(club.till.office.act(ANA, &WaivePeriod { order_id }).is_ok());
    let on = |days: &'static str| {
        let sql = format!(
            "SELECT coalesce(sum(amount_cents), 0) AS n FROM journal_lines
             JOIN journal_entries USING (entry_id)
             WHERE account = 'revenue_memberships' AND on_day LIKE '{days}%'"
        );
        count(&club, Box::leak(sql.into_boxed_str()))
    };
    // Income below zero is what a credit is here. January has 27 days of its period of 31, and
    // February has the other 4 and 24 of the period of 28. March has one more, and
    // takes all 25 back.
    let months = ["2027-01", "2027-02", "2027-03"].map(on);
    assert_eq!(months, [-8_710, -9_861, 8_571]);
    assert_eq!((club.deferred(), club.till.holds("receivable")), (0, 0));
}

#[test]
fn one_that_cannot_be_read_does_not_stop_the_others() {
    let club = Club::joined(monthly());
    club.till.sells(vec![for_cy(&club)]);
    let studio = &club.till.office.studio;
    studio.script(
        "UPDATE memberships SET terms_json = '{}'
         WHERE person_id = 'per_00000000030000000000000000';",
    );
    let ask = Ask {
        now: "2027-02-05T15:00:00Z".parse().unwrap(),
        ..studio.ask(&Actor::Job(OwnWork::TimedJobs))
    };
    studio.script("DELETE FROM jobs;");
    assert!(crate::jobs::run_at_once(&studio.store, &ask).is_ok());
    let billed = "SELECT count(*) AS n FROM orders WHERE channel = 'billing'";
    assert_eq!(count(&club, billed), 1);
    let held = "SELECT count(*) AS n FROM memberships WHERE billing_hold = 'staff'";
    assert_eq!(count(&club, held), 1);
}

#[test]
fn a_planned_freeze_takes_no_booking() {
    let club = Club::joined(monthly());
    assert!(club.freezes("2027-01-20", "2027-02-10").is_ok());
    let passes = |session: &str| {
        let studio = &club.till.office.studio;
        let mut good = 0;
        let on = day(session);
        let looked = studio.store.look(&mut |repos| {
            let passes = repos.passes().of(&id(BO))?.into_iter();
            let is_away =
                |away: openmind_core::membership::Days| away.from <= on && on < away.until;
            good = passes
                .filter(|pass| !pass.facts.away.is_some_and(is_away))
                .count();
            Ok(())
        });
        assert!(looked.is_ok());
        good
    };
    let good = ["2027-01-19", "2027-01-20", "2027-02-09", "2027-02-10"].map(passes);
    assert_eq!(good, [2, 0, 0, 2]);
}

#[test]
fn only_who_pays_sees_what_it_costs() {
    let club = Club::open(monthly());
    club.till.sells(vec![for_cy(&club)]);
    assert_eq!(club.all(CY)[0].price, None);
    assert_eq!(club.all(BO)[0].price, Some(cents(10_000)));
}
