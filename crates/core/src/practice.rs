//! Practice: while the studio still follows another system, our rules answer the same questions as
//! that system did, and both answers are kept side by side. So a studio sees what would have gone
//! differently here before anything depends on it.

use std::collections::BTreeMap;

use jiff::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::booking::{BookingEvent, BookingState};
use crate::booking::{BookingPlan, BookingRefusal, CannotCancel, Ended, PayWith};
use crate::id::{Id, Pass};
use crate::membership::{Days, Rhythm};
use crate::money::Cents;
use crate::product::BillingInterval;

/// What the rules were asked.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PracticeQuestion {
    /// Someone booked.
    Booking,
    /// Someone cancelled.
    Cancel,
    /// A membership came to its next bill.
    Bill,
}

/// The pass that paid. Its id changes with each reading, so it is known by what stays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PaidWith {
    /// By language.
    pub name: BTreeMap<String, String>,
    #[schemars(with = "Option<String>")]
    pub last_day: Option<Date>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WhyNot {
    NotOpenYet,
    Closed,
    Full,
    BookedElsewhere,
    NoPass,
    NotHeldThatWay,
    /// The class was called off, or the client is archived.
    Gone,
}

/// What one of the two did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PracticeAnswer {
    /// `None`: with nothing that we know of. It was paid in another way, or nobody said how.
    Booked {
        paid_with: Option<PaidWith>,
    },
    Waits,
    Refused {
        why: WhyNot,
    },
    CancelledInTime,
    CancelledLate,
    CannotCancel,
    NextBill {
        #[schemars(with = "String")]
        on: Date,
        amount: Cents,
    },
}

/// Whether a person has to look at it.
pub fn differs(theirs: &PracticeAnswer, ours: &PracticeAnswer) -> bool {
    match (theirs, ours) {
        // Nobody said what paid there, so there is nothing to compare.
        (PracticeAnswer::Booked { paid_with: None }, PracticeAnswer::Booked { .. }) => false,
        _ => theirs != ours,
    }
}

/// Our answer to a booking. `named` knows the passes by their ids.
pub fn of_booking(
    plan: Result<BookingPlan, BookingRefusal>,
    named: impl Fn(&Id<Pass>) -> Option<PaidWith>,
) -> PracticeAnswer {
    let plan = match plan {
        Ok(plan) => plan,
        Err(refusal) => {
            return PracticeAnswer::Refused {
                why: why_not(&refusal),
            };
        }
    };
    match plan {
        BookingPlan::Confirm {
            pay: PayWith::Pass(used),
        } => PracticeAnswer::Booked {
            paid_with: named(&used.pass),
        },
        BookingPlan::JoinWaitlist | BookingPlan::Already(BookingState::Waitlisted) => {
            PracticeAnswer::Waits
        }
        BookingPlan::Confirm {
            pay: PayWith::AtDesk,
        }
        | BookingPlan::HoldForPayment { .. }
        | BookingPlan::Already(_) => PracticeAnswer::Booked { paid_with: None },
    }
}

fn why_not(refusal: &BookingRefusal) -> WhyNot {
    match refusal {
        BookingRefusal::NotOpenYet { .. } => WhyNot::NotOpenYet,
        BookingRefusal::Closed => WhyNot::Closed,
        BookingRefusal::Full { .. } => WhyNot::Full,
        BookingRefusal::Clash { .. } => WhyNot::BookedElsewhere,
        BookingRefusal::NoUsablePass(_) => WhyNot::NoPass,
        BookingRefusal::NotHeldThatWay => WhyNot::NotHeldThatWay,
        BookingRefusal::SessionCancelled | BookingRefusal::PersonNotActive => WhyNot::Gone,
    }
}

/// Our answer to a cancellation.
pub fn of_cancel(ended: Result<Ended, CannotCancel>) -> PracticeAnswer {
    match ended {
        Ok(ended) if ended.event == BookingEvent::CancelledLate => PracticeAnswer::CancelledLate,
        Ok(_) => PracticeAnswer::CancelledInTime,
        Err(_) => PracticeAnswer::CannotCancel,
    }
}

/// When we would have billed next, once the bill of one day went out: the one of our billing days
/// that is nearest to the day they came to.
pub fn next_bill(every: BillingInterval, billed: Date, theirs: Date) -> Date {
    // Whoever is billed on the last day of a short month may be billed later in a longer one.
    let is_last = billed == billed.last_of_month() && theirs.day() > billed.day();
    let rhythm = Rhythm::from_day(every, if is_last { theirs } else { billed });
    let mut before = rhythm.period(billed).until;
    while before < theirs {
        let next = rhythm.period(before).until;
        if next <= before {
            break;
        }
        if next > theirs {
            let is_nearer = days(theirs, next) < days(before, theirs);
            return if is_nearer { next } else { before };
        }
        before = next;
    }
    before
}

fn days(from: Date, until: Date) -> u32 {
    Days { from, until }.count()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::booking::{CanWait, Uses};
    use crate::pass::{PassUse, UsesLeft, Window};

    fn paid(name: &str) -> PaidWith {
        PaidWith {
            name: BTreeMap::from([("en".to_owned(), name.to_owned())]),
            last_day: None,
        }
    }

    #[test]
    fn what_nobody_said_is_no_difference() {
        let with = |paid_with| PracticeAnswer::Booked { paid_with };
        assert!(!differs(&with(None), &with(Some(paid("Ten")))));
        assert!(differs(&with(Some(paid("Ten"))), &with(None)));
        assert!(differs(&with(Some(paid("Ten"))), &with(Some(paid("Five")))));
        assert!(differs(&with(None), &PracticeAnswer::Waits));
        assert!(!differs(
            &PracticeAnswer::CancelledLate,
            &PracticeAnswer::CancelledLate
        ));
    }

    #[test]
    fn a_plan_is_told_as_what_the_client_gets() {
        let of = |plan| of_booking(plan, |_| Some(paid("Ten")));
        let used = PassUse {
            pass: Id::example(1),
            uses: std::num::NonZeroU16::MIN,
            value: Cents::ZERO,
            left: UsesLeft::Count(6),
            window: Window::Fixed {
                from: date(2027, 1, 1),
                until: None,
            },
        };
        let pay = PayWith::Pass(used);
        let paid_with = Some(paid("Ten"));
        assert_eq!(
            of(Ok(BookingPlan::Confirm { pay })),
            PracticeAnswer::Booked { paid_with }
        );
        let pay = PayWith::AtDesk;
        let unpaid = PracticeAnswer::Booked { paid_with: None };
        assert_eq!(of(Ok(BookingPlan::Confirm { pay })), unpaid);
        assert_eq!(of(Ok(BookingPlan::JoinWaitlist)), PracticeAnswer::Waits);
        let full = BookingRefusal::Full {
            can_wait: CanWait::No,
        };
        assert_eq!(of(Err(full)), PracticeAnswer::Refused { why: WhyNot::Full });
    }

    #[test]
    fn a_late_cancel_is_late_on_both_sides() {
        let ended = |event| {
            of_cancel(Ok(Ended {
                event,
                uses: Uses::GiveBack,
            }))
        };
        assert_eq!(
            ended(BookingEvent::CancelledLate),
            PracticeAnswer::CancelledLate
        );
        assert_eq!(
            ended(BookingEvent::GivenUp),
            PracticeAnswer::CancelledInTime
        );
        assert_eq!(
            of_cancel(Err(CannotCancel::TooLate)),
            PracticeAnswer::CannotCancel
        );
    }

    #[test]
    fn the_next_bill_is_on_one_of_our_days() {
        let every = BillingInterval::Months(std::num::NonZeroU8::MIN);
        let next = |billed, theirs| next_bill(every, billed, theirs);
        assert_eq!(
            next(date(2027, 1, 31), date(2027, 2, 28)),
            date(2027, 2, 28)
        );
        assert_eq!(
            next(date(2027, 2, 28), date(2027, 3, 31)),
            date(2027, 3, 31)
        );
        assert_eq!(
            next(date(2027, 2, 28), date(2027, 3, 28)),
            date(2027, 3, 28)
        );
        assert_eq!(
            next(date(2027, 1, 20), date(2027, 2, 21)),
            date(2027, 2, 20)
        );
        assert_eq!(
            next(date(2027, 1, 20), date(2027, 2, 10)),
            date(2027, 2, 20)
        );
        assert_eq!(
            next(date(2027, 1, 20), date(2027, 3, 19)),
            date(2027, 3, 20)
        );
    }
}
