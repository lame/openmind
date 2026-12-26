//! The board of a studio: what there is to do, and where each task stands.

use jiff::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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

/// The minutes a task is planned to take: its own, or else what its kind usually takes.
pub fn planned_minutes(own: Option<u16>, usual: Option<u16>) -> Option<u16> {
    own.or(usual)
}

/// The first day of what a board still shows of finished tasks.
pub fn shown_since(today: Date) -> Date {
    today.checked_sub(FINISHED_FOR).unwrap_or(today)
}

const FINISHED_FOR: jiff::SignedDuration = jiff::SignedDuration::from_hours(14 * 24);

/// `items` with `moved` right before `before`, or at the end. `None` when `before` is not there.
pub fn placed<T: PartialEq + Clone>(items: &[T], moved: &T, before: Option<&T>) -> Option<Vec<T>> {
    let mut items: Vec<T> = items.iter().filter(|one| *one != moved).cloned().collect();
    let at = match before {
        None => items.len(),
        Some(before) => items.iter().position(|one| one == before)?,
    };
    items.insert(at, moved.clone());
    Some(items)
}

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
    fn a_task_takes_what_it_says_or_what_its_kind_usually_takes() {
        assert_eq!(planned_minutes(Some(30), Some(45)), Some(30));
        assert_eq!(planned_minutes(None, Some(45)), Some(45));
        assert_eq!(planned_minutes(None, None), None);
    }

    #[test]
    fn a_task_goes_before_another_or_to_the_end() {
        let row = ["a", "b", "c"];
        assert_eq!(placed(&row, &"c", Some(&"a")), Some(vec!["c", "a", "b"]));
        assert_eq!(placed(&row, &"a", Some(&"c")), Some(vec!["b", "a", "c"]));
        assert_eq!(placed(&row, &"a", None), Some(vec!["b", "c", "a"]));
        assert_eq!(
            placed(&row, &"new", Some(&"b")),
            Some(vec!["a", "new", "b", "c"])
        );
        assert_eq!(placed(&row, &"a", Some(&"gone")), None);
        assert_eq!(placed(&row, &"a", Some(&"a")), None);
    }

    #[test]
    fn finished_tasks_stay_for_two_weeks() {
        let day = |text: &str| text.parse::<Date>().unwrap();
        assert_eq!(shown_since(day("2027-01-20")), day("2027-01-06"));
        assert!(TaskState::InReview.is_open());
        assert!(!TaskState::Done.is_open() && !TaskState::Cancelled.is_open());
    }
}
