use std::collections::BTreeSet;

use jiff::civil::date;
use proptest::prelude::*;

use super::*;

const ONE: NonZeroU16 = NonZeroU16::MIN;

fn cents(amount: i64) -> Cents {
    Cents::new(amount).unwrap()
}

fn session(local_on: Date) -> SessionToCover {
    SessionToCover {
        service: Id::example(1),
        tags: BTreeSet::new(),
        option: None,
        studio: Id::example(1),
        course: None,
        local_on,
    }
}

/// A pack of ten for $120, good for all of January.
fn pack(number: u8) -> PassFacts {
    PassFacts {
        id: Id::example(number),
        state: PassState::Active,
        source: PassSource::Order,
        window: Window::Fixed {
            from: date(2027, 1, 1),
            until: Some(date(2027, 1, 31)),
        },
        left: UsesLeft::Count(10),
        value_left: cents(12_000),
        course: None,
        covers: vec![Coverage::default()],
        away: None,
        stopped: false,
        created_at: Timestamp::UNIX_EPOCH,
    }
}

fn until(day: Date) -> Window {
    Window::Fixed {
        from: date(2027, 1, 1),
        until: Some(day),
    }
}

fn picked(passes: &[PassFacts], session: &SessionToCover) -> Option<Id<Pass>> {
    choose(passes, session, ONE, &Wish::Best)
        .ok()
        .map(|used| used.pass)
}

#[test]
fn a_use_of_a_pack_earns_an_equal_share_and_the_last_takes_the_rest() {
    let mut pass = pack(1);
    pass.left = UsesLeft::Count(3);
    pass.value_left = cents(10_000);
    let mut earned = Vec::new();
    for _ in 0..3 {
        let used = pass.use_for(&session(date(2027, 1, 5)), ONE).unwrap();
        earned.push(used.value.get());
        pass.left = used.left;
        pass.value_left = pass.value_left.minus(used.value).unwrap();
    }
    assert_eq!(earned, [3_333, 3_334, 3_333]);
    assert_eq!(
        pass.use_for(&session(date(2027, 1, 5)), ONE),
        Err(PassProblem::TooFewUses { left: 0 })
    );
}

#[test]
fn a_membership_visit_earns_nothing_because_its_days_do() {
    let member = PassFacts {
        source: PassSource::Membership,
        left: UsesLeft::Unlimited,
        ..pack(1)
    };
    let used = member.use_for(&session(date(2027, 1, 5)), ONE).unwrap();
    assert_eq!((used.value, used.left), (Cents::ZERO, UsesLeft::Unlimited));
}

#[test]
fn each_reason_to_refuse_has_a_name() {
    let day = date(2027, 1, 5);
    let ask = |pass: PassFacts, on| pass.use_for(&session(on), ONE).unwrap_err();
    let paused = PassFacts {
        state: PassState::Paused,
        ..pack(1)
    };
    assert_eq!(ask(paused, day), PassProblem::NotActive(PassState::Paused));
    let other = Coverage {
        service: Some(Id::example(2)),
        ..Coverage::default()
    };
    let elsewhere = PassFacts {
        covers: vec![other],
        ..pack(1)
    };
    assert_eq!(ask(elsewhere, day), PassProblem::NotForThis);
    assert_eq!(
        ask(pack(1), date(2026, 12, 31)),
        PassProblem::StartsOn(date(2027, 1, 1))
    );
    assert_eq!(
        ask(pack(1), date(2027, 2, 1)),
        PassProblem::EndedOn(date(2027, 1, 31))
    );
    assert!(pack(1).use_for(&session(date(2027, 1, 31)), ONE).is_ok());
}

#[test]
fn a_pass_that_starts_on_first_use_takes_an_earlier_class_if_both_fit() {
    let fresh = Window::FromFirstUse {
        lasts: Lasts::Days(NonZeroU16::new(7).unwrap()),
        used: None,
    };
    let pass = |window| PassFacts { window, ..pack(1) };
    let window_after = |window, on| {
        let used = pass(window).use_for(&session(on), ONE);
        used.map(|used| used.window)
    };
    assert_eq!(fresh.until(), None);
    let friday = window_after(fresh, date(2027, 1, 8)).unwrap();
    assert_eq!(friday.until(), Some(date(2027, 1, 15)));
    let wednesday = window_after(friday, date(2027, 1, 6)).unwrap();
    assert_eq!(wednesday.until(), Some(date(2027, 1, 13)));
    // Starting on December 30 would end it before Friday's class.
    assert_eq!(
        window_after(friday, date(2026, 12, 30)),
        Err(PassProblem::EndedOn(date(2027, 1, 6)))
    );
    assert_eq!(
        window_after(friday, date(2027, 1, 16)),
        Err(PassProblem::EndedOn(date(2027, 1, 15)))
    );
}

#[test]
fn passes_are_used_in_the_order_that_is_kindest_to_the_client() {
    let run = Some(Id::example(1));
    let day = date(2027, 1, 5);
    let of_course = SessionToCover {
        course: run.clone(),
        ..session(day)
    };
    let course = PassFacts {
        course: run,
        covers: vec![],
        ..pack(1)
    };
    let member = PassFacts {
        source: PassSource::Membership,
        ..pack(2)
    };
    let ends_soon = PassFacts {
        window: until(date(2027, 1, 10)),
        ..pack(3)
    };
    let few_left = PassFacts {
        left: UsesLeft::Count(1),
        ..pack(4)
    };
    let endless = PassFacts {
        window: Window::Fixed {
            from: day,
            until: None,
        },
        ..pack(5)
    };
    let newer = PassFacts {
        created_at: Timestamp::constant(5, 0),
        ..pack(0)
    };
    let mut passes = vec![endless, newer, pack(6), few_left, ends_soon, member, course];
    let expected = [1_u8, 2, 3, 4, 6, 0, 5];
    for number in expected {
        assert_eq!(picked(&passes, &of_course), Some(Id::example(number)));
        passes.retain(|pass| pass.id != Id::example(number));
    }
    assert_eq!(picked(&passes, &of_course), None);
}

#[test]
fn a_course_pass_is_only_for_its_own_course() {
    let course = PassFacts {
        course: Some(Id::example(1)),
        ..pack(1)
    };
    assert_eq!(picked(&[course], &session(date(2027, 1, 5))), None);
}

#[test]
fn a_client_may_pick_another_pass_but_not_one_that_does_not_fit() {
    let day = date(2027, 1, 5);
    let sooner = PassFacts {
        window: until(date(2027, 1, 10)),
        ..pack(1)
    };
    let over = PassFacts {
        window: until(date(2027, 1, 4)),
        ..pack(3)
    };
    let passes = [sooner, pack(2), over];
    let wish = |number| {
        choose(
            &passes,
            &session(day),
            ONE,
            &Wish::This(Id::example(number)),
        )
    };
    assert_eq!(wish(2).unwrap().pass, Id::example(2));
    let ended = Unusable {
        pass: Id::example(3),
        problem: PassProblem::EndedOn(date(2027, 1, 4)),
    };
    assert_eq!(wish(3), Err(vec![ended]));
    assert_eq!(wish(9), Err(vec![]));
}

#[test]
fn a_pass_is_over_only_after_its_last_day_everywhere() {
    let window = until(date(2027, 1, 31));
    assert!(!is_over(window, date(2027, 1, 31)));
    assert!(is_over(window, date(2027, 2, 1)));
    let unused = Window::FromFirstUse {
        lasts: Lasts::Forever,
        used: None,
    };
    assert!(!is_over(unused, Date::MAX));
}

#[test]
fn a_cancelled_class_moves_an_end_that_is_near() {
    let days = NonZeroU16::new(14).unwrap();
    let moved = |until| end_after_cancelled_class(until, date(2027, 1, 20), days);
    assert_eq!(moved(Some(date(2027, 1, 27))), Some(date(2027, 2, 10)));
    assert_eq!(moved(Some(date(2027, 1, 28))), None);
    assert_eq!(moved(None), None);
}

prop_compose! {
    fn any_pass()(
        uses in 0_u32..5,
        value in 0_i64..50_000,
        service in prop::option::of(1_u8..3),
        from in 1_i8..20,
        length in 0_i8..11,
    ) -> PassFacts {
        PassFacts {
            left: UsesLeft::Count(uses),
            value_left: cents(value),
            covers: vec![Coverage { service: service.map(Id::example), ..Coverage::default() }],
            window: Window::Fixed {
                from: date(2027, 1, from),
                until: Some(date(2027, 1, from.saturating_add(length))),
            },
            ..pack(0)
        }
    }
}

#[test]
fn a_chosen_pass_always_fits_and_never_goes_below_zero() {
    proptest!(|(mut passes in prop::collection::vec(any_pass(), 0..8), day in 1_i8..31, uses in 1_u16..4)| {
        for (number, pass) in (0_u8..).zip(&mut passes) {
            pass.id = Id::example(number);
        }
        let session = session(date(2027, 1, day));
        let uses = NonZeroU16::new(uses).unwrap();
        let fits = |pass: &PassFacts| pass.covers[0].covers(&session)
            && matches!(pass.window, Window::Fixed { from, until }
                if from <= session.local_on && until >= Some(session.local_on))
            && pass.left.count() >= u32::from(uses.get());
        match choose(&passes, &session, uses, &Wish::Best) {
            Ok(chosen) => {
                let before = passes.iter().find(|pass| pass.id == chosen.pass && fits(pass));
                prop_assert!(before.is_some_and(|pass| chosen.value <= pass.value_left));
            }
            Err(problems) => {
                prop_assert_eq!(problems.len(), passes.len());
                prop_assert!(!passes.iter().any(fits));
            }
        }
    });
}

#[test]
fn a_new_pass_has_days_only_if_it_starts_when_it_is_bought() {
    let lasts = Lasts::Days(NonZeroU16::new(30).unwrap());
    let today = date(2027, 1, 5);
    let days = |starts| first_days(Validity { starts, lasts }, today);
    assert_eq!(
        days(StartsOn::Purchase),
        (Some(today), Some(date(2027, 2, 4)))
    );
    assert_eq!(days(StartsOn::FirstUse), (None, None));
}

#[test]
fn a_freeze_moves_the_end_by_the_days_that_were_lost() {
    let (first, until) = (date(2027, 1, 3), date(2027, 1, 31));
    let fixed = |from, until| Window::Fixed { from, until };
    let after = |window, today| days_after_freeze(window, date(2027, 1, 5), today);
    let pass = fixed(first, Some(until));
    assert_eq!(after(pass, date(2027, 1, 5)), None, "the same day");
    let moved = Some((first, date(2027, 2, 10)));
    assert_eq!(after(pass, date(2027, 1, 15)), moved);
    assert_eq!(after(fixed(first, None), date(2027, 1, 15)), None);
    // It only began on the tenth, so five days were lost.
    let later = date(2027, 1, 10);
    let moved = Some((later, date(2027, 2, 5)));
    assert_eq!(after(fixed(later, Some(until)), date(2027, 1, 15)), moved);
    assert_eq!(after(fixed(later, Some(until)), date(2027, 1, 8)), None);
}

#[test]
fn a_pass_stays_open_for_two_days_after_its_last_one() {
    let from = date(2027, 1, 1);
    let until = Some(date(2027, 1, 31));
    let window = Window::Fixed { from, until };
    assert!(is_over(window, date(2027, 2, 1)));
    assert!(!can_close(window, date(2027, 2, 2)));
    assert!(can_close(window, date(2027, 2, 3)));
}

#[test]
fn visits_are_never_taken_below_none() {
    for (left, more, fits) in [
        (UsesLeft::Count(3), -3, true),
        (UsesLeft::Count(3), -4, false),
        (UsesLeft::Count(3), 0, false),
        (UsesLeft::Count(0), 1, true),
        (UsesLeft::Count(0), 1_000, true),
        (UsesLeft::Count(0), 1_001, false),
        (UsesLeft::Count(5_000), -1_001, false),
        (UsesLeft::Unlimited, 1, false),
    ] {
        assert_eq!(can_change_visits(left, more), fits, "{left:?} {more}");
    }
}

#[test]
fn a_pass_covers_no_day_of_a_freeze() {
    let days = Days {
        from: date(2027, 1, 8),
        until: date(2027, 1, 12),
    };
    let away = PassFacts {
        away: Some(days),
        ..pack(1)
    };
    let covers = |day: Date| away.use_for(&session(day), ONE).is_ok();
    let days = [7, 8, 11, 12].map(|day| covers(date(2027, 1, day)));
    assert_eq!(days, [true, false, false, true]);
}
