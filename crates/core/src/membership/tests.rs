use std::num::NonZeroU16;

use jiff::civil::date;
use proptest::prelude::*;

use super::*;

mod year;

fn months(count: u8) -> BillingInterval {
    BillingInterval::Months(NonZeroU8::new(count).unwrap())
}

fn weeks(count: u8) -> BillingInterval {
    BillingInterval::Weeks(NonZeroU8::new(count).unwrap())
}

fn days(from: Date, until: Date) -> Days {
    Days { from, until }
}

fn starts(rhythm: Rhythm, mut from: Date, count: usize) -> Vec<String> {
    let mut found = Vec::new();
    for _ in 0..count {
        from = rhythm.period(from).until;
        found.push(from.to_string());
    }
    found
}

proptest! {
    #[test]
    fn the_period_before_a_billing_day_is_the_one_that_ends_there(
        day in 0_i32..1_500, count in 1_u8..13, is_weeks: bool,
    ) {
        let start = date(2026, 1, 1).saturating_add(jiff::Span::new().days(day));
        let every = if is_weeks { weeks(count) } else { months(count) };
        let rhythm = Rhythm::from_day(every, start);
        let first = rhythm.period(start);
        prop_assert_eq!(rhythm.before(first.until), first);
    }
}

#[test]
fn the_31st_is_the_last_day_of_a_short_month_and_comes_back() {
    let start = date(2027, 12, 31);
    let rhythm = Rhythm::from_day(months(1), start);
    assert_eq!(
        starts(rhythm, start, 5),
        [
            "2028-01-31",
            "2028-02-29",
            "2028-03-31",
            "2028-04-30",
            "2028-05-31"
        ]
    );
    let leap_day = date(2028, 2, 29);
    let yearly = Rhythm::from_day(BillingInterval::Years(NonZeroU8::MIN), leap_day);
    assert_eq!(starts(yearly, leap_day, 4)[0], "2029-02-28");
    assert_eq!(starts(yearly, leap_day, 4)[3], "2032-02-29");
}

#[test]
fn a_period_that_starts_between_billing_days_is_short() {
    let on_the_15th = Rhythm {
        every: months(3),
        anchor: NonZeroU8::new(15).unwrap(),
    };
    let end = |from| on_the_15th.period(from).until;
    assert_eq!(end(date(2027, 1, 3)), date(2027, 1, 15));
    assert_eq!(end(date(2027, 1, 15)), date(2027, 4, 15));
    assert_eq!(end(date(2027, 1, 16)), date(2027, 2, 15));
    let every_two_weeks = Rhythm::from_day(weeks(2), date(2027, 1, 3));
    assert_eq!(
        starts(every_two_weeks, date(2027, 1, 3), 2)[1],
        "2027-01-31"
    );
}

fn facts(state: MembershipState) -> BillingFacts {
    BillingFacts {
        state,
        rhythm: Rhythm::from_day(months(1), date(2027, 1, 10)),
        next_bill_on: date(2027, 2, 10),
        end_on: None,
        not_before: None,
    }
}

#[test]
fn a_period_is_billed_on_its_first_day_and_not_before() {
    let active = facts(MembershipState::Active);
    let period = days(date(2027, 2, 10), date(2027, 3, 10));
    assert_eq!(billing_step(&active, date(2027, 2, 9)), BillingStep::Wait);
    for day in [date(2027, 2, 10), date(2027, 3, 9)] {
        assert_eq!(billing_step(&active, day), BillingStep::Bill(period));
    }
    // A whole period late.
    assert_eq!(
        billing_step(&active, date(2027, 3, 10)),
        BillingStep::AskFirst(period)
    );
    for state in [
        MembershipState::Pending,
        MembershipState::Frozen,
        MembershipState::PastDue,
        MembershipState::Ended,
    ] {
        assert_eq!(
            billing_step(&facts(state), date(2027, 2, 10)),
            BillingStep::Wait
        );
    }
}

#[test]
fn a_cancelled_membership_ends_and_is_not_billed_past_its_end() {
    let ending = |end| BillingFacts {
        end_on: Some(end),
        ..facts(MembershipState::Ending)
    };
    let step = |end, today| billing_step(&ending(end), today);
    let (paid_until, next_end) = (date(2027, 2, 10), date(2027, 3, 10));
    assert_eq!(step(paid_until, date(2027, 2, 9)), BillingStep::Wait);
    assert_eq!(step(paid_until, paid_until), BillingStep::End);
    let last = days(paid_until, next_end);
    assert_eq!(step(next_end, paid_until), BillingStep::Bill(last));
}

#[test]
fn what_the_old_system_billed_is_not_billed_again() {
    let imported = BillingFacts {
        not_before: Some(date(2027, 2, 20)),
        ..facts(MembershipState::Active)
    };
    let period = days(date(2027, 2, 10), date(2027, 3, 10));
    let today = date(2027, 2, 21);
    assert_eq!(
        billing_step(&imported, today),
        BillingStep::BilledBefore(period)
    );
    let next = BillingFacts {
        next_bill_on: period.until,
        ..imported
    };
    let later = days(date(2027, 3, 10), date(2027, 4, 10));
    assert_eq!(billing_step(&next, period.until), BillingStep::Bill(later));
}

#[test]
fn leaving_waits_for_what_is_paid_and_what_was_agreed() {
    let start = date(2027, 1, 31);
    let end = |committed| {
        let rhythm = Rhythm::from_day(months(1), start);
        end_after_cancel(rhythm, date(2027, 2, 28), committed)
    };
    assert_eq!(end(None), date(2027, 2, 28));
    assert_eq!(end(Some(date(2027, 2, 1))), date(2027, 2, 28));
    assert_eq!(end(Some(date(2027, 4, 30))), date(2027, 4, 30));
    assert_eq!(end(Some(date(2027, 5, 1))), date(2027, 5, 31));
    let never = end_after_cancel(Rhythm::from_day(months(1), start), start, Some(Date::MAX));
    assert_eq!(never, Date::MAX);
}

#[test]
fn a_failed_charge_is_tried_again_a_few_times() {
    let this: Timestamp = "2027-02-10T15:00:00Z".parse().unwrap();
    let policy = RetryPolicy::default();
    let retry = |failure, tries| after_failure(&policy, failure, this, tries);
    let days_later = |days: i64| Retry::At(after(this, SignedDuration::from_hours(days * 24)));
    for (tries, days) in [(1, 1), (2, 2), (3, 2), (4, 2)] {
        assert_eq!(retry(ChargeFailure::MayPass, tries), days_later(days));
    }
    assert_eq!(retry(ChargeFailure::MayPass, 5), Retry::GiveUp);
    assert_eq!(retry(ChargeFailure::Final, 1), Retry::GiveUp);
}

#[test]
fn a_freeze_stays_within_the_policy() {
    let policy = FreezePolicy::DaysInAYear(NonZeroU16::new(30).unwrap());
    let today = date(2027, 1, 10);
    let freeze = |from, until| check_freeze(policy, 10, days(from, until), today);
    assert_eq!(freeze(today, date(2027, 1, 30)), Ok(()));
    let too_long = FreezeProblem::TooLong { days_left: 20 };
    assert_eq!(freeze(today, date(2027, 1, 31)), Err(too_long));
    let wrong = Err(FreezeProblem::WrongDays);
    assert_eq!(freeze(date(2027, 1, 9), date(2027, 1, 12)), wrong);
    assert_eq!(freeze(today, today), wrong);
    let never = check_freeze(
        FreezePolicy::Never,
        0,
        days(today, date(2027, 1, 12)),
        today,
    );
    assert_eq!(never, Err(FreezeProblem::NotOffered));
}

#[test]
fn days_lost_to_a_freeze_are_given_back() {
    let paid = days(date(2027, 1, 10), date(2027, 2, 10));
    // Past the end of the paid period.
    let long = after_freeze(months(1), paid, days(date(2027, 1, 20), date(2027, 3, 20)));
    let made_up = days(date(2027, 3, 20), date(2027, 4, 10));
    assert_eq!(long.made_up, Some(made_up));
    assert_eq!(long.next_bill_on, date(2027, 4, 10));
    // Within it.
    let short = after_freeze(months(1), paid, days(date(2027, 1, 20), date(2027, 1, 25)));
    let made_up = days(date(2027, 2, 10), date(2027, 2, 15));
    assert_eq!(short.made_up, Some(made_up));
    assert_eq!(short.rhythm.anchor.get(), 15);
    // Between two periods.
    let between = after_freeze(months(1), paid, days(paid.until, date(2027, 3, 1)));
    assert_eq!(
        (between.made_up, between.next_bill_on),
        (None, date(2027, 3, 1))
    );
}

#[test]
fn every_state_meets_every_event() {
    use MembershipEvent as E;
    use MembershipState::{Active, Ended, Ending, Frozen, PastDue, Pending};
    let row = |event| {
        [Pending, Active, Frozen, PastDue, Ending, Ended].map(|state| state.next(event).ok())
    };
    let (on, end, gone) = (Some(Active), Some(Ending), Some(Ended));
    for (event, expected) in [
        (E::Paid, [on, on, None, on, end, None]),
        (
            E::TriesUsedUp,
            [gone, Some(PastDue), None, None, gone, None],
        ),
        (E::Frozen, [None, Some(Frozen), None, None, None, None]),
        (E::Unfrozen, [None, None, on, None, None, None]),
        (E::Cancelled, [gone, end, end, gone, None, None]),
        (E::CancelTakenBack, [None, None, None, None, on, None]),
        (E::Over, [gone, gone, None, gone, gone, None]),
    ] {
        assert_eq!(row(event), expected, "{event:?}");
    }
}

#[test]
fn a_month_is_earned_day_by_day_to_the_last_cent() {
    let january = [days(date(2027, 1, 1), date(2027, 2, 1))];
    let price = Cents::new(10_000).unwrap();
    let earned = |today| earned_before(price, &january, today).get();
    assert_eq!(earned(date(2026, 12, 1)), 0);
    assert_eq!(earned(date(2027, 1, 1)), 0);
    assert_eq!(earned(date(2027, 1, 2)), 323);
    assert_eq!(earned(date(2027, 2, 1)), 10_000);
    assert_eq!(earned(date(2028, 1, 1)), 10_000);
}

fn day(number: u16) -> Date {
    plus_days(date(2027, 1, 1), u32::from(number))
}

proptest! {
    #[test]
    fn periods_follow_each_other_without_a_gap(start in 0_u16..2_000, anchor in 1_u8..=31, every in 1_u8..13) {
        let rhythm = Rhythm { every: months(every), anchor: NonZeroU8::new(anchor).unwrap() };
        let mut from = day(start);
        for place in 0..30 {
            let period = rhythm.period(from);
            prop_assert!(period.until > from && period.count() <= 31 * u32::from(every));
            if place > 0 {
                prop_assert!(period.count() >= 28 * u32::from(every));
            }
            from = period.until;
        }
    }

    /// A freeze takes no paid day and gives none, and changes nothing that was earned before it.
    #[test]
    fn a_freeze_keeps_the_number_of_days(at in 0_u16..40, length in 1_u16..90, price in 0_i64..50_000) {
        let paid = days(day(5), day(36));
        let freeze = days(day(at), day(at.saturating_add(length)));
        let next = after_freeze(months(1), paid, freeze);
        let used = days_of_use(paid, Some(freeze), next.made_up);
        prop_assert_eq!(used.iter().map(|days| days.count()).sum::<u32>(), 31);
        prop_assert!(used.iter().all(|days| days.overlap(freeze).count() == 0));
        prop_assert!(used.windows(2).all(|two| two[0].until <= two[1].from));
        prop_assert!(next.next_bill_on >= freeze.until);
        let price = Cents::new(price).unwrap();
        let start = freeze.from;
        prop_assert_eq!(earned_before(price, &used, start), earned_before(price, &[paid], start));
        prop_assert_eq!(earned_before(price, &used, next.next_bill_on), price);
    }
}
