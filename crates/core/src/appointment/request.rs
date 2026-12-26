//! A client asks for a time, and the studio answers with one.

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How far a request has come. That its time ran out is never stored, so no clockwork has to run
/// for it: see [`RequestState::by`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RequestState {
    /// The studio has not answered.
    New,
    /// The studio offers a time, which is kept for the client.
    Offered,
    /// The client took it, and it is booked.
    Agreed,
    /// The studio has no time for it.
    Declined,
    /// The client no longer wants it.
    Withdrawn,
    /// Nobody answered in time.
    Expired,
}

impl RequestState {
    /// What it is at a moment, when it was good for an answer until `expires_at`.
    #[must_use]
    pub fn by(self, now: Timestamp, expires_at: Timestamp) -> Self {
        match self {
            Self::New | Self::Offered if expires_at <= now => Self::Expired,
            Self::New
            | Self::Offered
            | Self::Agreed
            | Self::Declined
            | Self::Withdrawn
            | Self::Expired => self,
        }
    }

    /// Whether the studio can still answer. A late answer is better than none.
    pub fn can_be_answered(self) -> bool {
        match self {
            Self::New | Self::Offered | Self::Expired => true,
            Self::Agreed | Self::Declined | Self::Withdrawn => false,
        }
    }
}

const REQUEST_LASTS: SignedDuration = SignedDuration::from_hours(14 * 24);
const OFFER_LASTS: SignedDuration = SignedDuration::from_hours(24);

/// Two weeks, but not longer than the last time that was asked for.
pub fn request_ends(now: Timestamp, wished: &[Timestamp]) -> Timestamp {
    let end = now.saturating_add(REQUEST_LASTS).unwrap_or(now);
    let last = wished.iter().max().copied();
    last.map_or(end, |last| end.min(last))
}

/// A day, but not longer than until it begins.
pub fn offer_ends(now: Timestamp, starts_at: Timestamp) -> Timestamp {
    let end = now.saturating_add(OFFER_LASTS).unwrap_or(now);
    end.min(starts_at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn a_request_and_an_offer_end_before_the_time_they_are_about() {
        let now = at("2027-01-04T10:00:00Z");
        let soon = at("2027-01-04T18:00:00Z");
        let later = at("2027-01-06T18:00:00Z");
        let far = at("2027-03-01T18:00:00Z");
        assert_eq!(request_ends(now, &[later, soon]), later);
        assert_eq!(request_ends(now, &[far]), at("2027-01-18T10:00:00Z"));
        assert_eq!(request_ends(now, &[]), at("2027-01-18T10:00:00Z"));
        assert_eq!(offer_ends(now, soon), soon);
        assert_eq!(offer_ends(now, later), at("2027-01-05T10:00:00Z"));
    }

    #[test]
    fn only_what_waits_for_an_answer_runs_out() {
        let now = at("2027-01-04T10:00:00Z");
        for (state, then) in [
            (RequestState::New, RequestState::Expired),
            (RequestState::Offered, RequestState::Expired),
            (RequestState::Agreed, RequestState::Agreed),
            (RequestState::Declined, RequestState::Declined),
            (RequestState::Withdrawn, RequestState::Withdrawn),
        ] {
            assert_eq!(state.by(now, now), then);
            assert_eq!(state.by(now, at("2027-01-04T10:00:01Z")), state);
        }
    }
}
