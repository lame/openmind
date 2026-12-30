//! What is done to one company's instance: a list of named steps. Where it is stands in the control
//! database, so after a crash it goes on from there.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Create,
    Upgrade {
        to: Release,
    },
    RollBack {
        to: Release,
    },
    Suspend,
    Resume,
    /// Only after a person said so.
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release(pub String);

impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    MakeBucket,
    PutScript,
    GiveAddress,
    /// A root key and a set-up code, if it has none.
    GiveKeys,
    BackUp,
    /// Whether it answers, with the right release and a database that is ready.
    Look,
    /// The new release was ill, so the one before comes back.
    PutBack,
    LookAgain,
    CloseDoor,
    OpenDoor,
    TakeAddress,
    RemoveScript,
    RemoveBucket,
}

/// The steps when all goes well. `PutBack` and `LookAgain` only come when it does not.
pub fn steps(kind: &Kind) -> &'static [Step] {
    match kind {
        Kind::Create => &[
            Step::MakeBucket,
            Step::PutScript,
            Step::GiveAddress,
            Step::GiveKeys,
            Step::Look,
            Step::OpenDoor,
        ],
        Kind::Upgrade { .. } => &[Step::BackUp, Step::PutScript, Step::Look],
        Kind::RollBack { .. } => &[Step::PutScript, Step::Look],
        Kind::Suspend => &[Step::CloseDoor],
        Kind::Resume => &[Step::OpenDoor],
        // It has no address any more before anything is lost.
        Kind::Delete => &[
            Step::CloseDoor,
            Step::TakeAddress,
            Step::RemoveScript,
            Step::RemoveBucket,
        ],
    }
}

/// `None` after the last one.
pub fn next(kind: &Kind, step: Step) -> Option<Step> {
    if step == Step::PutBack {
        return Some(Step::LookAgain);
    }
    let mut left = steps(kind).iter().skip_while(|other| **other != step);
    left.next();
    left.next().copied()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    Done,
    /// It ended, and the instance is as it was before.
    Failed,
    NeedsPerson,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub kind: Kind,
    pub step: Step,
    pub state: State,
    /// Of this step, beginning with 0: how often it was not ready.
    pub looks: u32,
    /// And how often the platform did not answer.
    pub faults: u32,
}

impl Operation {
    pub fn begin(kind: Kind) -> Self {
        let first = steps(&kind).first().copied();
        Self {
            step: first.unwrap_or(Step::Look),
            kind,
            state: State::Running,
            looks: 0,
            faults: 0,
        }
    }

    pub(crate) fn go_to(&mut self, step: Option<Step>) {
        self.looks = 0;
        self.faults = 0;
        match step {
            Some(step) => self.step = step,
            None => self.state = State::Done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_steps_and_ends() {
        let release = Release("1.0.0".to_owned());
        let kinds = [
            Kind::Create,
            Kind::Upgrade {
                to: release.clone(),
            },
            Kind::RollBack { to: release },
            Kind::Suspend,
            Kind::Resume,
            Kind::Delete,
        ];
        for kind in kinds {
            let mut operation = Operation::begin(kind);
            let mut seen = vec![operation.step];
            while let Some(step) = next(&operation.kind, operation.step) {
                operation.go_to(Some(step));
                seen.push(step);
            }
            assert_eq!(seen, steps(&operation.kind));
        }
    }

    #[test]
    fn a_release_that_was_put_back_is_looked_at_and_then_it_ends() {
        let kind = Kind::Upgrade {
            to: Release("1.0.0".to_owned()),
        };
        assert_eq!(next(&kind, Step::PutBack), Some(Step::LookAgain));
        assert_eq!(next(&kind, Step::LookAgain), None);
    }
}
