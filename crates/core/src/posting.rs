//! When posts go out, and what state each one is in.

use jiff::civil::{Time, Weekday};
use jiff::{SignedDuration, Timestamp, ToSpan};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{Id, PostingSlot};
use crate::zone::{LocalSlot, Zone};

/// A weekly time at which a channel posts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeeklySlot {
    pub id: Id<PostingSlot>,
    pub weekday: Weekday,
    pub time: Time,
    pub zone: Zone,
}

/// How far ahead a queue may reach.
const MOST_WEEKS: i64 = 104;
const DAY: SignedDuration = SignedDuration::from_hours(24);

/// The next time of the queue that no other post has. `None` when there are no times, or all are
/// taken for two years.
///
/// A time that the clock skips or shows twice is passed over: the next week has it again.
pub fn next_free_slot(
    slots: &[WeeklySlot],
    taken: &[Timestamp],
    after: Timestamp,
) -> Option<(Id<PostingSlot>, Timestamp)> {
    slots
        .iter()
        .filter_map(|slot| Some((slot.id.clone(), slot.next_free(taken, after)?)))
        .min_by_key(|(_, at)| *at)
}

impl WeeklySlot {
    fn next_free(&self, taken: &[Timestamp], after: Timestamp) -> Option<Timestamp> {
        let today = self.zone.day(after);
        let first = today
            .checked_add(i64::from(today.weekday().until(self.weekday)).days())
            .ok()?;
        (0..=MOST_WEEKS)
            .filter_map(|week| {
                let slot = LocalSlot {
                    day: first.checked_add(week.weeks()).ok()?,
                    time: self.time,
                    zone: self.zone.clone(),
                };
                slot.instant().ok()
            })
            .find(|at| *at > after && !taken.contains(at))
    }
}

/// Whether a post at this time would be one too many for some 24 hours around it.
pub fn is_over_daily_limit(at: Timestamp, others: &[Timestamp], most: u16) -> bool {
    let near = |other: &Timestamp| at.duration_since(*other).abs() < DAY;
    let mut times: Vec<_> = others.iter().copied().filter(near).chain([at]).collect();
    times.sort_unstable();
    let most = usize::from(most);
    // Sorted, so it is enough to look `most` posts further on from each.
    times
        .iter()
        .zip(times.iter().skip(most))
        .any(|(first, one_too_many)| one_too_many.duration_since(*first) < DAY)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PostState {
    Draft,
    WaitingApproval,
    /// Approved, at one of the channel's weekly times.
    Queued,
    /// Approved, at a time of its own.
    Scheduled,
    /// Its time came, and a person was asked to post it by hand.
    Reminded,
    Publishing,
    Published,
    Failed,
    /// The network's answer was lost. It is looked up before anything else happens.
    Uncertain,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostStep {
    /// The words, pictures or channel change.
    Edit,
    AskApproval,
    SendBack,
    Approve(When),
    /// Its time came, on a channel where a person posts.
    Remind,
    /// A person says it is out.
    PostedByHand,
    /// Its time came, on a channel that we post to.
    Publish,
    Published,
    Failed,
    AnswerLost,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    WeeklyTime,
    OwnTime,
}

/// The step does not fit the state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrongMoment;

impl PostState {
    pub const ALL: [Self; 10] = [
        Self::Draft,
        Self::WaitingApproval,
        Self::Queued,
        Self::Scheduled,
        Self::Reminded,
        Self::Publishing,
        Self::Published,
        Self::Failed,
        Self::Uncertain,
        Self::Cancelled,
    ];

    pub fn after(self, step: PostStep) -> Result<Self, WrongMoment> {
        match step {
            PostStep::Edit => self.edited(),
            PostStep::AskApproval => self.from(&[Self::Draft], Self::WaitingApproval),
            PostStep::SendBack => self.from(&[Self::WaitingApproval], Self::Draft),
            PostStep::Approve(When::WeeklyTime) => self.approved(Self::Queued),
            PostStep::Approve(When::OwnTime) => self.approved(Self::Scheduled),
            PostStep::Remind => self.from(&[Self::Queued, Self::Scheduled], Self::Reminded),
            PostStep::PostedByHand => self.from(
                &[Self::Queued, Self::Scheduled, Self::Reminded, Self::Failed],
                Self::Published,
            ),
            PostStep::Publish => self.from(&[Self::Queued, Self::Scheduled], Self::Publishing),
            PostStep::Published => self.settled(Self::Published),
            PostStep::Failed => self.settled(Self::Failed),
            PostStep::AnswerLost => self.from(&[Self::Publishing], Self::Uncertain),
            PostStep::Cancel => self.cancelled(),
        }
    }

    /// It goes out at its time without anyone doing more.
    pub fn is_planned(self) -> bool {
        matches!(self, Self::Queued | Self::Scheduled)
    }

    fn from(self, states: &[Self], to: Self) -> Result<Self, WrongMoment> {
        states.contains(&self).then_some(to).ok_or(WrongMoment)
    }

    /// What was approved is not what it says now, so it asks again.
    fn edited(self) -> Result<Self, WrongMoment> {
        match self {
            Self::Draft | Self::Failed | Self::Cancelled => Ok(Self::Draft),
            Self::WaitingApproval | Self::Queued | Self::Scheduled => Ok(Self::WaitingApproval),
            Self::Reminded | Self::Publishing | Self::Published | Self::Uncertain => {
                Err(WrongMoment)
            }
        }
    }

    fn approved(self, to: Self) -> Result<Self, WrongMoment> {
        self.from(&[Self::Draft, Self::WaitingApproval], to)
    }

    fn settled(self, to: Self) -> Result<Self, WrongMoment> {
        self.from(&[Self::Publishing, Self::Uncertain], to)
    }

    /// Not while it is on its way: then nobody knows yet whether it is out.
    fn cancelled(self) -> Result<Self, WrongMoment> {
        let still_ours = [
            Self::Draft,
            Self::WaitingApproval,
            Self::Queued,
            Self::Scheduled,
            Self::Reminded,
            Self::Failed,
        ];
        self.from(&still_ours, Self::Cancelled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn slot(number: u8, weekday: Weekday, hour: i8, zone: &str) -> WeeklySlot {
        WeeklySlot {
            id: Id::example(number),
            weekday,
            time: Time::constant(hour, 30, 0, 0),
            zone: zone.parse().unwrap(),
        }
    }

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    const NEW_YORK: &str = "America/New_York";
    /// A Friday, 10:00 in New York.
    const FRIDAY: &str = "2027-01-08T15:00:00Z";

    #[test]
    fn the_queue_takes_the_next_time_that_is_free() {
        let slots = [
            slot(1, Weekday::Monday, 9, NEW_YORK),
            slot(2, Weekday::Friday, 9, NEW_YORK),
            slot(3, Weekday::Friday, 18, NEW_YORK),
        ];
        let next = |taken: &[Timestamp]| {
            next_free_slot(&slots, taken, at(FRIDAY)).map(|(id, at)| (id, at.to_string()))
        };
        // 9:30 today is over.
        let tonight = "2027-01-08T23:30:00Z";
        let monday = "2027-01-11T14:30:00Z";
        assert_eq!(next(&[]), Some((Id::example(3), tonight.to_owned())));
        assert_eq!(
            next(&[at(tonight)]),
            Some((Id::example(1), monday.to_owned()))
        );
        let friday = "2027-01-15T14:30:00Z".to_owned();
        assert_eq!(
            next(&[at(tonight), at(monday)]),
            Some((Id::example(2), friday))
        );
        assert_eq!(next_free_slot(&[], &[], at(FRIDAY)), None);
    }

    #[test]
    fn a_time_belongs_to_the_day_of_its_own_clock() {
        // Friday 20:00 in New York is already Saturday in Madrid.
        let evening = at("2027-01-09T01:00:00Z");
        let next = |zone| next_free_slot(&[slot(1, Weekday::Saturday, 9, zone)], &[], evening);
        let times = [next("Europe/Madrid"), next(NEW_YORK)];
        let times = times.map(|found| found.unwrap().1.to_string());
        assert_eq!(times, ["2027-01-09T08:30:00Z", "2027-01-09T14:30:00Z"]);
    }

    #[test]
    fn a_time_that_the_clock_skips_waits_a_week() {
        let night = [slot(1, Weekday::Sunday, 2, NEW_YORK)];
        let (_, next) = next_free_slot(&night, &[], at("2027-03-13T12:00:00Z")).unwrap();
        assert_eq!(next.to_string(), "2027-03-21T06:30:00Z");
    }

    #[test]
    fn the_next_time_is_later_free_and_the_first() {
        proptest!(|(start in 0_i64..2_000_000_000, days in proptest::collection::vec((0_i8..7, 0_i8..24), 1..5), used in 0_usize..6)| {
            let after = Timestamp::from_second(start).unwrap();
            let slots: Vec<_> = days.iter().map(|(day, hour)| {
                slot(1, Weekday::from_monday_zero_offset(*day).unwrap(), *hour, NEW_YORK)
            }).collect();
            let mut taken = Vec::new();
            for _ in 0..used {
                let (_, next) = next_free_slot(&slots, &taken, after).unwrap();
                prop_assert!(next > after);
                prop_assert!(taken.last().is_none_or(|last| next > *last));
                taken.push(next);
            }
        });
    }

    #[test]
    fn a_daily_limit_counts_every_24_hours_around_the_post() {
        let hour = |hours: i64| Timestamp::from_second(hours.saturating_mul(3_600)).unwrap();
        let others = [hour(0), hour(10), hour(30)];
        assert!(!is_over_daily_limit(hour(20), &others, 3));
        assert!(is_over_daily_limit(hour(20), &others, 2));
        // 0 and 24 are in no 24 hours together.
        assert!(!is_over_daily_limit(hour(24), &[hour(0)], 1));
        assert!(is_over_daily_limit(hour(23), &[hour(0)], 1));
        assert!(!is_over_daily_limit(hour(99), &others, 1));
        assert!(is_over_daily_limit(hour(99), &others, 0));
    }

    use PostState::{
        Cancelled, Draft, Failed, Published, Publishing, Queued, Reminded, Scheduled, Uncertain,
        WaitingApproval,
    };

    /// Each step, the states it is allowed in, and where it leads.
    const STEPS: &[(PostStep, &[PostState], PostState)] = &[
        (PostStep::Edit, &[Draft, Failed, Cancelled], Draft),
        (
            PostStep::Edit,
            &[WaitingApproval, Queued, Scheduled],
            WaitingApproval,
        ),
        (PostStep::AskApproval, &[Draft], WaitingApproval),
        (PostStep::SendBack, &[WaitingApproval], Draft),
        (
            PostStep::Approve(When::WeeklyTime),
            &[Draft, WaitingApproval],
            Queued,
        ),
        (
            PostStep::Approve(When::OwnTime),
            &[Draft, WaitingApproval],
            Scheduled,
        ),
        (PostStep::Remind, &[Queued, Scheduled], Reminded),
        (
            PostStep::PostedByHand,
            &[Queued, Scheduled, Reminded, Failed],
            Published,
        ),
        (PostStep::Publish, &[Queued, Scheduled], Publishing),
        (PostStep::Published, &[Publishing, Uncertain], Published),
        (PostStep::Failed, &[Publishing, Uncertain], Failed),
        (PostStep::AnswerLost, &[Publishing], Uncertain),
        (
            PostStep::Cancel,
            &[Draft, WaitingApproval, Queued, Scheduled, Reminded, Failed],
            Cancelled,
        ),
    ];

    #[test]
    fn every_state_knows_which_steps_it_allows() {
        for (step, _, _) in STEPS {
            for state in PostState::ALL {
                let mut rows = STEPS.iter().filter(|(other, _, _)| other == step);
                let row = rows.find(|(_, from, _)| from.contains(&state));
                let wanted = row.map(|(_, _, to)| *to).ok_or(WrongMoment);
                assert_eq!(state.after(*step), wanted, "{state:?} {step:?}");
            }
        }
    }
}
