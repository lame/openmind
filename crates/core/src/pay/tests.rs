use super::*;
use jiff::civil::date;
use proptest::prelude::*;

const MONDAY: Date = date(2027, 1, 4);
/// Two weeks.
const DAYS: (Date, Date) = (MONDAY, date(2027, 1, 17));
const NEXT: (Date, Date) = (date(2027, 1, 18), date(2027, 1, 31));

fn cents(amount: i64) -> Cents {
    Cents::new(amount).unwrap()
}

fn agreed(number: u8, terms: PayTerms) -> Agreed {
    Agreed {
        id: Id::example(number),
        service: None,
        terms,
        from: date(2026, 1, 1),
        until: None,
    }
}

fn class(number: u8, day: Date, came: u32) -> Taught {
    Taught {
        session: Id::example(number),
        service: Id::example(1),
        label: "Flow".to_owned(),
        day,
        minutes: 60,
        came,
        missed: 0,
        brought_in: Cents::ZERO,
        member_visits: 0,
        known: Known::Final,
        took_place: true,
    }
}

fn flat(base: i64) -> PayTerms {
    PayTerms::PerSession {
        base: cents(base),
        bonus: None,
        who: WhoCounts::Came,
    }
}

fn gave(taught: Vec<Taught>) -> Worked {
    Worked {
        taught,
        ..Worked::default()
    }
}

fn amounts(statement: &Statement) -> Vec<i64> {
    statement
        .lines
        .iter()
        .map(|line| line.amount.get())
        .collect()
}

/// What was released, as the next statement hears of it.
fn released(worked: Worked, made: &Statement, days: (Date, Date)) -> Worked {
    let mut paid = worked.paid;
    for line in &made.lines {
        match paid.iter_mut().find(|one| one.about == line.about) {
            Some(one) => one.amount = one.amount.plus(line.amount).unwrap(),
            None => paid.push(Paid {
                about: line.about.clone(),
                label: line.label.clone(),
                day: line.day,
                amount: line.amount,
            }),
        }
    }
    Worked {
        paid,
        released: [worked.released, vec![days]].concat(),
        ..worked
    }
}

/// One class by these terms.
fn one(terms: PayTerms, taught: Taught) -> i64 {
    let made = statement(&[agreed(1, terms)], &gave(vec![taught]), DAYS).unwrap();
    assert_eq!(made.gaps, []);
    made.total.get()
}

#[test]
fn a_class_is_paid_by_its_terms() {
    let bonus = PayTerms::PerSession {
        base: cents(4_000),
        bonus: Some(Bonus {
            above: 8,
            each: cents(300),
        }),
        who: WhoCounts::Came,
    };
    let each = |who| PayTerms::PerPerson {
        each: cents(700),
        least: cents(3_000),
        most: Some(cents(9_000)),
        who,
    };
    let share = PayTerms::Share {
        share: Bps::new(6_000).unwrap(),
        fees: Bps::new(300).unwrap(),
        costs: cents(2_000),
        member_visit: cents(1_000),
        least: cents(1_500),
    };
    let missed = Taught {
        missed: 2,
        ..class(1, MONDAY, 5)
    };
    let long = Taught {
        minutes: 75,
        ..class(1, MONDAY, 1)
    };
    let brought = |amount| Taught {
        brought_in: cents(amount),
        ..class(1, MONDAY, 5)
    };
    let members = Taught {
        member_visits: 3,
        ..brought(15_000)
    };
    let hour = PayTerms::PerTaughtHour {
        rate: cents(5_001),
        who: WhoCounts::Came,
    };
    for (terms, taught, expected) in [
        (flat(4_000), class(1, MONDAY, 0), 4_000),
        (bonus, class(1, MONDAY, 8), 4_000),
        (bonus, class(1, MONDAY, 11), 4_900),
        (each(WhoCounts::Came), class(1, MONDAY, 2), 3_000),
        (each(WhoCounts::Came), missed.clone(), 3_500),
        (each(WhoCounts::HadAPlace), missed, 4_900),
        (each(WhoCounts::Came), class(1, MONDAY, 20), 9_000),
        // 62.5125 dollars, rounded half up.
        (hour, long, 6_251),
        // (150.00 - 4.50 - 20.00) × 60%
        (share, brought(15_000), 7_530),
        // The same with 30.00 more for three members.
        (share, members, 9_330),
        // What it brought in is less than the costs.
        (share, brought(1_000), 1_500),
    ] {
        assert_eq!(one(terms, taught), expected, "{terms:?}");
    }
}

#[test]
fn a_private_session_that_was_called_off_late_is_paid_only_where_that_was_agreed() {
    let off = Taught {
        took_place: false,
        missed: 1,
        brought_in: cents(8_000),
        ..class(1, MONDAY, 0)
    };
    let flat = |who| PayTerms::PerSession {
        base: cents(4_000),
        bonus: None,
        who,
    };
    let share = PayTerms::Share {
        share: Bps::new(5_000).unwrap(),
        fees: Bps::default(),
        costs: Cents::ZERO,
        member_visit: Cents::ZERO,
        least: cents(3_000),
    };
    assert_eq!(one(flat(WhoCounts::Came), off.clone()), 0);
    assert_eq!(one(flat(WhoCounts::HadAPlace), off.clone()), 4_000);
    assert_eq!(one(share, off.clone()), 4_000);
    let free = Taught {
        brought_in: Cents::ZERO,
        ..off
    };
    assert_eq!(one(share, free), 0);
}

#[test]
fn the_terms_of_a_service_come_before_those_for_all() {
    let special = Agreed {
        service: Some(Id::example(2)),
        ..agreed(2, flat(9_000))
    };
    let terms = [agreed(1, flat(4_000)), special];
    let other = Taught {
        service: Id::example(2),
        ..class(2, MONDAY, 1)
    };
    let made = statement(&terms, &gave(vec![class(1, MONDAY, 1), other]), DAYS).unwrap();
    assert_eq!(made.total, cents(13_000));
}

#[test]
fn new_terms_begin_on_their_day_and_the_old_ones_never_come_back() {
    let wednesday = date(2027, 1, 6);
    let new = Agreed {
        from: wednesday,
        until: Some(date(2027, 1, 7)),
        ..agreed(2, flat(5_000))
    };
    let terms = [agreed(1, flat(4_000)), new];
    let days = [5, 6, 7, 8].map(|day| class(u8::try_from(day).unwrap(), date(2027, 1, day), 1));
    let made = statement(&terms, &gave(days.to_vec()), DAYS).unwrap();
    assert_eq!(amounts(&made), [4_000, 5_000, 5_000]);
    assert!(matches!(
        made.gaps[..],
        [PayGap::NoTermsForSession { day, .. }] if day == date(2027, 1, 8)
    ));
    let same = agreed(3, flat(1));
    assert_eq!(terms.iter().filter(|old| old.is_same_as(&same)).count(), 1);
    // Terms that were taken back never were there.
    let mut back = terms.clone();
    assert!(back[1].can_end(date(2027, 1, 5)) && !back[1].can_end(MONDAY));
    back[1].until = Some(date(2027, 1, 5));
    let made = statement(&back, &gave(days.to_vec()), DAYS).unwrap();
    assert_eq!(amounts(&made), [4_000; 4]);
    let salary = agreed(3, PayTerms::NotPaidHere);
    assert!(can_begin(&salary));
    let for_one = Agreed {
        service: Some(Id::example(1)),
        ..salary
    };
    assert!(!can_begin(&for_one));
}

#[test]
fn what_is_not_known_is_a_gap_and_never_a_guess() {
    let share = PayTerms::Share {
        share: Bps::WHOLE,
        fees: Bps::default(),
        costs: Cents::ZERO,
        member_visit: Cents::ZERO,
        least: Cents::ZERO,
    };
    let fresh = Taught {
        known: Known::NotFinal,
        ..class(2, MONDAY, 3)
    };
    let ahead = Taught {
        known: Known::Ahead,
        ..class(3, MONDAY, 0)
    };
    let worked = gave(vec![class(1, MONDAY, 3), fresh, ahead]);
    let made = statement(&[agreed(1, share)], &worked, DAYS).unwrap();
    assert_eq!(amounts(&made), [0]);
    assert!(matches!(made.gaps[..], [PayGap::NotFinal { .. }]));
    // A flat amount does not depend on who came.
    let made = statement(&[agreed(1, flat(4_000))], &worked, DAYS).unwrap();
    assert_eq!(amounts(&made), [4_000, 4_000]);
}

fn hours(day: Date, minutes: u32) -> HoursOn {
    HoursOn {
        day,
        minutes,
        is_approved: true,
    }
}

fn hourly(rate: i64) -> PayTerms {
    PayTerms::Hourly { rate: cents(rate) }
}

#[test]
fn approved_hours_are_paid_at_the_rate_of_their_day() {
    let raised = Agreed {
        from: date(2027, 1, 7),
        ..agreed(2, hourly(2_250))
    };
    let terms = [agreed(1, hourly(2_000)), raised];
    let worked = Worked {
        hours: vec![hours(MONDAY, 90), hours(date(2027, 1, 8), 45)],
        ..Worked::default()
    };
    let made = statement(&terms, &worked, DAYS).unwrap();
    // 1.5 × 20.00 and 0.75 × 22.50, which is 16.875.
    assert_eq!(amounts(&made), [3_000 + 1_688]);
    let mut waiting = worked.clone();
    waiting.hours[1].is_approved = false;
    let made = statement(&terms, &waiting, DAYS).unwrap();
    assert_eq!(made.gaps, [PayGap::HoursNotApproved { monday: MONDAY }]);
    let made = statement(&[agreed(1, flat(1))], &worked, DAYS).unwrap();
    assert_eq!(made.gaps, [PayGap::NoTermsForHours { monday: MONDAY }]);
}

#[test]
fn a_salary_covers_what_has_no_terms_of_its_own() {
    let salary = PayTerms::Salary {
        yearly: cents(5_200_000),
    };
    let worked = Worked {
        taught: vec![class(1, MONDAY, 4)],
        hours: vec![HoursOn {
            is_approved: false,
            ..hours(MONDAY, 600)
        }],
        ..Worked::default()
    };
    let made = statement(&[agreed(1, salary)], &worked, DAYS).unwrap();
    assert_eq!((made.total, &made.gaps[..]), (cents(200_000), &[][..]));
    assert_eq!(made.lines.len(), 2);
    // Classes that were agreed apart come on top.
    let made = statement(&[agreed(1, salary), agreed(2, flat(4_000))], &worked, DAYS);
    assert_eq!(made.unwrap().total, cents(204_000));
    let made = statement(&[agreed(1, PayTerms::NotPaidHere)], &worked, DAYS).unwrap();
    assert_eq!(made, Statement::default());
}

#[test]
fn a_salary_that_begins_in_the_middle_of_a_week_is_paid_by_the_day() {
    let salary = Agreed {
        from: date(2027, 1, 15),
        ..agreed(
            1,
            PayTerms::Salary {
                yearly: cents(3_640_000),
            },
        )
    };
    let made = statement(&[salary], &Worked::default(), DAYS).unwrap();
    // From Friday to Sunday, at 100.00 a day.
    assert_eq!(amounts(&made), [30_000]);
}

#[test]
fn what_changed_after_a_release_comes_on_the_next_one_and_once() {
    let terms = [agreed(1, flat(4_000)), agreed(2, hourly(2_000))];
    let worked = Worked {
        taught: vec![class(1, MONDAY, 5), class(2, MONDAY, 5)],
        hours: vec![hours(MONDAY, 60)],
        ..Worked::default()
    };
    let first = statement(&terms, &worked, DAYS).unwrap();
    assert_eq!(first.total, cents(10_000));
    let mut worked = released(worked, &first, DAYS);
    assert_eq!(
        statement(&terms, &worked, NEXT).unwrap(),
        Statement::default()
    );

    // Someone else gave the second class, a third one was missing, and there was one more hour.
    worked.taught.remove(1);
    worked.taught.push(class(3, date(2027, 1, 12), 5));
    worked.hours.push(hours(date(2027, 1, 5), 60));
    let second = statement(&terms, &worked, NEXT).unwrap();
    assert_eq!(amounts(&second), [2_000, -4_000, 4_000]);
    assert_eq!(second.lines[1].basis, PayBasis::Gone);
    let worked = released(worked, &second, NEXT);
    let third = (date(2027, 2, 1), date(2027, 2, 14));
    assert_eq!(
        statement(&terms, &worked, third).unwrap(),
        Statement::default()
    );
}

#[test]
fn a_week_that_was_opened_again_keeps_what_was_paid_until_it_is_approved() {
    let terms = [agreed(2, hourly(2_000))];
    let worked = Worked {
        hours: vec![hours(MONDAY, 60)],
        ..Worked::default()
    };
    let first = statement(&terms, &worked, DAYS).unwrap();
    let mut worked = released(worked, &first, DAYS);
    worked.hours[0] = HoursOn {
        is_approved: false,
        ..hours(MONDAY, 30)
    };
    assert_eq!(
        statement(&terms, &worked, NEXT).unwrap(),
        Statement {
            late: vec![PayGap::HoursNotApproved { monday: MONDAY }],
            ..Statement::default()
        }
    );
    worked.hours[0].is_approved = true;
    assert_eq!(
        statement(&terms, &worked, NEXT).unwrap().total,
        cents(-1_000)
    );
}

#[test]
fn another_length_of_the_pay_period_pays_no_day_twice() {
    let terms = [agreed(
        1,
        PayTerms::Salary {
            yearly: cents(5_200_000),
        },
    )];
    let first = statement(&terms, &Worked::default(), DAYS).unwrap();
    let worked = released(Worked::default(), &first, DAYS);
    let four_weeks = (MONDAY, date(2027, 1, 31));
    let made = statement(&terms, &worked, four_weeks).unwrap();
    assert_eq!(made.total, cents(200_000));
}

#[test]
fn amounts_that_nobody_can_mean_are_refused() {
    let per_person = |least, most| PayTerms::PerPerson {
        each: cents(1),
        least: cents(least),
        most: Some(cents(most)),
        who: WhoCounts::Came,
    };
    for (terms, fits) in [
        (flat(0), true),
        (flat(-1), false),
        (hourly(1_000_000_001), false),
        (per_person(500, 500), true),
        (per_person(501, 500), false),
        (PayTerms::NotPaidHere, true),
    ] {
        assert_eq!(terms.is_sound(), fits, "{terms:?}");
    }
}

proptest! {
    #[test]
    fn a_year_of_weeks_is_the_whole_salary(yearly in 0_i64..100_000_000, begins in 0_i32..500) {
        let terms = [agreed(1, PayTerms::Salary { yearly: cents(yearly) })];
        let first = crate::time_card::after(MONDAY, begins.saturating_mul(7));
        let last = crate::time_card::after(first, 363);
        let made = statement(&terms, &Worked::default(), (first, last)).unwrap();
        prop_assert_eq!(made.total, cents(yearly));
        prop_assert_eq!(made.lines.len(), if yearly == 0 { made.lines.len() } else { 52 });
    }

    /// However often terms and work change, all statements together pay what is right in the end.
    #[test]
    fn all_statements_together_pay_what_is_right(
        rates in proptest::collection::vec(0_i64..10_000, 1..6),
        kept in proptest::collection::vec(any::<bool>(), 6),
    ) {
        let mut worked = Worked::default();
        let mut sum = Cents::ZERO;
        let mut right = Cents::ZERO;
        for (nth, rate) in rates.iter().enumerate() {
            let begin = i32::try_from(nth).unwrap().saturating_mul(14);
            let from = crate::time_card::after(MONDAY, begin);
            let days = (from, crate::time_card::after(from, 13));
            // All that was given so far, as it stands now.
            worked.taught = kept.iter().take(nth.saturating_add(1)).enumerate()
                .filter(|(at, kept)| **kept || *at == nth)
                .map(|(at, _)| {
                    let day = crate::time_card::after(MONDAY, i32::try_from(at).unwrap().saturating_mul(14));
                    class(u8::try_from(at.saturating_add(1)).unwrap(), day, 1)
                })
                .collect();
            let made = statement(&[agreed(1, flat(*rate))], &worked, days).unwrap();
            sum = sum.plus(made.total).unwrap();
            right = cents(*rate).times(u32::try_from(worked.taught.len()).unwrap()).unwrap();
            worked = released(worked, &made, days);
        }
        prop_assert_eq!(sum, right);
    }
}
