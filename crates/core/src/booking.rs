//! Bookings: who can have a place, how a booking moves on, and what becomes of the pass it uses.

use std::num::NonZeroU16;

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{Id, Session};
use crate::pass::{PassFacts, PassUse, Unusable, Wish, choose};
use crate::product::SessionToCover;
use crate::schedule::SessionState;

pub mod policy;

use policy::{BookingPolicy, LateRule, MissedRule, WaitlistRule, WithoutPass};

/// How long a place is kept for someone who is paying.
pub const HOLD: SignedDuration = SignedDuration::from_mins(10);
/// How long after the end staff can still set right who came. Then the outcome is final, and what
/// was paid for it is earned.
pub const TO_SET_RIGHT: SignedDuration = SignedDuration::from_hours(24);
/// An offer that ends sooner is not worth making: nobody would see it in time.
const SHORTEST_OFFER: SignedDuration = SignedDuration::from_mins(5);
/// How long before the start people can be checked in.
const EARLY: SignedDuration = SignedDuration::from_hours(12);
/// The same by themselves, and how long after the start. Shorter, because nobody looks: whoever kept
/// the address of the page could use it from home.
const OWN_EARLY: SignedDuration = SignedDuration::from_mins(30);
const OWN_LATE: SignedDuration = SignedDuration::from_mins(15);

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum BookingState {
    /// A place is kept for a few minutes, until it is paid.
    Held,
    Waitlisted,
    /// A place became free, and this person can take it for a while.
    Offered,
    Booked,
    Cancelled,
    /// Cancelled after the studio's limit.
    LateCancelled,
    Attended,
    NoShow,
}

/// What can happen to a booking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookingEvent {
    PaidFor,
    /// A place became free for the first in line.
    PlaceGiven,
    PlaceOffered,
    /// The person takes the place that was offered.
    Accepted,
    /// The same, but it has to be paid first.
    AcceptedToPay,
    /// The person no longer wants what they do not have yet.
    GivenUp,
    /// The hold or the offer is over, or the wait was in vain.
    RanOut,
    CancelledInTime,
    CancelledLate,
    CheckedIn,
    CheckInUndone,
    NotSeen,
    /// Staff let a late cancel or a no-show pass.
    Forgiven,
    /// The studio cancels the session.
    SessionCancelled,
}

/// That cannot happen to a booking in this state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAllowed;

impl BookingState {
    pub const ALL: [Self; 8] = [
        Self::Held,
        Self::Waitlisted,
        Self::Offered,
        Self::Booked,
        Self::Cancelled,
        Self::LateCancelled,
        Self::Attended,
        Self::NoShow,
    ];

    pub fn next(self, event: BookingEvent) -> Result<Self, NotAllowed> {
        use BookingEvent as E;
        match (self, event) {
            (Self::Held, E::PaidFor)
            | (Self::Waitlisted, E::PlaceGiven | E::Accepted)
            | (Self::Offered, E::Accepted)
            | (Self::Attended, E::CheckInUndone) => Ok(Self::Booked),
            (Self::Waitlisted, E::PlaceOffered) => Ok(Self::Offered),
            (Self::Waitlisted | Self::Offered, E::AcceptedToPay) => Ok(Self::Held),
            (Self::Held | Self::Waitlisted | Self::Offered, E::GivenUp | E::RanOut)
            | (Self::Booked, E::CancelledInTime)
            | (Self::LateCancelled | Self::NoShow, E::Forgiven)
            | (
                Self::Held
                | Self::Waitlisted
                | Self::Offered
                | Self::Booked
                | Self::Attended
                | Self::NoShow,
                E::SessionCancelled,
            ) => Ok(Self::Cancelled),
            (Self::Booked, E::CancelledLate) => Ok(Self::LateCancelled),
            (Self::Booked | Self::NoShow, E::CheckedIn) => Ok(Self::Attended),
            (Self::Booked, E::NotSeen) => Ok(Self::NoShow),
            _ => Err(NotAllowed),
        }
    }

    /// It takes a place, or waits for one. A person has at most one such booking for a session.
    pub fn is_live(self) -> bool {
        match self {
            Self::Held
            | Self::Waitlisted
            | Self::Offered
            | Self::Booked
            | Self::Attended
            | Self::NoShow => true,
            Self::Cancelled | Self::LateCancelled => false,
        }
    }

    /// It ends by itself at a time.
    pub fn runs_out(self) -> bool {
        matches!(self, Self::Held | Self::Offered)
    }
}

/// How someone takes part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Attendance {
    InPerson,
    Online,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Places {
    pub in_person: u32,
    pub online: u32,
}

impl BookingFacts {
    /// Whether nobody more can take part in this way.
    pub fn is_full(&self, mode: Attendance) -> bool {
        self.session.places.minus(self.taken).of(mode) == 0
    }
}

impl Places {
    pub fn of(self, mode: Attendance) -> u32 {
        match mode {
            Attendance::InPerson => self.in_person,
            Attendance::Online => self.online,
        }
    }

    #[must_use]
    pub fn minus(self, taken: Self) -> Self {
        Self {
            in_person: self.in_person.saturating_sub(taken.in_person),
            online: self.online.saturating_sub(taken.online),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionFacts {
    pub state: SessionState,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    pub places: Places,
    /// What a pass must cover.
    pub cover: SessionToCover,
    /// Uses of a pass that a booking takes.
    pub uses: NonZeroU16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Active,
    /// Archived, or no longer there.
    Gone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookingFacts {
    pub session: SessionFacts,
    /// By others: booked, checked in, or kept and not run out yet.
    pub taken: Places,
    pub waiting: u32,
    pub person: Standing,
    /// Another session of this person at the same time.
    pub clash: Option<Id<Session>>,
    pub policy: BookingPolicy,
    pub passes: Vec<PassFacts>,
    /// The live booking of this person for the session. One that ran out is not live.
    pub current: Option<BookingState>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskedBy {
    /// The person, or who looks after them.
    Client,
    Staff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IfFull {
    Refuse,
    Wait,
    /// One more than there are places. Staff only.
    AddPlace,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PayWish {
    /// Without one the studio's rules decide.
    Pass(Wish),
    /// With the best pass, or else at the front desk. Only staff begin with this.
    PassOrDesk,
    /// Later, at the front desk. Only staff begin with this.
    AtDesk,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookingAsk {
    pub by: AskedBy,
    pub mode: Attendance,
    pub pay: PayWish,
    pub if_full: IfFull,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PayWith {
    Pass(PassUse),
    AtDesk,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BookingPlan {
    Confirm {
        pay: PayWith,
    },
    HoldForPayment {
        until: Timestamp,
    },
    JoinWaitlist,
    /// Asking twice is the same as asking once.
    Already(BookingState),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BookingRefusal {
    NotOpenYet {
        opens_at: Timestamp,
    },
    /// Too late, or over.
    Closed,
    SessionCancelled,
    Full {
        can_wait: CanWait,
    },
    /// Nobody can take part that way.
    NotHeldThatWay,
    NoUsablePass(Vec<Unusable>),
    Clash {
        with: Id<Session>,
    },
    PersonNotActive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanWait {
    Yes,
    No,
}

/// Also answers "can I book this, and with what?", so a screen and the booking never disagree.
pub fn decide_booking(
    facts: &BookingFacts,
    ask: &BookingAsk,
    now: Timestamp,
) -> Result<BookingPlan, BookingRefusal> {
    match facts.current {
        Some(BookingState::Waitlisted | BookingState::Offered) | None => {}
        Some(BookingState::Held) => return pay_for_kept(facts, ask, now),
        Some(state) => return Ok(BookingPlan::Already(state)),
    }
    check_open(facts, ask.by, now)?;
    if facts.person == Standing::Gone {
        return Err(BookingRefusal::PersonNotActive);
    }
    if let Some(with) = facts.clash.clone() {
        return Err(BookingRefusal::Clash { with });
    }
    if facts.session.places.of(ask.mode) == 0 {
        return Err(BookingRefusal::NotHeldThatWay);
    }
    let plan = pay(facts, ask, now)?;
    if has_place(facts, ask) {
        return Ok(plan);
    }
    let can_wait = can_wait(facts, now);
    match (facts.current, ask.if_full, can_wait) {
        (Some(state), IfFull::Wait, _) => Ok(BookingPlan::Already(state)),
        (_, IfFull::Wait, CanWait::Yes) => Ok(BookingPlan::JoinWaitlist),
        (_, IfFull::Wait | IfFull::Refuse | IfFull::AddPlace, _) => {
            Err(BookingRefusal::Full { can_wait })
        }
    }
}

/// The place is theirs already, so all that counts is whether something pays for it now.
fn pay_for_kept(
    facts: &BookingFacts,
    ask: &BookingAsk,
    now: Timestamp,
) -> Result<BookingPlan, BookingRefusal> {
    let still = BookingPlan::Already(BookingState::Held);
    if facts.session.state != SessionState::Open {
        return Ok(still);
    }
    match (pay(facts, ask, now), &ask.pay) {
        (Ok(plan @ BookingPlan::Confirm { .. }), _) => Ok(plan),
        (Err(why), PayWish::Pass(Wish::This(_))) => Err(why),
        (Ok(_) | Err(_), _) => Ok(still),
    }
}

fn check_open(facts: &BookingFacts, by: AskedBy, now: Timestamp) -> Result<(), BookingRefusal> {
    let session = &facts.session;
    match session.state {
        SessionState::Open => {}
        SessionState::Cancelled => return Err(BookingRefusal::SessionCancelled),
        SessionState::Draft | SessionState::Finished => return Err(BookingRefusal::Closed),
    }
    let (opens_at, closes_at) = match by {
        AskedBy::Client => (
            facts.policy.opens_at(session.starts_at),
            facts.policy.closes_at(session.starts_at),
        ),
        // The desk also books whoever walks in a little late.
        AskedBy::Staff => (Timestamp::MIN, session.ends_at),
    };
    if now < opens_at {
        return Err(BookingRefusal::NotOpenYet { opens_at });
    }
    if now >= closes_at {
        return Err(BookingRefusal::Closed);
    }
    Ok(())
}

fn has_place(facts: &BookingFacts, ask: &BookingAsk) -> bool {
    !facts.is_full(ask.mode) || (ask.by, ask.if_full) == (AskedBy::Staff, IfFull::AddPlace)
}

fn can_wait(facts: &BookingFacts, now: Timestamp) -> CanWait {
    // A line that can no longer move is not worth waiting in.
    let moves = free_place(&facts.policy, facts.session.starts_at, now) != FreePlace::Leave;
    let has_room = facts.waiting < u32::from(facts.policy.waitlist_most);
    if moves && has_room {
        CanWait::Yes
    } else {
        CanWait::No
    }
}

fn pay(
    facts: &BookingFacts,
    ask: &BookingAsk,
    now: Timestamp,
) -> Result<BookingPlan, BookingRefusal> {
    let session = &facts.session;
    let at_desk = BookingPlan::Confirm {
        pay: PayWith::AtDesk,
    };
    // Whoever names a pass wants that one, and hears why not.
    let (wish, instead) = match &ask.pay {
        PayWish::AtDesk => return Ok(at_desk),
        PayWish::PassOrDesk => (&Wish::Best, WithoutPass::AtDesk),
        PayWish::Pass(Wish::Best) => (&Wish::Best, facts.policy.without_pass),
        PayWish::Pass(wish @ Wish::This(_)) => (wish, WithoutPass::Refuse),
    };
    let problems = match choose(&facts.passes, &session.cover, session.uses, wish) {
        Ok(used) => {
            return Ok(BookingPlan::Confirm {
                pay: PayWith::Pass(used),
            });
        }
        Err(problems) => problems,
    };
    match instead {
        WithoutPass::Refuse => Err(BookingRefusal::NoUsablePass(problems)),
        WithoutPass::AtDesk => Ok(at_desk),
        WithoutPass::PayOnline => Ok(BookingPlan::HoldForPayment {
            until: later(now, HOLD),
        }),
    }
}

fn later(at: Timestamp, by: SignedDuration) -> Timestamp {
    at.checked_add(by).unwrap_or(Timestamp::MAX)
}

fn earlier(at: Timestamp, by: SignedDuration) -> Timestamp {
    at.checked_sub(by).unwrap_or(Timestamp::MIN)
}

/// What becomes of the uses a booking took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Uses {
    GiveBack,
    Keep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ended {
    pub event: BookingEvent,
    pub uses: Uses,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancelledBy {
    Client,
    /// By the same rules as for the client.
    Staff,
    /// As if it were in time.
    StaffForgiving,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CannotCancel {
    /// The session began, so only staff can.
    TooLate,
    NotBooked,
}

/// What cancelling would do. The screen says it before the person decides.
pub fn decide_cancel(
    state: BookingState,
    (starts_at, policy): (Timestamp, &BookingPolicy),
    by: CancelledBy,
    now: Timestamp,
) -> Result<Ended, CannotCancel> {
    match state {
        BookingState::Held | BookingState::Waitlisted | BookingState::Offered => {
            return Ok(Ended {
                event: BookingEvent::GivenUp,
                uses: Uses::GiveBack,
            });
        }
        BookingState::Booked => {}
        BookingState::Cancelled
        | BookingState::LateCancelled
        | BookingState::Attended
        | BookingState::NoShow => return Err(CannotCancel::NotBooked),
    }
    if by == CancelledBy::Client && now >= starts_at {
        return Err(CannotCancel::TooLate);
    }
    let in_time = by == CancelledBy::StaffForgiving || now <= policy.cancel_until(starts_at);
    Ok(if in_time {
        Ended {
            event: BookingEvent::CancelledInTime,
            uses: Uses::GiveBack,
        }
    } else {
        Ended {
            event: BookingEvent::CancelledLate,
            uses: match policy.late_cancel {
                // Whoever pays the fee gets the visit back. That depends on the pass.
                LateRule::KeepUse | LateRule::Fee => Uses::Keep,
                LateRule::GiveBack => Uses::GiveBack,
            },
        }
    })
}

/// What to do with a place that became free, for the first in line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreePlace {
    Give,
    Offer {
        until: Timestamp,
    },
    /// So close to the start that nobody is moved. Whoever comes first can book it.
    Leave,
}

/// When every offer is over. Nobody can take a place after booking closes, and in the last minutes
/// nobody has to look.
pub fn last_offer(policy: &BookingPolicy, starts_at: Timestamp) -> Timestamp {
    let quiet_from = earlier(starts_at, minutes(policy.quiet_minutes));
    quiet_from.min(policy.closes_at(starts_at))
}

pub fn free_place(policy: &BookingPolicy, starts_at: Timestamp, now: Timestamp) -> FreePlace {
    let last = last_offer(policy, starts_at);
    if policy.waitlist == WaitlistRule::Off || now >= last {
        return FreePlace::Leave;
    }
    // Past the limit a place cannot be given back for free, so nobody gets one without a yes.
    if policy.waitlist == WaitlistRule::BookThem && now < policy.cancel_until(starts_at) {
        return FreePlace::Give;
    }
    if later(now, SHORTEST_OFFER) > last {
        return FreePlace::Leave;
    }
    let until = later(now, minutes(policy.offer_minutes)).min(last);
    FreePlace::Offer { until }
}

fn minutes(number: u32) -> SignedDuration {
    SignedDuration::from_mins(i64::from(number))
}

/// Whether staff can say now who came.
pub fn can_check_in(session: &SessionFacts, now: Timestamp) -> bool {
    check_in_open(session.state, session.starts_at, now)
}

/// The same, for whoever knows only this much of a session.
pub fn check_in_open(state: SessionState, starts_at: Timestamp, now: Timestamp) -> bool {
    let took_place = matches!(state, SessionState::Open | SessionState::Finished);
    took_place && now >= earlier(starts_at, EARLY)
}

/// From when until when people can check themselves in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnCheckInTime {
    pub opens_at: Timestamp,
    /// Not included.
    pub closes_at: Timestamp,
}

impl OwnCheckInTime {
    /// A short session may be over before the time for latecomers is.
    pub fn of(starts_at: Timestamp, ends_at: Timestamp) -> Self {
        Self {
            opens_at: earlier(starts_at, OWN_EARLY),
            closes_at: later(starts_at, OWN_LATE).min(ends_at),
        }
    }

    pub fn is_now(self, now: Timestamp) -> bool {
        self.opens_at <= now && now < self.closes_at
    }
}

/// Whether the outcome of a session can still change without touching the books.
pub fn is_final(ends_at: Timestamp, now: Timestamp) -> bool {
    now >= later(ends_at, TO_SET_RIGHT)
}

/// What becomes of someone who has not been checked in when the outcome is final. `None`: the
/// booking stays as it is, and counts as a visit.
pub fn missed(state: BookingState, policy: &BookingPolicy) -> Option<Ended> {
    let not_seen = |uses| Ended {
        event: BookingEvent::NotSeen,
        uses,
    };
    match (state, policy.no_show) {
        (BookingState::Booked, MissedRule::KeepUse | MissedRule::Fee) => Some(not_seen(Uses::Keep)),
        (BookingState::Booked, MissedRule::GiveBack) => Some(not_seen(Uses::GiveBack)),
        (BookingState::Held | BookingState::Waitlisted | BookingState::Offered, _) => Some(Ended {
            event: BookingEvent::RanOut,
            uses: Uses::GiveBack,
        }),
        (
            BookingState::Booked
            | BookingState::Cancelled
            | BookingState::LateCancelled
            | BookingState::Attended
            | BookingState::NoShow,
            _,
        ) => None,
    }
}

#[cfg(test)]
mod tests;
