//! What a studio decides about its bookings. A studio that decided nothing has the usual rules.

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::money::Cents;
use crate::telling::EARLIEST_REMINDER_HOURS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WaitlistRule {
    Off,
    /// The first in line gets the place at once.
    BookThem,
    /// The first in line is asked, and has some time to say yes.
    AskThem,
}

/// After a late cancel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LateRule {
    /// The visit is used up.
    KeepUse,
    GiveBack,
    /// They pay a fee, and keep the visit.
    Fee,
}

/// Who pays a fee.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FeeFor {
    Everyone,
    /// Only those whose pass has no limit, because a visit less costs them nothing. The others lose
    /// the visit.
    NoLimit,
}

/// What a fee is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FeeReason {
    LateCancel,
    NoShow,
}

/// The largest fee, so that a slip of the hand costs nobody thousands.
const MOST_FEE_CENTS: i64 = 50_000;

/// When someone does not come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MissedRule {
    /// They are marked as a no-show, and the visit is used up.
    KeepUse,
    /// They are marked as a no-show, and get the visit back.
    GiveBack,
    /// They are marked as a no-show, pay a fee, and get the visit back.
    Fee,
    /// Nobody is marked. For studios that do not check people in: whoever booked counts as there.
    DoNotMark,
}

/// When a client has no pass for what they want to book.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WithoutPass {
    Refuse,
    /// They book, and pay when they come.
    AtDesk,
    /// The place is kept while they pay.
    PayOnline,
}

/// What becomes of a class that someone came to and did not pay for. There is a bill either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnpaidClass {
    /// They get the bill by email, and are reminded of it, as for a private session.
    EmailBill,
    /// Only the desk sees it among its open bills, and they in their account.
    ListBill,
}

/// Whether clients say by themselves that they are there, from a tag or a code at the desk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OwnCheckIn {
    Off,
    On,
}

/// Read from what is stored, so a field that is missing there has its usual value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct BookingPolicy {
    /// How many days before the start booking opens.
    pub opens_days: u16,
    /// How many minutes before the start booking closes.
    pub closes_minutes: u32,
    /// How many minutes before the start one can still cancel for free.
    pub cancel_minutes: u32,
    pub late_cancel: LateRule,
    pub no_show: MissedRule,
    /// Before tax that is added. It counts only where the rule is a fee, and so does the next one.
    pub late_fee: Cents,
    pub no_show_fee: Cents,
    pub fee_for: FeeFor,
    pub waitlist: WaitlistRule,
    /// How many can wait for one session.
    pub waitlist_most: u16,
    /// How long an offered place is kept.
    pub offer_minutes: u32,
    /// In these last minutes nobody is moved up from the waitlist.
    pub quiet_minutes: u32,
    /// Days added to a pass that ends within a week, when the studio cancels a session.
    pub extra_days: u16,
    pub without_pass: WithoutPass,
    pub unpaid_class: UnpaidClass,
    /// How many hours before the start clients are reminded, unless they chose for themselves. 0 is
    /// never.
    pub remind_hours: u16,
    pub own_check_in: OwnCheckIn,
}

impl Default for BookingPolicy {
    fn default() -> Self {
        Self {
            opens_days: 60,
            closes_minutes: 0,
            cancel_minutes: 12 * 60,
            late_cancel: LateRule::KeepUse,
            no_show: MissedRule::KeepUse,
            late_fee: Cents::ZERO,
            no_show_fee: Cents::ZERO,
            fee_for: FeeFor::NoLimit,
            waitlist: WaitlistRule::BookThem,
            waitlist_most: 20,
            offer_minutes: 60,
            quiet_minutes: 2 * 60,
            extra_days: 7,
            without_pass: WithoutPass::Refuse,
            unpaid_class: UnpaidClass::EmailBill,
            remind_hours: 24,
            own_check_in: OwnCheckIn::Off,
        }
    }
}

/// The most that a studio can choose, in days or minutes. What a request takes is held to the same.
pub const YEAR: u32 = 366;
const DAY_MINUTES: u32 = 24 * 60;
pub const TWO_DAYS: u32 = 2 * DAY_MINUTES;
pub const ONE_WEEK: u32 = 7 * DAY_MINUTES;
pub const TWO_WEEKS: u32 = 14 * DAY_MINUTES;

impl BookingPolicy {
    /// The first field with a number that makes no sense.
    pub fn wrong_field(&self) -> Option<&'static str> {
        let limits = [
            ("opens_days", u32::from(self.opens_days), 1, YEAR),
            ("closes_minutes", self.closes_minutes, 0, ONE_WEEK),
            ("cancel_minutes", self.cancel_minutes, 0, TWO_WEEKS),
            ("waitlist_most", u32::from(self.waitlist_most), 1, 500),
            ("offer_minutes", self.offer_minutes, 5, TWO_DAYS),
            ("quiet_minutes", self.quiet_minutes, 0, TWO_DAYS),
            ("extra_days", u32::from(self.extra_days), 0, YEAR),
            (
                "remind_hours",
                u32::from(self.remind_hours),
                0,
                EARLIEST_REMINDER_HOURS,
            ),
        ];
        let wrong = limits
            .into_iter()
            .find(|(_, number, least, most)| !(least..=most).contains(&number));
        wrong.map(|(field, ..)| field).or_else(|| self.wrong_fee())
    }

    fn wrong_fee(&self) -> Option<&'static str> {
        let fees = [
            ("late_fee", self.late_fee, self.late_cancel == LateRule::Fee),
            (
                "no_show_fee",
                self.no_show_fee,
                self.no_show == MissedRule::Fee,
            ),
        ];
        let is_wrong = |(_, fee, is_asked): &(&str, Cents, bool)| {
            !(i64::from(*is_asked)..=MOST_FEE_CENTS).contains(&fee.get())
        };
        fees.into_iter().find(is_wrong).map(|(field, ..)| field)
    }

    /// With a fee for passes without a limit, others lose the visit.
    pub fn late_cancel_costs_visit(&self, has_no_limit: bool) -> bool {
        match self.late_cancel {
            LateRule::KeepUse => true,
            LateRule::GiveBack => false,
            LateRule::Fee => self.fee_for == FeeFor::NoLimit && !has_no_limit,
        }
    }

    /// The fee, if the rule is one.
    pub fn fee(&self, reason: FeeReason) -> Option<Cents> {
        let (is_asked, fee) = match reason {
            FeeReason::LateCancel => (self.late_cancel == LateRule::Fee, self.late_fee),
            FeeReason::NoShow => (self.no_show == MissedRule::Fee, self.no_show_fee),
        };
        is_asked.then_some(fee)
    }

    pub fn opens_at(&self, starts_at: Timestamp) -> Timestamp {
        before(
            starts_at,
            u32::from(self.opens_days).saturating_mul(DAY_MINUTES),
        )
    }

    pub fn closes_at(&self, starts_at: Timestamp) -> Timestamp {
        before(starts_at, self.closes_minutes)
    }

    /// The last moment to cancel for free.
    pub fn cancel_until(&self, starts_at: Timestamp) -> Timestamp {
        before(starts_at, self.cancel_minutes)
    }
}

fn before(at: Timestamp, minutes: u32) -> Timestamp {
    let by = SignedDuration::from_mins(i64::from(minutes));
    at.checked_sub(by).unwrap_or(Timestamp::MIN)
}
