//! How a payment and a refund move on. What the provider shows is the truth: a lost answer is
//! settled by reading, and hearing the same news twice changes nothing.

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::money::{AmountError, Cents};
use crate::order::NotAllowed;
use crate::sign_in::after;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaymentState {
    Starting,
    /// The person must fill in or confirm something.
    NeedsClient,
    Processing,
    Cancelling,
    Succeeded,
    Failed,
    Cancelled,
    /// An answer was lost, so it may have taken money.
    Uncertain,
}

/// What the provider says about a payment now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    NeedsClient,
    Processing,
    Succeeded,
    /// Closed, and no money can come from it any more.
    Closed(Closed),
    /// The provider has never heard of it. Only a look-up after [`settle`] says so may tell this:
    /// right after a lost request, it may still be on its way.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// The person or we gave it up.
    GivenUp,
    /// The card was declined.
    Declined,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaymentEvent {
    Shows(Shown),
    AnswerLost,
    CancelAsked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaymentStep {
    To(PaymentState),
    /// Known already.
    Same,
    /// We had closed it, and it took money all the same. It goes back, because the order is over.
    LateMoney,
}

impl PaymentState {
    /// While one payment of an order is open, no other may start.
    pub fn is_open(self) -> bool {
        match self {
            Self::Starting
            | Self::NeedsClient
            | Self::Processing
            | Self::Cancelling
            | Self::Uncertain => true,
            Self::Succeeded | Self::Failed | Self::Cancelled => false,
        }
    }

    pub fn next(self, event: PaymentEvent) -> Result<PaymentStep, NotAllowed> {
        match event {
            PaymentEvent::Shows(shown) => self.shown(shown),
            PaymentEvent::AnswerLost => match self {
                Self::Starting => Ok(PaymentStep::To(Self::Uncertain)),
                // It stays what it was. The next look tells.
                Self::NeedsClient | Self::Processing | Self::Cancelling | Self::Uncertain => {
                    Ok(PaymentStep::Same)
                }
                Self::Succeeded | Self::Failed | Self::Cancelled => Err(NotAllowed),
            },
            PaymentEvent::CancelAsked => match self {
                Self::Starting | Self::NeedsClient => Ok(PaymentStep::To(Self::Cancelling)),
                Self::Cancelling => Ok(PaymentStep::Same),
                Self::Processing
                | Self::Uncertain
                | Self::Succeeded
                | Self::Failed
                | Self::Cancelled => Err(NotAllowed),
            },
        }
    }

    fn shown(self, shown: Shown) -> Result<PaymentStep, NotAllowed> {
        let to = match (self, shown) {
            (Self::Failed | Self::Cancelled, Shown::Succeeded | Shown::Processing) => {
                return Ok(PaymentStep::LateMoney);
            }
            // Old news, or an earlier state that arrives late. The money is what counts.
            (Self::Succeeded | Self::Failed | Self::Cancelled, _)
            | (Self::Cancelling, Shown::NeedsClient) => return Ok(PaymentStep::Same),
            (_, Shown::NeedsClient) => Self::NeedsClient,
            (_, Shown::Processing) => Self::Processing,
            (_, Shown::Succeeded) => Self::Succeeded,
            (_, Shown::Closed(Closed::GivenUp)) => Self::Cancelled,
            (_, Shown::Closed(Closed::Declined))
            | (Self::Starting | Self::Uncertain | Self::Cancelling, Shown::Unknown) => Self::Failed,
            // It was there before, so this answer is wrong.
            (Self::NeedsClient | Self::Processing, Shown::Unknown) => return Err(NotAllowed),
        };
        Ok(if to == self {
            PaymentStep::Same
        } else {
            PaymentStep::To(to)
        })
    }
}

/// How long a lost request is sent again with the same key. A provider remembers a key for at least
/// a day, and also repeats its own failures under it. So after two hours, more than the longest
/// delay of its lists, we look the payment up instead and never send it again.
const SENT_AGAIN_FOR: SignedDuration = SignedDuration::from_hours(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settle {
    SendAgain,
    LookUp,
}

/// How to find out what became of a request whose answer was lost.
pub fn settle(first_sent: Timestamp, now: Timestamp) -> Settle {
    if now < after(first_sent, SENT_AGAIN_FOR) {
        Settle::SendAgain
    } else {
        Settle::LookUp
    }
}

/// What to ask the provider about a payment that is not over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// Nobody knows its number yet. The same request again gives it.
    Start,
    /// The same, but the provider may have forgotten the request.
    Find,
    Look,
    /// Nobody will pay it any more, so its form must stop taking money.
    Cancel,
}

/// `is_wanted` is false once the time to pay is over, or the person left.
pub fn next_move(state: PaymentState, is_known: bool, is_wanted: bool, times: Times) -> Move {
    let is_waiting = matches!(state, PaymentState::NeedsClient | PaymentState::Cancelling);
    match (is_known, settle(times.first_sent, times.now)) {
        (true, _) if is_waiting && !is_wanted => Move::Cancel,
        (true, _) => Move::Look,
        (false, Settle::SendAgain) => Move::Start,
        (false, Settle::LookUp) => Move::Find,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Times {
    pub first_sent: Timestamp,
    pub now: Timestamp,
}

/// When to ask again, after having asked `asked` times. Soon while we do not know what became of a
/// request, and later while it is the turn of the person or of a bank. Then twice as long each
/// time, up to an hour.
pub fn ask_again(state: PaymentState, asked: u32, now: Timestamp) -> Option<Timestamp> {
    if !state.is_open() {
        return None;
    }
    let first: i64 = match state {
        PaymentState::NeedsClient | PaymentState::Processing => 120,
        PaymentState::Starting
        | PaymentState::Cancelling
        | PaymentState::Uncertain
        | PaymentState::Succeeded
        | PaymentState::Failed
        | PaymentState::Cancelled => 10,
    };
    Some(later(first, asked, now))
}

fn later(first: i64, asked: u32, now: Timestamp) -> Timestamp {
    let times = 1_i64.checked_shl(asked.min(9)).unwrap_or(1);
    let wait = first.saturating_mul(times).min(3_600);
    after(now, SignedDuration::from_secs(wait))
}

/// Why no money came.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaymentFailure {
    /// It may work another day.
    Declined,
    /// The bank will never take this saved card again, such as one that was stolen.
    DeclinedForGood,
    /// The bank wants the person to confirm it, and they were not there.
    NeedsPerson,
    /// The provider did not take the request, or it never arrived.
    NotTaken,
    /// The person left, or the time was over.
    GivenUp,
    /// It was paid, but what it was for could not be given any more. So the money goes back.
    SentBack,
    /// The card reader on the counter is off, or has no network.
    ReaderOff,
    /// The card reader is at work for something else.
    ReaderBusy,
    /// We could not ask about a card at a reader any more. Whether it was taken shows only at the
    /// provider.
    NotKnown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RefundState {
    Starting,
    Processing,
    Succeeded,
    Failed,
    Uncertain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefundEvent {
    AnswerLost,
    Processing,
    Succeeded,
    Failed,
}

impl RefundState {
    /// `Ok` with the same state when it is known already. A bank can still send a refund back
    /// after it succeeded, so that is the one final state that can change.
    pub fn next(self, event: RefundEvent) -> Result<Self, NotAllowed> {
        match (self, event) {
            (Self::Starting | Self::Uncertain, RefundEvent::AnswerLost) => Ok(Self::Uncertain),
            (Self::Processing, RefundEvent::AnswerLost)
            | (Self::Succeeded, RefundEvent::Processing)
            | (Self::Failed, RefundEvent::Failed) => Ok(self),
            (Self::Starting | Self::Uncertain | Self::Processing, RefundEvent::Processing) => {
                Ok(Self::Processing)
            }
            (Self::Failed, _) | (Self::Succeeded, RefundEvent::AnswerLost) => Err(NotAllowed),
            (_, RefundEvent::Succeeded) => Ok(Self::Succeeded),
            (_, RefundEvent::Failed) => Ok(Self::Failed),
        }
    }

    /// When to ask again, in the same way as for a payment. A bank may take days.
    pub fn ask_again(self, asked: u32, now: Timestamp) -> Option<Timestamp> {
        match self {
            Self::Starting | Self::Uncertain => Some(later(10, asked, now)),
            Self::Processing => Some(later(120, asked, now)),
            Self::Succeeded | Self::Failed => None,
        }
    }

    /// Whether its amount counts against what can still be paid back.
    fn counts(self) -> bool {
        self != Self::Failed
    }
}

/// How much of a payment can still be paid back. A refund that is on its way counts as done.
pub fn refundable(
    paid: Cents,
    state: PaymentState,
    refunds: &[(RefundState, Cents)],
) -> Result<Cents, AmountError> {
    if state != PaymentState::Succeeded {
        return Ok(Cents::ZERO);
    }
    let gone = refunds.iter().filter(|(state, _)| state.counts());
    paid.minus(Cents::sum(gone.map(|(_, amount)| *amount))?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use PaymentState::{
        Cancelled, Cancelling, Failed, NeedsClient, Processing, Starting, Succeeded, Uncertain,
    };

    const ALL: [PaymentState; 8] = [
        Starting,
        NeedsClient,
        Processing,
        Cancelling,
        Uncertain,
        Succeeded,
        Failed,
        Cancelled,
    ];

    /// A letter for each step, in the order of `ALL`.
    fn row(event: PaymentEvent) -> String {
        let letter = |state: PaymentState| match state.next(event) {
            Ok(PaymentStep::To(Starting)) => 'S',
            Ok(PaymentStep::To(NeedsClient)) => 'n',
            Ok(PaymentStep::To(Processing)) => 'p',
            Ok(PaymentStep::To(Cancelling)) => 'c',
            Ok(PaymentStep::To(Uncertain)) => 'u',
            Ok(PaymentStep::To(Succeeded)) => '$',
            Ok(PaymentStep::To(Failed)) => 'f',
            Ok(PaymentStep::To(Cancelled)) => 'x',
            Ok(PaymentStep::Same) => '=',
            Ok(PaymentStep::LateMoney) => '!',
            Err(NotAllowed) => '.',
        };
        ALL.into_iter().map(letter).collect()
    }

    #[test]
    fn every_state_meets_every_event() {
        let shows = PaymentEvent::Shows;
        for (event, expected) in [
            //                                              SnpcU$fx
            (shows(Shown::NeedsClient), "n=n=n==="),
            (shows(Shown::Processing), "pp=pp=!!"),
            (shows(Shown::Succeeded), "$$$$$=!!"),
            (shows(Shown::Closed(Closed::GivenUp)), "xxxxx==="),
            (shows(Shown::Closed(Closed::Declined)), "fffff==="),
            (shows(Shown::Unknown), "f..ff==="),
            (PaymentEvent::AnswerLost, "u====..."),
            (PaymentEvent::CancelAsked, "cc.=...."),
        ] {
            assert_eq!(row(event), expected, "{event:?}");
        }
    }

    #[test]
    fn a_payment_that_may_still_take_money_blocks_the_next() {
        let open = ALL.into_iter().filter(|state| state.is_open()).count();
        assert_eq!(open, 5);
        assert!(!Failed.is_open());
    }

    #[test]
    fn a_lost_request_is_repeated_only_for_a_while() {
        let sent = Timestamp::UNIX_EPOCH;
        let at = |hours| settle(sent, after(sent, SignedDuration::from_hours(hours)));
        assert_eq!(at(1), Settle::SendAgain);
        assert_eq!(at(2), Settle::LookUp);
    }

    #[test]
    fn a_refund_meets_every_event() {
        use RefundState as R;
        let row = |event| {
            [
                R::Starting,
                R::Processing,
                R::Uncertain,
                R::Succeeded,
                R::Failed,
            ]
            .map(|state| state.next(event).ok())
        };
        let (go, yes, no, lost) = (
            Some(R::Processing),
            Some(R::Succeeded),
            Some(R::Failed),
            Some(R::Uncertain),
        );
        assert_eq!(row(RefundEvent::AnswerLost), [lost, go, lost, None, None]);
        assert_eq!(row(RefundEvent::Processing), [go, go, go, yes, None]);
        assert_eq!(row(RefundEvent::Succeeded), [yes, yes, yes, yes, None]);
        assert_eq!(row(RefundEvent::Failed), [no, no, no, no, no]);
    }

    #[test]
    fn refunds_on_their_way_count_and_failed_ones_do_not() {
        let cents = |amount| Cents::new(amount).unwrap();
        let refunds = [
            (RefundState::Uncertain, cents(300)),
            (RefundState::Failed, cents(1_000)),
            (RefundState::Succeeded, cents(200)),
        ];
        let left = |state| refundable(cents(1_000), state, &refunds);
        assert_eq!(left(Succeeded), Ok(cents(500)));
        assert_eq!(left(Processing), Ok(Cents::ZERO));
    }

    #[test]
    fn a_payment_is_started_found_or_cancelled_by_what_we_know() {
        let first_sent: Timestamp = "2027-01-05T15:00:00Z".parse().unwrap();
        let at = |hours: i64| Times {
            first_sent,
            now: after(first_sent, SignedDuration::from_hours(hours)),
        };
        for (state, is_known, is_wanted, hours, expected) in [
            (Starting, false, true, 0, Move::Start),
            (Cancelling, false, false, 1, Move::Start),
            (Uncertain, false, true, 2, Move::Find),
            (NeedsClient, true, true, 9, Move::Look),
            (NeedsClient, true, false, 0, Move::Cancel),
            (Cancelling, true, false, 0, Move::Cancel),
            // The bank is at work, so it can only be waited for.
            (Processing, true, false, 9, Move::Look),
            (Failed, true, false, 9, Move::Look),
        ] {
            let found = next_move(state, is_known, is_wanted, at(hours));
            assert_eq!(found, expected, "{state:?}");
        }
    }

    #[test]
    fn an_open_payment_is_asked_about_less_and_less_often() {
        let now = Timestamp::UNIX_EPOCH;
        let wait = |state, asked| ask_again(state, asked, now).map(Timestamp::as_second);
        let waits: Vec<_> = (0..4).map(|asked| wait(Uncertain, asked)).collect();
        assert_eq!(waits, [Some(10), Some(20), Some(40), Some(80)]);
        assert_eq!(wait(NeedsClient, 0), Some(120));
        assert_eq!(wait(Processing, u32::MAX), Some(3_600));
        assert!(
            [Succeeded, Failed, Cancelled]
                .iter()
                .all(|state| wait(*state, 0).is_none())
        );
    }
}
