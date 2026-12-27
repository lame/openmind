//! Finding someone else to give a class, when whoever was to give it cannot.

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The longest time before a class at which managers can hear that nobody was found: a week.
pub const EARLIEST_WARNING_HOURS: u16 = 7 * 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SubstituteState {
    /// Nobody has said yes yet.
    Open,
    /// Someone said yes, and a manager has yet to agree.
    Waiting,
    /// Someone else gives it.
    Found,
    /// Nobody is looked for any more, or it was too late.
    Over,
}

impl SubstituteState {
    pub fn is_live(self) -> bool {
        matches!(self, Self::Open | Self::Waiting)
    }

    /// What a yes comes to.
    pub fn after_yes(rules: SubstitutePolicy) -> Self {
        if rules.needs_approval {
            Self::Waiting
        } else {
            Self::Found
        }
    }
}

/// What a studio decides about it. Read from what is stored, so a field that is missing there has
/// its usual value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct SubstitutePolicy {
    /// The first yes waits until a manager agrees.
    pub needs_approval: bool,
    /// How many hours before the start managers hear that nobody has said yes.
    #[schemars(range(min = 1, max = 168))]
    pub warn_hours: u16,
}

impl Default for SubstitutePolicy {
    fn default() -> Self {
        Self {
            needs_approval: false,
            warn_hours: 24,
        }
    }
}

impl SubstitutePolicy {
    pub fn is_sound(self) -> bool {
        (1..=EARLIEST_WARNING_HOURS).contains(&self.warn_hours)
    }

    /// When managers hear that nobody was found. At once if someone asks later than that.
    pub fn warn_at(self, asked_at: Timestamp, starts_at: Timestamp) -> Timestamp {
        let before = SignedDuration::from_hours(i64::from(self.warn_hours));
        let at = starts_at.checked_sub(before).unwrap_or(asked_at);
        at.max(asked_at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn managers_hear_of_it_in_time_and_at_once_if_there_is_none_left() {
        let rules = SubstitutePolicy::default();
        let starts = at("2027-01-08T15:00:00Z");
        let early = rules.warn_at(at("2027-01-05T15:00:00Z"), starts);
        assert_eq!(early, at("2027-01-07T15:00:00Z"));
        let late = at("2027-01-08T10:00:00Z");
        assert_eq!(rules.warn_at(late, starts), late);
    }

    #[test]
    fn a_yes_counts_at_once_unless_a_manager_has_to_agree() {
        let usual = SubstitutePolicy::default();
        let careful = SubstitutePolicy {
            needs_approval: true,
            ..usual
        };
        assert_eq!(SubstituteState::after_yes(usual), SubstituteState::Found);
        assert_eq!(
            SubstituteState::after_yes(careful),
            SubstituteState::Waiting
        );
        for (state, live) in [
            (SubstituteState::Open, true),
            (SubstituteState::Waiting, true),
            (SubstituteState::Found, false),
            (SubstituteState::Over, false),
        ] {
            assert_eq!(state.is_live(), live);
        }
    }

    #[test]
    fn a_warning_comes_an_hour_to_a_week_before() {
        for (warn_hours, sound) in [(0, false), (1, true), (168, true), (169, false)] {
            let rules = SubstitutePolicy {
                warn_hours,
                needs_approval: false,
            };
            assert_eq!(rules.is_sound(), sound);
        }
        let stored: SubstitutePolicy = serde_json::from_str("{}").unwrap();
        assert_eq!(stored, SubstitutePolicy::default());
    }
}
