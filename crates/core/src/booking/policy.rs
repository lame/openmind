//! What a studio decides about its bookings. A studio that decided nothing has the usual rules.

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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
}

/// When someone does not come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MissedRule {
    /// They are marked as a no-show, and the visit is used up.
    KeepUse,
    /// They are marked as a no-show, and get the visit back.
    GiveBack,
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
    /// How many hours before the start clients are reminded, unless they chose for themselves. 0 is
    /// never.
    pub remind_hours: u16,
}

impl Default for BookingPolicy {
    fn default() -> Self {
        Self {
            opens_days: 60,
            closes_minutes: 0,
            cancel_minutes: 12 * 60,
            late_cancel: LateRule::KeepUse,
            no_show: MissedRule::KeepUse,
            waitlist: WaitlistRule::BookThem,
            waitlist_most: 20,
            offer_minutes: 60,
            quiet_minutes: 2 * 60,
            extra_days: 7,
            without_pass: WithoutPass::Refuse,
            remind_hours: 24,
        }
    }
}

const YEAR: u32 = 366;
const DAY_MINUTES: u32 = 24 * 60;

impl BookingPolicy {
    /// The first field with a number that makes no sense.
    pub fn wrong_field(&self) -> Option<&'static str> {
        let limits = [
            ("opens_days", u32::from(self.opens_days), 1, YEAR),
            ("closes_minutes", self.closes_minutes, 0, 7 * DAY_MINUTES),
            ("cancel_minutes", self.cancel_minutes, 0, 14 * DAY_MINUTES),
            ("waitlist_most", u32::from(self.waitlist_most), 1, 500),
            ("offer_minutes", self.offer_minutes, 5, 2 * DAY_MINUTES),
            ("quiet_minutes", self.quiet_minutes, 0, 2 * DAY_MINUTES),
            ("extra_days", u32::from(self.extra_days), 0, YEAR),
            (
                "remind_hours",
                u32::from(self.remind_hours),
                0,
                u32::from(EARLIEST_REMINDER_HOURS),
            ),
        ];
        let wrong = limits
            .into_iter()
            .find(|(_, number, least, most)| !(least..=most).contains(&number));
        wrong.map(|(field, ..)| field)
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
