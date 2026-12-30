//! The board of a studio: what there is to do, and where each task stands.

use jiff::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::time_card::{Week, after};

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    /// Worth doing, but not planned yet.
    Backlog,
    Todo,
    InProgress,
    InReview,
    Done,
    /// Nobody has to do it any more.
    Cancelled,
}

impl TaskState {
    pub const ALL: [Self; 6] = [
        Self::Backlog,
        Self::Todo,
        Self::InProgress,
        Self::InReview,
        Self::Done,
        Self::Cancelled,
    ];

    /// Someone still has to do it.
    pub fn is_open(self) -> bool {
        !matches!(self, Self::Done | Self::Cancelled)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    High,
    Medium,
    Low,
}

/// Whether a colleague has to look at a task before it is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Review {
    Needed,
    NotNeeded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProjectState {
    Open,
    Done,
    /// It was given up.
    Dropped,
}

/// Whether the person may look over the work of others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reviewer {
    Yes,
    No,
}

/// Someone else has to look at the task first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReviewNeeded;

/// Whether this person may bring a task there. Each column can be reached from each other one, because
/// people drag cards back as well.
pub fn check_move(to: TaskState, review: Review, by: Reviewer) -> Result<(), ReviewNeeded> {
    let is_free = to != TaskState::Done || review == Review::NotNeeded || by == Reviewer::Yes;
    is_free.then_some(()).ok_or(ReviewNeeded)
}

/// Whether this person may change what a task says about a review. Otherwise anyone could leave it out.
pub fn check_review(before: Review, after: Review, by: Reviewer) -> Result<(), ReviewNeeded> {
    let is_left_out = before == Review::Needed && after == Review::NotNeeded;
    (!is_left_out || by == Reviewer::Yes)
        .then_some(())
        .ok_or(ReviewNeeded)
}

/// Whether it has to be said why a task moves there. Who did the work should know what is still missing.
pub fn needs_reason(from: TaskState, to: TaskState) -> bool {
    let is_earlier = matches!(
        to,
        TaskState::Backlog | TaskState::Todo | TaskState::InProgress
    );
    from == TaskState::InReview && is_earlier
}

/// Whether a task there can have a first and a last day. What has a day is planned, so it does not wait
/// in the backlog.
pub fn may_have_days(state: TaskState) -> bool {
    state != TaskState::Backlog
}

/// Where a task goes that did not fit its week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PostponeTo {
    /// For one that was left from a week before.
    ThisWeek,
    NextWeek,
    /// Without a day, before all others there.
    Backlog,
}

/// Only what someone still has to do. What waits for a look is no longer in their hands.
pub fn may_be_postponed(state: TaskState) -> bool {
    matches!(state, TaskState::Todo | TaskState::InProgress)
}

/// Whether a task is planned for a week after this one. Then it needs no other week, and going to the
/// next one could bring it nearer.
pub fn is_for_later(starts: Option<Date>, due: Option<Date>, today: Date) -> bool {
    let sunday = Week::of(today).sunday();
    [starts, due].into_iter().flatten().any(|day| day > sunday)
}

/// The day a task gets when it is postponed: the same day of the week, but none that has passed.
/// Without a day before, it is the Monday. In the backlog it has none.
pub fn postponed(due: Option<Date>, today: Date, to: PostponeTo) -> Option<Date> {
    let weeks = match to {
        PostponeTo::ThisWeek => 0,
        PostponeTo::NextWeek => 7,
        PostponeTo::Backlog => return None,
    };
    let into = due.map_or(0, |due| i32::from(due.weekday().to_monday_zero_offset()));
    let day = after(Week::of(today).monday(), into.saturating_add(weeks));
    Some(day.max(today))
}

/// The minutes a task is planned to take: its own, or else what its kind usually takes.
pub fn planned_minutes(own: Option<u16>, usual: Option<u16>) -> Option<u16> {
    own.or(usual)
}

/// The first day of what a board still shows of finished tasks.
pub fn shown_since(today: Date) -> Date {
    today.checked_sub(FINISHED_FOR).unwrap_or(today)
}

const FINISHED_FOR: jiff::SignedDuration = jiff::SignedDuration::from_hours(14 * 24);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_reviewer_finishes_what_needs_a_look() {
        for to in TaskState::ALL {
            let expected = if to == TaskState::Done {
                Err(ReviewNeeded)
            } else {
                Ok(())
            };
            assert_eq!(check_move(to, Review::Needed, Reviewer::No), expected);
            assert_eq!(check_move(to, Review::Needed, Reviewer::Yes), Ok(()));
            assert_eq!(check_move(to, Review::NotNeeded, Reviewer::No), Ok(()));
        }
    }

    #[test]
    fn nobody_else_leaves_the_review_out() {
        let (needed, not_needed) = (Review::Needed, Review::NotNeeded);
        assert_eq!(
            check_review(needed, not_needed, Reviewer::No),
            Err(ReviewNeeded)
        );
        for (before, after, by) in [
            (needed, not_needed, Reviewer::Yes),
            (not_needed, needed, Reviewer::No),
            (needed, needed, Reviewer::No),
            (not_needed, not_needed, Reviewer::No),
        ] {
            assert_eq!(check_review(before, after, by), Ok(()));
        }
    }

    #[test]
    fn what_goes_back_from_a_look_needs_a_reason() {
        for to in TaskState::ALL {
            let is_earlier = to < TaskState::InReview;
            assert_eq!(needs_reason(TaskState::InReview, to), is_earlier);
            assert!(!needs_reason(TaskState::Done, to));
        }
    }

    #[test]
    fn a_postponed_task_keeps_its_day_of_the_week() {
        let day = |text: &str| text.parse::<Date>().unwrap();
        let wednesday = day("2027-01-06");
        for (due, to, then) in [
            ("2027-01-08", PostponeTo::NextWeek, Some("2027-01-15")),
            ("2026-12-28", PostponeTo::NextWeek, Some("2027-01-11")),
            ("2027-01-01", PostponeTo::ThisWeek, Some("2027-01-08")),
            // Monday has passed.
            ("2026-12-28", PostponeTo::ThisWeek, Some("2027-01-06")),
            ("2027-01-08", PostponeTo::Backlog, None),
        ] {
            assert_eq!(postponed(Some(day(due)), wednesday, to), then.map(day));
        }
        let sunday = Some(day("2027-01-10"));
        let monday = Some(day("2027-01-11"));
        assert!(!is_for_later(sunday, sunday, wednesday));
        assert!(!is_for_later(None, None, wednesday));
        assert!(is_for_later(sunday, monday, wednesday));
        assert!(is_for_later(monday, None, wednesday));
        let without = postponed(None, wednesday, PostponeTo::NextWeek);
        assert_eq!(without, Some(day("2027-01-11")));
    }

    #[test]
    fn a_task_takes_what_it_says_or_what_its_kind_usually_takes() {
        assert_eq!(planned_minutes(Some(30), Some(45)), Some(30));
        assert_eq!(planned_minutes(None, Some(45)), Some(45));
        assert_eq!(planned_minutes(None, None), None);
    }

    #[test]
    fn finished_tasks_stay_for_two_weeks() {
        let day = |text: &str| text.parse::<Date>().unwrap();
        assert_eq!(shown_since(day("2027-01-20")), day("2027-01-06"));
        assert!(TaskState::InReview.is_open());
        assert!(!TaskState::Done.is_open() && !TaskState::Cancelled.is_open());
    }
}
