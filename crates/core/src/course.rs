//! A course or workshop that people join as a whole: all of its sessions at once.

use jiff::civil::Date;
use jiff::{Span, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    /// Only staff see it.
    Draft,
    Open,
    Cancelled,
    Finished,
}

impl RunState {
    /// Whether it can still be changed.
    pub fn goes_on(self) -> bool {
        match self {
            Self::Draft | Self::Open => true,
            Self::Cancelled | Self::Finished => false,
        }
    }
}

/// What is to be known of a run before someone joins it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunFacts {
    pub state: RunState,
    /// The first moment it is too late.
    pub join_until: Timestamp,
    pub capacity: u32,
    pub enrolled: u32,
    /// Sessions that have yet to begin.
    pub coming: u32,
}

/// Why nobody can join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CannotJoin {
    NotOpen,
    TooLate,
    Full,
    /// All of its sessions have begun, or were called off.
    NothingLeft,
}

impl RunFacts {
    pub fn can_join(&self, now: Timestamp) -> Result<(), CannotJoin> {
        if self.state != RunState::Open {
            Err(CannotJoin::NotOpen)
        } else if self.join_until <= now {
            Err(CannotJoin::TooLate)
        } else if self.coming == 0 {
            Err(CannotJoin::NothingLeft)
        } else if self.enrolled >= self.capacity {
            Err(CannotJoin::Full)
        } else {
            Ok(())
        }
    }
}

/// How long the pass of a course outlives its last session, so that one that was called off can
/// still be made up for.
const DAYS_AFTER: i64 = 30;

/// The last day of the pass of a course.
pub fn pass_until(last_session: Date) -> Date {
    last_session.saturating_add(Span::new().days(DAYS_AFTER))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn run() -> RunFacts {
        RunFacts {
            state: RunState::Open,
            join_until: at("2027-01-05T15:00:00Z"),
            capacity: 8,
            enrolled: 7,
            coming: 6,
        }
    }

    #[test]
    fn joining_ends_with_the_time_the_places_and_the_sessions() {
        let before = at("2027-01-05T14:59:59Z");
        assert_eq!(run().can_join(before), Ok(()));
        let late = run().can_join(at("2027-01-05T15:00:00Z"));
        assert_eq!(late, Err(CannotJoin::TooLate));
        let full = RunFacts {
            enrolled: 8,
            ..run()
        };
        assert_eq!(full.can_join(before), Err(CannotJoin::Full));
        let over = RunFacts { coming: 0, ..run() };
        assert_eq!(over.can_join(before), Err(CannotJoin::NothingLeft));
    }

    #[test]
    fn only_an_open_run_is_joined() {
        for state in [RunState::Draft, RunState::Cancelled, RunState::Finished] {
            let run = RunFacts { state, ..run() };
            let now = at("2027-01-01T00:00:00Z");
            assert_eq!(run.can_join(now), Err(CannotJoin::NotOpen));
        }
        assert!(RunState::Draft.goes_on() && !RunState::Finished.goes_on());
    }

    #[test]
    fn the_pass_outlives_the_course() {
        assert_eq!(pass_until(date(2027, 1, 31)), date(2027, 3, 2));
    }
}
