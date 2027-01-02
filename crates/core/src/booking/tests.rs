use std::collections::BTreeSet;

use jiff::civil::date;
use proptest::prelude::*;

use super::*;
use crate::money::Cents;
use crate::pass::{PassProblem, PassSource, PassState, UsesLeft, Window};
use crate::product::Coverage;

/// 9:30 on January 6 in New York.
fn start() -> Timestamp {
    "2027-01-06T14:30:00Z".parse().unwrap()
}

/// Minutes after the start, or before it.
fn at(minutes: i64) -> Timestamp {
    start()
        .checked_add(SignedDuration::from_mins(minutes))
        .unwrap()
}

fn hours_before(hours: i64) -> Timestamp {
    at(hours.saturating_mul(-60))
}

fn pass(number: u8, left: u32) -> PassFacts {
    PassFacts {
        id: Id::example(number),
        state: PassState::Active,
        source: PassSource::Order,
        window: Window::Fixed {
            from: date(2027, 1, 1),
            until: None,
        },
        left: UsesLeft::Count(left),
        value_left: Cents::new(10_000).unwrap(),
        course: None,
        covers: vec![Coverage::default()],
        away: None,
        stopped: false,
        created_at: Timestamp::UNIX_EPOCH,
    }
}

/// A class for ten in the room. Nobody has booked, and this person has a pass.
fn facts() -> BookingFacts {
    BookingFacts {
        session: SessionFacts {
            state: SessionState::Open,
            starts_at: start(),
            ends_at: at(60),
            places: Places {
                in_person: 10,
                online: 0,
            },
            cover: SessionToCover {
                service: Id::example(1),
                tags: BTreeSet::new(),
                option: None,
                studio: Id::example(1),
                course: None,
                local_on: date(2027, 1, 6),
            },
            uses: NonZeroU16::MIN,
        },
        taken: Places::default(),
        waiting: 0,
        person: Standing::Active,
        clash: None,
        policy: BookingPolicy::default(),
        passes: vec![pass(1, 3)],
        current: None,
    }
}

fn full() -> BookingFacts {
    BookingFacts {
        taken: Places {
            in_person: 10,
            online: 0,
        },
        ..facts()
    }
}

fn client(if_full: IfFull) -> BookingAsk {
    BookingAsk {
        by: AskedBy::Client,
        mode: Attendance::InPerson,
        pay: PayWish::Pass(Wish::Best),
        if_full,
    }
}

fn staff(if_full: IfFull) -> BookingAsk {
    BookingAsk {
        by: AskedBy::Staff,
        pay: PayWish::PassOrDesk,
        ..client(if_full)
    }
}

const AT_DESK: Result<BookingPlan, BookingRefusal> = Ok(BookingPlan::Confirm {
    pay: PayWith::AtDesk,
});

fn uses_pass(plan: &Result<BookingPlan, BookingRefusal>) -> bool {
    let Ok(BookingPlan::Confirm { pay }) = plan else {
        return false;
    };
    matches!(pay, PayWith::Pass(_))
}

#[test]
fn every_state_and_event() {
    use BookingEvent as E;
    use BookingState as S;
    let events = [
        E::PaidFor,
        E::PlaceGiven,
        E::PlaceOffered,
        E::Accepted,
        E::AcceptedToPay,
        E::GivenUp,
        E::RanOut,
        E::CancelledInTime,
        E::CancelledLate,
        E::CheckedIn,
        E::CheckInUndone,
        E::NotSeen,
        E::Forgiven,
        E::SessionCancelled,
    ];
    let allowed = [
        (S::Held, E::PaidFor, S::Booked),
        (S::Held, E::GivenUp, S::Cancelled),
        (S::Held, E::RanOut, S::Cancelled),
        (S::Held, E::SessionCancelled, S::Cancelled),
        (S::Waitlisted, E::PlaceGiven, S::Booked),
        (S::Waitlisted, E::PlaceOffered, S::Offered),
        (S::Waitlisted, E::Accepted, S::Booked),
        (S::Waitlisted, E::AcceptedToPay, S::Held),
        (S::Waitlisted, E::GivenUp, S::Cancelled),
        (S::Waitlisted, E::RanOut, S::Cancelled),
        (S::Waitlisted, E::SessionCancelled, S::Cancelled),
        (S::Offered, E::Accepted, S::Booked),
        (S::Offered, E::AcceptedToPay, S::Held),
        (S::Offered, E::GivenUp, S::Cancelled),
        (S::Offered, E::RanOut, S::Cancelled),
        (S::Offered, E::SessionCancelled, S::Cancelled),
        (S::Booked, E::CancelledInTime, S::Cancelled),
        (S::Booked, E::CancelledLate, S::LateCancelled),
        (S::Booked, E::CheckedIn, S::Attended),
        (S::Booked, E::NotSeen, S::NoShow),
        (S::Booked, E::SessionCancelled, S::Cancelled),
        (S::LateCancelled, E::Forgiven, S::Cancelled),
        (S::Attended, E::CheckInUndone, S::Booked),
        (S::Attended, E::SessionCancelled, S::Cancelled),
        (S::NoShow, E::CheckedIn, S::Attended),
        (S::NoShow, E::Forgiven, S::Cancelled),
        (S::NoShow, E::SessionCancelled, S::Cancelled),
    ];
    for state in S::ALL {
        for event in events {
            let expected = allowed
                .iter()
                .find(|(from, by, _)| (*from, *by) == (state, event))
                .map(|(_, _, to)| *to)
                .ok_or(NotAllowed);
            assert_eq!(state.next(event), expected, "{state:?} {event:?}");
        }
    }
}

#[test]
fn a_client_with_a_pass_books_with_it() {
    let plan = decide_booking(&facts(), &client(IfFull::Refuse), hours_before(24));
    assert!(uses_pass(&plan));
}

#[test]
fn booking_opens_and_closes_by_the_policy_and_the_desk_books_until_the_end() {
    let mut facts = facts();
    facts.policy.opens_days = 7;
    facts.policy.closes_minutes = 60;
    let ask = |ask: BookingAsk, now| decide_booking(&facts, &ask, now);
    let opens_at = hours_before(7 * 24);
    let early = ask(client(IfFull::Refuse), hours_before(7 * 24 + 1));
    assert_eq!(early, Err(BookingRefusal::NotOpenYet { opens_at }));
    assert!(uses_pass(&ask(client(IfFull::Refuse), opens_at)));
    assert!(uses_pass(&ask(client(IfFull::Refuse), hours_before(2))));
    let late = ask(client(IfFull::Refuse), hours_before(1));
    assert_eq!(late, Err(BookingRefusal::Closed));
    let walk_in = at(10);
    assert!(uses_pass(&ask(staff(IfFull::Refuse), walk_in)));
    assert!(uses_pass(&ask(staff(IfFull::Refuse), hours_before(2000))));
    let over = ask(staff(IfFull::Refuse), at(60));
    assert_eq!(over, Err(BookingRefusal::Closed));
}

#[test]
fn what_is_cancelled_or_a_draft_takes_no_bookings() {
    for (state, refusal) in [
        (SessionState::Cancelled, BookingRefusal::SessionCancelled),
        (SessionState::Draft, BookingRefusal::Closed),
        (SessionState::Finished, BookingRefusal::Closed),
    ] {
        let mut facts = facts();
        facts.session.state = state;
        for ask in [client(IfFull::Wait), staff(IfFull::AddPlace)] {
            let answer = decide_booking(&facts, &ask, hours_before(24));
            assert_eq!(answer, Err(refusal.clone()));
        }
    }
}

#[test]
fn a_full_class_has_a_waitlist_and_only_the_desk_adds_a_place() {
    let now = hours_before(24);
    let ask = |ask| decide_booking(&full(), &ask, now);
    let can_wait = CanWait::Yes;
    let refused = Err(BookingRefusal::Full { can_wait });
    assert_eq!(ask(client(IfFull::Refuse)), refused);
    assert_eq!(ask(client(IfFull::AddPlace)), refused);
    assert_eq!(ask(client(IfFull::Wait)), Ok(BookingPlan::JoinWaitlist));
    assert!(uses_pass(&ask(staff(IfFull::AddPlace))));
    let long = BookingFacts {
        waiting: 20,
        ..full()
    };
    let can_wait = CanWait::No;
    let refused = Err(BookingRefusal::Full { can_wait });
    assert_eq!(decide_booking(&long, &client(IfFull::Wait), now), refused);
}

#[test]
fn who_waits_can_take_a_place_that_is_free_again() {
    let waits = |facts| BookingFacts {
        current: Some(BookingState::Waitlisted),
        ..facts
    };
    let now = hours_before(3);
    let taken = decide_booking(&waits(facts()), &client(IfFull::Wait), now);
    assert!(uses_pass(&taken));
    let still = decide_booking(&waits(full()), &client(IfFull::Wait), now);
    assert_eq!(still, Ok(BookingPlan::Already(BookingState::Waitlisted)));
}

#[test]
fn booking_twice_is_booking_once() {
    for state in [
        BookingState::Booked,
        BookingState::Held,
        BookingState::Attended,
    ] {
        let facts = BookingFacts {
            current: Some(state),
            passes: Vec::new(),
            ..full()
        };
        let again = decide_booking(&facts, &client(IfFull::Refuse), at(24 * 60));
        assert_eq!(again, Ok(BookingPlan::Already(state)));
    }
}

#[test]
fn a_kept_place_is_booked_once_something_pays_for_it() {
    // The class is full and closed by now, but this place was theirs before.
    let kept = |facts| BookingFacts {
        current: Some(BookingState::Held),
        ..facts
    };
    let now = hours_before(0);
    let paid = decide_booking(&kept(full()), &client(IfFull::Refuse), now);
    assert!(uses_pass(&paid), "{paid:?}");
    let mut nothing = kept(full());
    nothing.passes = Vec::new();
    nothing.policy.without_pass = WithoutPass::PayOnline;
    let still = Ok(BookingPlan::Already(BookingState::Held));
    let again = decide_booking(&nothing, &client(IfFull::Refuse), now);
    assert_eq!(again, still);
    assert_eq!(
        decide_booking(&nothing, &staff(IfFull::Refuse), now),
        AT_DESK
    );
    let mut cancelled = kept(full());
    cancelled.session.state = SessionState::Cancelled;
    let again = decide_booking(&cancelled, &client(IfFull::Refuse), now);
    assert_eq!(again, still);
}

#[test]
fn without_a_pass_the_policy_decides_for_clients() {
    let now = hours_before(24);
    let mut facts = BookingFacts {
        passes: vec![pass(1, 0)],
        ..facts()
    };
    let refused = decide_booking(&facts, &client(IfFull::Refuse), now);
    let Err(BookingRefusal::NoUsablePass(problems)) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(problems[0].problem, PassProblem::TooFewUses { left: 0 });
    assert_eq!(decide_booking(&facts, &staff(IfFull::Refuse), now), AT_DESK);
    facts.policy.without_pass = WithoutPass::AtDesk;
    assert_eq!(
        decide_booking(&facts, &client(IfFull::Refuse), now),
        AT_DESK
    );
    facts.policy.without_pass = WithoutPass::PayOnline;
    let until = at(-24 * 60 + 10);
    assert_eq!(
        decide_booking(&facts, &client(IfFull::Refuse), now),
        Ok(BookingPlan::HoldForPayment { until })
    );
    // Whoever names a pass wants that one.
    let named = BookingAsk {
        pay: PayWish::Pass(Wish::This(Id::example(1))),
        ..staff(IfFull::Refuse)
    };
    let refused = decide_booking(&facts, &named, now);
    assert!(matches!(refused, Err(BookingRefusal::NoUsablePass(_))));
}

#[test]
fn who_pays_at_the_desk_keeps_the_pass() {
    let ask = BookingAsk {
        pay: PayWish::AtDesk,
        ..staff(IfFull::Refuse)
    };
    assert_eq!(decide_booking(&facts(), &ask, hours_before(24)), AT_DESK);
}

#[test]
fn nobody_is_in_two_places_or_where_nothing_is_held() {
    let now = hours_before(24);
    let with = Id::example(7);
    let busy = BookingFacts {
        clash: Some(with.clone()),
        ..facts()
    };
    assert_eq!(
        decide_booking(&busy, &client(IfFull::Refuse), now),
        Err(BookingRefusal::Clash { with })
    );
    let online = BookingAsk {
        mode: Attendance::Online,
        ..client(IfFull::Wait)
    };
    assert_eq!(
        decide_booking(&facts(), &online, now),
        Err(BookingRefusal::NotHeldThatWay)
    );
    let gone = BookingFacts {
        person: Standing::Gone,
        ..facts()
    };
    assert_eq!(
        decide_booking(&gone, &staff(IfFull::Refuse), now),
        Err(BookingRefusal::PersonNotActive)
    );
}

#[test]
fn cancelling_is_free_until_the_limit() {
    let policy = BookingPolicy::default();
    let cancel = |by, now| decide_cancel(BookingState::Booked, (start(), &policy), by, now);
    let free = Ok(Ended {
        event: BookingEvent::CancelledInTime,
        uses: Uses::GiveBack,
    });
    let late = Ok(Ended {
        event: BookingEvent::CancelledLate,
        uses: Uses::Keep,
    });
    assert_eq!(cancel(CancelledBy::Client, hours_before(12)), free);
    assert_eq!(cancel(CancelledBy::Client, hours_before(11)), late);
    assert_eq!(cancel(CancelledBy::Staff, hours_before(11)), late);
    assert_eq!(cancel(CancelledBy::StaffForgiving, start()), free);
    assert_eq!(
        cancel(CancelledBy::Client, start()),
        Err(CannotCancel::TooLate)
    );
    let kind = BookingPolicy {
        late_cancel: LateRule::GiveBack,
        ..policy
    };
    let state = BookingState::Booked;
    let ended = decide_cancel(
        state,
        (start(), &kind),
        CancelledBy::Client,
        hours_before(1),
    );
    assert_eq!(ended.map(|ended| ended.uses), Ok(Uses::GiveBack));
}

#[test]
fn only_what_is_booked_or_waited_for_can_be_cancelled() {
    let policy = BookingPolicy::default();
    for state in BookingState::ALL {
        let by = CancelledBy::Client;
        let ended = decide_cancel(state, (start(), &policy), by, hours_before(1));
        let event = ended.map(|ended| ended.event);
        let expected = match state {
            BookingState::Held | BookingState::Waitlisted | BookingState::Offered => {
                Ok(BookingEvent::GivenUp)
            }
            BookingState::Booked => Ok(BookingEvent::CancelledLate),
            BookingState::Cancelled
            | BookingState::LateCancelled
            | BookingState::Attended
            | BookingState::NoShow => Err(CannotCancel::NotBooked),
        };
        assert_eq!(event, expected, "{state:?}");
    }
}

#[test]
fn a_free_place_goes_to_the_first_in_line_but_never_as_a_surprise() {
    let policy = BookingPolicy::default();
    let free = |hours| free_place(&policy, start(), hours_before(hours));
    assert_eq!(free(24), FreePlace::Give);
    // Cancelling is no longer free, so they are asked.
    let until = hours_before(4);
    assert_eq!(free(5), FreePlace::Offer { until });
    let until = hours_before(2);
    let soon = free_place(&policy, start(), at(-130));
    assert_eq!(soon, FreePlace::Offer { until });
    assert_eq!(free(2), FreePlace::Leave);
    let asks = BookingPolicy {
        waitlist: WaitlistRule::AskThem,
        ..policy
    };
    let until = hours_before(23);
    assert_eq!(
        free_place(&asks, start(), hours_before(24)),
        FreePlace::Offer { until }
    );
    // Ten minutes before the limit they still get the whole hour.
    let until = at(-670);
    let near = at(-730);
    assert_eq!(free_place(&asks, start(), near), FreePlace::Offer { until });
    // No offer outlives booking, and none is too short to be seen.
    let closes = BookingPolicy {
        closes_minutes: 240,
        ..asks
    };
    let until = hours_before(4);
    assert_eq!(
        free_place(&closes, start(), at(-250)),
        FreePlace::Offer { until }
    );
    assert_eq!(free_place(&closes, start(), at(-244)), FreePlace::Leave);
    let off = BookingPolicy {
        waitlist: WaitlistRule::Off,
        ..policy
    };
    let left = free_place(&off, start(), hours_before(24));
    assert_eq!(left, FreePlace::Leave);
}

#[test]
fn a_day_after_the_end_the_outcome_is_final() {
    let ends_at = at(60);
    assert!(!is_final(ends_at, at(24 * 60)));
    assert!(is_final(ends_at, at(25 * 60)));
    let policy = BookingPolicy::default();
    let kept = missed(BookingState::Booked, &policy).unwrap();
    assert_eq!((kept.event, kept.uses), (BookingEvent::NotSeen, Uses::Keep));
    assert_eq!(missed(BookingState::Attended, &policy), None);
    let waited = missed(BookingState::Waitlisted, &policy).unwrap();
    assert_eq!(waited.event, BookingEvent::RanOut);
    let trusts = BookingPolicy {
        no_show: MissedRule::DoNotMark,
        ..policy
    };
    assert_eq!(missed(BookingState::Booked, &trusts), None);
}

#[test]
fn people_are_checked_in_on_the_day_and_after() {
    let mut session = facts().session;
    assert!(!can_check_in(&session, hours_before(13)));
    assert!(can_check_in(&session, hours_before(1)));
    session.state = SessionState::Finished;
    assert!(can_check_in(&session, at(48 * 60)));
    session.state = SessionState::Cancelled;
    assert!(!can_check_in(&session, start()));
}

#[test]
fn a_ten_minute_session_closes_at_its_end() {
    let time = OwnCheckInTime::of(start(), at(10));
    assert_eq!(time.opens_at, at(-30));
    assert_eq!(time.closes_at, at(10));
    assert!(time.is_now(at(-30)));
    assert!(!time.is_now(at(-31)));
    assert!(time.is_now(at(9)));
    assert!(!time.is_now(at(10)));
    assert!(!time.is_now(at(15)));
}

#[test]
fn an_hour_session_closes_a_quarter_later() {
    let time = OwnCheckInTime::of(start(), at(60));
    assert_eq!(time.opens_at, at(-30));
    assert_eq!(time.closes_at, at(15));
    assert!(time.is_now(at(-30)));
    assert!(!time.is_now(at(-31)));
    assert!(time.is_now(at(14)));
    assert!(!time.is_now(at(15)));
}

#[test]
fn a_policy_with_nothing_said_is_the_usual_one() {
    let policy: BookingPolicy = serde_json::from_str("{}").unwrap();
    assert_eq!(policy, BookingPolicy::default());
    assert_eq!(policy.wrong_field(), None);
    let never = BookingPolicy {
        opens_days: 0,
        ..policy
    };
    assert_eq!(never.wrong_field(), Some("opens_days"));
}

#[test]
fn never_more_people_than_places_unless_the_desk_says_so() {
    proptest!(|(places in 0_u32..5, taken in 0_u32..7, waiting in 0_u32..30, hours in 0_i64..2000,
                by_staff: bool, waits: bool)| {
        let mut facts = facts();
        facts.session.places.in_person = places;
        facts.taken.in_person = taken;
        facts.waiting = waiting;
        let if_full = if waits { IfFull::Wait } else { IfFull::Refuse };
        let ask = if by_staff { staff(if_full) } else { client(if_full) };
        let plan = decide_booking(&facts, &ask, hours_before(hours));
        let gets_place = matches!(
            plan,
            Ok(BookingPlan::Confirm { .. } | BookingPlan::HoldForPayment { .. })
        );
        prop_assert!(!gets_place || taken < places);
    });
}

#[test]
fn a_fee_has_an_amount_up_to_a_limit_and_counts_only_where_the_rule_is_one() {
    use policy::{FeeReason, LateRule, MissedRule};
    let fee = |cents: i64| BookingPolicy {
        late_cancel: LateRule::Fee,
        late_fee: Cents::new(cents).unwrap(),
        no_show_fee: Cents::new(700).unwrap(),
        ..BookingPolicy::default()
    };
    for (cents, wrong) in [
        (0, Some("late_fee")),
        (1, None),
        (50_000, None),
        (50_001, Some("late_fee")),
    ] {
        assert_eq!(fee(cents).wrong_field(), wrong, "{cents}");
    }
    let asked = fee(1_500);
    assert_eq!(asked.fee(FeeReason::LateCancel), Cents::new(1_500).ok());
    assert_eq!(asked.fee(FeeReason::NoShow), None);
    let both = BookingPolicy {
        no_show: MissedRule::Fee,
        ..asked
    };
    assert_eq!(both.fee(FeeReason::NoShow), Cents::new(700).ok());
}
