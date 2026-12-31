//! What is done to one company's instance: a list of named steps. Where it is stands in the control
//! database, so after a crash it goes on from there.

use std::cmp::Ordering;
use std::fmt;

use jiff::Timestamp;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::words::{kind_words, words};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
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
    /// Taking a studio in from another instance, with an operator's ticket.
    MoveIn,
}

kind_words! {
    Kind, Release {
        Create = "create",
        Upgrade { to } = "upgrade",
        RollBack { to } = "roll_back",
        Suspend = "suspend",
        Resume = "resume",
        Delete = "delete",
        MoveIn = "move_in",
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Release {
    text: String,
    numbers: [u64; 3],
}

impl Release {
    /// Only three numbers, with no leading zeros.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let major = version_number(parts.next()?)?;
        let minor = version_number(parts.next()?)?;
        let patch = version_number(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            text: text.to_owned(),
            numbers: [major, minor, patch],
        })
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }
}

fn version_number(part: &str) -> Option<u64> {
    let is_leading_zero = part.len() > 1 && part.starts_with('0');
    let is_digits = !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if is_leading_zero || !is_digits {
        return None;
    }
    part.parse().ok()
}

impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl Ord for Release {
    fn cmp(&self, other: &Self) -> Ordering {
        self.numbers.cmp(&other.numbers)
    }
}

impl PartialOrd for Release {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Serialize for Release {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text)
    }
}

impl<'de> Deserialize<'de> for Release {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("not a version: {text}")))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    MakeBucket,
    PutScript,
    GiveAddress,
    /// A root key and a set-up code, if it has none.
    GiveKeys,
    /// Waits for an operator to bring the ticket of the studio that comes in.
    WaitForTicket,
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
    /// Looks at the new side's rehearsal.
    Rehearse,
    /// Puts a newer release there before the rehearsal or the move can go on.
    PutNewer,
    LookNewer,
    /// Waits for an operator to give the word to rehearse or to move over.
    WaitForWord,
    /// Follows the move until the new side works.
    MoveOver,
}

words! {
    Step {
        MakeBucket = "make_bucket",
        PutScript = "put_script",
        GiveAddress = "give_address",
        GiveKeys = "give_keys",
        BackUp = "back_up",
        Look = "look",
        PutBack = "put_back",
        LookAgain = "look_again",
        CloseDoor = "close_door",
        OpenDoor = "open_door",
        TakeAddress = "take_address",
        RemoveScript = "remove_script",
        RemoveBucket = "remove_bucket",
        WaitForTicket = "wait_for_ticket",
        Rehearse = "rehearse",
        PutNewer = "put_newer",
        LookNewer = "look_newer",
        WaitForWord = "wait_for_word",
        MoveOver = "move_over",
    }; read
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Running,
    Done,
    /// It ended, and the instance is as it was before.
    Failed,
    NeedsPerson,
    /// It waits for an operator's request, without any limit.
    Waiting,
}

words! {
    State {
        Running = "running",
        Done = "done",
        Failed = "failed",
        NeedsPerson = "needs_person",
        Waiting = "waiting",
    }; read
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
        Kind::MoveIn => &[
            Step::MakeBucket,
            Step::PutScript,
            Step::GiveAddress,
            Step::WaitForTicket,
            Step::Look,
            Step::OpenDoor,
            Step::WaitForWord,
            Step::MoveOver,
        ],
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
    match step {
        Step::PutBack => return Some(Step::LookAgain),
        Step::PutNewer => return Some(Step::LookNewer),
        Step::Rehearse | Step::LookNewer => return Some(Step::WaitForWord),
        Step::MakeBucket
        | Step::PutScript
        | Step::GiveAddress
        | Step::GiveKeys
        | Step::WaitForTicket
        | Step::BackUp
        | Step::Look
        | Step::LookAgain
        | Step::CloseDoor
        | Step::OpenDoor
        | Step::TakeAddress
        | Step::RemoveScript
        | Step::RemoveBucket
        | Step::WaitForWord
        | Step::MoveOver => {}
    }
    let mut left = steps(kind).iter().skip_while(|other| **other != step);
    left.next();
    left.next().copied()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Operation {
    pub kind: Kind,
    pub step: Step,
    pub state: State,
    /// Of this step, beginning with 0: how often it was not ready.
    pub looks: u32,
    /// And how often the platform did not answer.
    pub faults: u32,
    pub begun_at: Timestamp,
    /// Why it last waited, as a short word, or `None` when the last step worked.
    pub last_fault: Option<String>,
}

fn is_wait(step: Step) -> bool {
    matches!(step, Step::WaitForTicket | Step::WaitForWord)
}

impl Operation {
    pub fn begin(kind: Kind, now: Timestamp) -> Self {
        let first = steps(&kind).first().copied();
        Self {
            step: first.unwrap_or(Step::Look),
            kind,
            state: State::Running,
            looks: 0,
            faults: 0,
            begun_at: now,
            last_fault: None,
        }
    }

    pub(crate) fn go_to(&mut self, step: Option<Step>) {
        self.looks = 0;
        self.faults = 0;
        match step {
            Some(step) => {
                self.step = step;
                self.state = if is_wait(step) {
                    State::Waiting
                } else {
                    State::Running
                };
            }
            None => self.state = State::Done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Timestamp = Timestamp::UNIX_EPOCH;

    fn release(text: &str) -> Release {
        Release::parse(text).unwrap()
    }

    #[test]
    fn every_kind_has_steps_and_ends() {
        let release = release("1.0.0");
        let kinds = [
            Kind::Create,
            Kind::Upgrade {
                to: release.clone(),
            },
            Kind::RollBack { to: release },
            Kind::Suspend,
            Kind::Resume,
            Kind::Delete,
            Kind::MoveIn,
        ];
        for kind in kinds {
            let mut operation = Operation::begin(kind, NOW);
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
            to: release("1.0.0"),
        };
        assert_eq!(next(&kind, Step::PutBack), Some(Step::LookAgain));
        assert_eq!(next(&kind, Step::LookAgain), None);
    }

    #[test]
    fn every_state_word_is_read_back() {
        for state in [
            State::Running,
            State::Done,
            State::Failed,
            State::NeedsPerson,
            State::Waiting,
        ] {
            assert_eq!(State::read(state.as_str()), Some(state));
        }
        assert_eq!(State::read("wait"), None);
    }

    #[test]
    fn every_step_word_is_read_back() {
        for step in [
            Step::MakeBucket,
            Step::PutScript,
            Step::GiveAddress,
            Step::GiveKeys,
            Step::BackUp,
            Step::Look,
            Step::PutBack,
            Step::LookAgain,
            Step::CloseDoor,
            Step::OpenDoor,
            Step::TakeAddress,
            Step::RemoveScript,
            Step::RemoveBucket,
            Step::WaitForTicket,
            Step::Rehearse,
            Step::PutNewer,
            Step::LookNewer,
            Step::WaitForWord,
            Step::MoveOver,
        ] {
            assert_eq!(Step::read(step.as_str()), Some(step));
        }
        assert_eq!(Step::read("wait"), None);
    }

    #[test]
    fn every_kind_word_is_read_back() {
        let release = release("1.2.3");
        for kind in [
            Kind::Create,
            Kind::Upgrade {
                to: release.clone(),
            },
            Kind::RollBack {
                to: release.clone(),
            },
            Kind::Suspend,
            Kind::Resume,
            Kind::Delete,
            Kind::MoveIn,
        ] {
            let stored = matches!(kind, Kind::Upgrade { .. } | Kind::RollBack { .. });
            let read = Kind::read(kind.as_str(), stored.then(|| release.clone()));
            assert_eq!(read, Some(kind));
        }
        assert_eq!(Kind::read("upgrade", None), None);
    }

    #[test]
    fn releases_compare_by_their_three_numbers() {
        let order = ["1.0.0", "1.9.0", "1.10.0", "2.0.0"];
        let parsed: Vec<_> = order.iter().map(|text| release(text)).collect();
        assert!(parsed.is_sorted_by(|one, next| one < next));
        assert_eq!(release("1.2.3").to_string(), "1.2.3");
        for text in [
            "", "1", "1.2", "1.2.3.4", "01.2.3", "1.02.3", "1.2.03", "a.b.c",
        ] {
            assert_eq!(Release::parse(text), None, "{text}");
        }
    }
}
