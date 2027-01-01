//! Passes: whether one can be used for a session, which one is, and what the use is worth.

use std::cmp::Ordering;
use std::num::NonZeroU16;

use jiff::civil::Date;
use jiff::{SignedDuration, Span, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{CourseRun, Id, Pass};
use crate::membership::Days;
use crate::money::Cents;
use crate::product::{Coverage, Lasts, SessionToCover, StartsOn, Validity};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PassState {
    Active,
    /// Its membership is frozen, or staff stopped it for a while.
    Paused,
    Expired,
    /// Taken back, such as after a refund.
    Void,
}

/// Where a pass comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PassSource {
    Order,
    /// One for each period. Its price is earned by the day, not by the visit.
    Membership,
    Gift,
    Import,
    /// Given by staff for nothing.
    Courtesy,
}

/// The days a pass is good for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// From a day, up to and with another. `None`: with no end.
    Fixed { from: Date, until: Option<Date> },
    /// It starts with the earliest session it is used for.
    FromFirstUse {
        lasts: Lasts,
        used: Option<UsedDays>,
    },
}

/// The first and last day of the sessions a pass is used for now. Uses given back do not count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsedDays {
    pub first: Date,
    pub last: Date,
}

impl Window {
    /// The last good day, once it is known.
    pub fn until(self) -> Option<Date> {
        match self {
            Self::Fixed { until, .. } => until,
            Self::FromFirstUse { lasts, used } => lasts.last_day(used?.first),
        }
    }

    /// The window once the pass is also used on `day`. Someone who booked Friday first may still
    /// take Wednesday, as long as both fit in one window.
    fn with(self, day: Date) -> Result<Self, PassProblem> {
        let after = match self {
            Self::Fixed { from, .. } if day < from => return Err(PassProblem::StartsOn(from)),
            Self::Fixed { .. } => self,
            Self::FromFirstUse { lasts, used } => Self::FromFirstUse {
                lasts,
                used: Some(used.map_or(
                    UsedDays {
                        first: day,
                        last: day,
                    },
                    |used| UsedDays {
                        first: used.first.min(day),
                        last: used.last.max(day),
                    },
                )),
            },
        };
        let last_use = match after {
            Self::Fixed { .. } => day,
            Self::FromFirstUse { used, .. } => used.map_or(day, |used| used.last),
        };
        match after.until() {
            Some(until) if last_use > until => Err(PassProblem::EndedOn(until)),
            Some(_) | None => Ok(after),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsesLeft {
    Unlimited,
    Count(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassFacts {
    pub id: Id<Pass>,
    pub state: PassState,
    pub source: PassSource,
    pub window: Window,
    pub left: UsesLeft,
    /// What was paid for it, without tax, and is not yet used up.
    pub value_left: Cents,
    /// A course pass is for the sessions of its own run and needs no coverage.
    pub course: Option<Id<CourseRun>>,
    pub covers: Vec<Coverage>,
    /// The days of a freeze that its membership has or will have.
    pub away: Option<Days>,
    /// A bank took back the money that it was bought with. Until that is settled it pays for
    /// nothing, though it runs out as always.
    pub stopped: bool,
    pub created_at: Timestamp,
}

/// Why a pass cannot be used for a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PassProblem {
    NotActive(PassState),
    /// It is for other sessions.
    NotForThis,
    StartsOn(#[schemars(with = "String")] Date),
    EndedOn(#[schemars(with = "String")] Date),
    TooFewUses {
        left: u32,
    },
}

/// A pass that will be used, and how it is after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassUse {
    pub pass: Id<Pass>,
    pub uses: NonZeroU16,
    /// Earned by this use. Zero for a membership.
    pub value: Cents,
    pub left: UsesLeft,
    pub window: Window,
}

impl PassFacts {
    pub fn use_for(
        &self,
        session: &SessionToCover,
        uses: NonZeroU16,
    ) -> Result<PassUse, PassProblem> {
        if self.state != PassState::Active {
            return Err(PassProblem::NotActive(self.state));
        }
        if self.stopped {
            return Err(PassProblem::NotActive(PassState::Paused));
        }
        let is_away = |days: Days| days.from <= session.local_on && session.local_on < days.until;
        if self.away.is_some_and(is_away) {
            return Err(PassProblem::NotActive(PassState::Paused));
        }
        if !self.is_for(session) {
            return Err(PassProblem::NotForThis);
        }
        let window = self.window.with(session.local_on)?;
        let left = self.left.less(uses)?;
        Ok(PassUse {
            pass: self.id.clone(),
            uses,
            value: self.value_of(uses),
            left,
            window,
        })
    }

    /// For a visit that is paid for afterwards: what was bought since then counts as if it had begun on
    /// the day of the visit. A gift pays no debt, and a period of a membership is only for its own days.
    #[must_use]
    pub fn bought_since(mut self, visit_on: Date, today: Date) -> Self {
        if let Window::Fixed { from, .. } = &mut self.window
            && self.source == PassSource::Order
            && (visit_on..=today).contains(from)
        {
            *from = visit_on;
        }
        self
    }

    /// Whether it still gives something on this day, whatever it is for.
    pub fn is_good_on(&self, day: Date) -> bool {
        let is_away = |days: Days| days.from <= day && day < days.until;
        let has_begun = match self.window {
            Window::Fixed { from, .. } => from <= day,
            Window::FromFirstUse { .. } => true,
        };
        self.state == PassState::Active
            && !self.stopped
            && self.left != UsesLeft::Count(0)
            && !self.away.is_some_and(is_away)
            && has_begun
            && self.window.until().is_none_or(|until| day <= until)
    }

    fn is_for(&self, session: &SessionToCover) -> bool {
        match &self.course {
            Some(run) => session.course.as_ref() == Some(run),
            None => self.covers.iter().any(|line| line.covers(session)),
        }
    }

    /// An equal share of what is left. So the last use takes the last cent, also when a refund
    /// lowered the value halfway.
    fn value_of(&self, uses: NonZeroU16) -> Cents {
        match (self.source, self.left) {
            (PassSource::Membership, _) | (_, UsesLeft::Unlimited) => Cents::ZERO,
            (_, UsesLeft::Count(left)) => self
                .value_left
                .portion(u64::from(uses.get()), u64::from(left)),
        }
    }

    /// For sorting: paid for this course, then a membership, then the first to end, then the
    /// fewest uses left, then the oldest.
    fn before(&self, other: &Self) -> Ordering {
        let last_if_none = |day: Option<Date>| (day.is_none(), day);
        let rank = |pass: &Self| {
            (
                pass.course.is_none(),
                pass.source != PassSource::Membership,
                last_if_none(pass.window.until()),
                pass.left.count(),
                pass.created_at,
            )
        };
        rank(self)
            .cmp(&rank(other))
            .then_with(|| self.id.cmp(&other.id))
    }
}

impl UsesLeft {
    fn less(self, uses: NonZeroU16) -> Result<Self, PassProblem> {
        match self {
            Self::Unlimited => Ok(self),
            Self::Count(left) => left
                .checked_sub(u32::from(uses.get()))
                .map(Self::Count)
                .ok_or(PassProblem::TooFewUses { left }),
        }
    }

    fn count(self) -> u32 {
        match self {
            Self::Unlimited => u32::MAX,
            Self::Count(left) => left,
        }
    }
}

/// Which pass the client wants to use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    /// The one the rules pick.
    Best,
    This(Id<Pass>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unusable {
    pub pass: Id<Pass>,
    pub problem: PassProblem,
}

/// The pass to use, or why none of them can be.
pub fn choose(
    passes: &[PassFacts],
    session: &SessionToCover,
    uses: NonZeroU16,
    wish: &Wish,
) -> Result<PassUse, Vec<Unusable>> {
    let mut wanted: Vec<_> = passes
        .iter()
        .filter(|pass| match wish {
            Wish::Best => true,
            Wish::This(id) => pass.id == *id,
        })
        .collect();
    wanted.sort_by(|a, b| a.before(b));
    let mut problems = Vec::new();
    for pass in wanted {
        match pass.use_for(session, uses) {
            Ok(found) => return Ok(found),
            Err(problem) => problems.push(Unusable {
                pass: pass.id.clone(),
                problem,
            }),
        }
    }
    Err(problems)
}

/// Whether a pass is over. `earliest_today` is the day in the studio zone that is furthest behind,
/// so no pass ends while it is still its last day somewhere.
pub fn is_over(window: Window, earliest_today: Date) -> bool {
    window.until().is_some_and(|until| until < earliest_today)
}

/// How many days a pass stays open after its last one. Until then the desk can still set right who
/// came on that day, and take the visit from the pass.
const TO_SET_RIGHT: i64 = 2;

/// Whether a pass can be closed, and what is left on it is lost.
pub fn can_close(window: Window, earliest_today: Date) -> bool {
    let day = earliest_today.saturating_sub(Span::new().days(TO_SET_RIGHT));
    is_over(window, day)
}

/// How close to its end a pass must be for a cancelled class to move that end.
const NEAR_THE_END: i32 = 7;

/// The new last day of a pass after the studio cancelled a class it was used for. `None`: it stays
/// as it is.
pub fn end_after_cancelled_class(
    until: Option<Date>,
    cancelled_on: Date,
    extra_days: NonZeroU16,
) -> Option<Date> {
    let until = until?;
    let near = cancelled_on.saturating_add(Span::new().days(NEAR_THE_END));
    (until <= near).then(|| until.saturating_add(Span::new().days(extra_days.get())))
}

/// What a pass would be that is not bought yet.
#[derive(Clone, Copy, Debug)]
pub struct Promised<'a> {
    pub window: Window,
    pub left: UsesLeft,
    pub covers: &'a [Coverage],
}

impl<'a> Promised<'a> {
    pub fn visits(count: u32, valid: Validity, today: Date, covers: &'a [Coverage]) -> Self {
        let window = match first_days(valid, today) {
            (Some(from), until) => Window::Fixed { from, until },
            (None, _) => Window::FromFirstUse {
                lasts: valid.lasts,
                used: None,
            },
        };
        Self {
            window,
            left: UsesLeft::Count(count),
            covers,
        }
    }

    /// Whether it would pay for this session, by the same rules as one that is there.
    pub fn pays_for(self, session: &SessionToCover, uses: NonZeroU16) -> bool {
        self.covers.iter().any(|line| line.covers(session))
            && self.window.with(session.local_on).is_ok()
            && self.left.less(uses).is_ok()
    }
}

/// The first and the last day of a new pass, as far as they are known. One that starts with its
/// first use has neither yet.
pub fn first_days(valid: Validity, today: Date) -> (Option<Date>, Option<Date>) {
    match valid.starts {
        StartsOn::Purchase => (Some(today), valid.lasts.last_day(today)),
        StartsOn::FirstUse => (None, None),
    }
}

/// The first and the last day after a freeze: the last one is later by the days that were lost.
/// `None`: they stay as they are, because it had no last day or no day of it was lost.
pub fn days_after_freeze(window: Window, frozen_on: Date, today: Date) -> Option<(Date, Date)> {
    let first = match window {
        Window::Fixed { from, .. } => Some(from),
        Window::FromFirstUse { used, .. } => used.map(|used| used.first),
    };
    let (first, until) = first.zip(window.until())?;
    // Days before its first one were not lost.
    let lost = frozen_on.max(first).duration_until(today);
    (lost > SignedDuration::ZERO).then(|| (first, until.saturating_add(lost)))
}

/// The most visits that staff can add or take away at once.
const MOST_VISITS: u32 = 1_000;

/// Whether staff can add or take away this many visits.
pub fn can_change_visits(left: UsesLeft, more: i32) -> bool {
    match left {
        // There is nothing to count.
        UsesLeft::Unlimited => false,
        UsesLeft::Count(left) => {
            more != 0
                && more.unsigned_abs() <= MOST_VISITS
                && left.checked_add_signed(more).is_some()
        }
    }
}

#[cfg(test)]
mod tests;
