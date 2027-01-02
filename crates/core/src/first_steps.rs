//! What a new studio sets up before it opens, part by part. Each part is its own small form, saved by
//! itself, so what is done is read from the studio and never noted a second time.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A part of the set-up.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Address,
    Rooms,
    /// What is taught: the kinds of classes and private sessions.
    Services,
    Team,
    Prices,
    /// How a private session is booked.
    PrivateSessions,
    Timetable,
    /// When clients can book and cancel.
    Rules,
    /// A waiver, or what a new client is asked.
    Forms,
    /// Taking cards.
    Cards,
    Look,
    /// Those the studio has already.
    Clients,
    /// Clients can book from then on.
    Opening,
}

impl Part {
    /// In the order in which each has what it needs.
    pub const ALL: [Self; 13] = [
        Self::Address,
        Self::Rooms,
        Self::Services,
        Self::Team,
        Self::Prices,
        Self::PrivateSessions,
        Self::Timetable,
        Self::Rules,
        Self::Forms,
        Self::Cards,
        Self::Look,
        Self::Clients,
        Self::Opening,
    ];

    /// Every other part can be left out by a studio that does not need it.
    pub fn can_be_left_out(self) -> bool {
        self != Self::Opening
    }

    /// The part that has to be there before this one can be filled in.
    pub fn after(self) -> Option<Self> {
        match self {
            Self::Rooms => Some(Self::Address),
            Self::PrivateSessions => Some(Self::Prices),
            Self::Timetable => Some(Self::Services),
            Self::Address
            | Self::Services
            | Self::Team
            | Self::Prices
            | Self::Rules
            | Self::Forms
            | Self::Cards
            | Self::Look
            | Self::Clients
            | Self::Opening => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Open,
    Done,
    /// Someone said that this studio does not need it. It can be taken up again.
    LeftOut,
}

/// What kinds of sessions the studios that are not closed hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Holds {
    pub classes: bool,
    pub private: bool,
}

/// The parts that this company has, in order, and how each stands. What is there counts as done, also
/// when it was left out before.
pub fn standing(holds: Holds, done: &[Part], left_out: &[Part]) -> Vec<(Part, Standing)> {
    let has = |part: &Part| match part {
        Part::Timetable => holds.classes,
        Part::PrivateSessions => holds.private,
        Part::Address
        | Part::Rooms
        | Part::Services
        | Part::Team
        | Part::Prices
        | Part::Rules
        | Part::Forms
        | Part::Cards
        | Part::Look
        | Part::Clients
        | Part::Opening => true,
    };
    let stands = |part: Part| {
        if done.contains(&part) {
            Standing::Done
        } else if left_out.contains(&part) {
            Standing::LeftOut
        } else {
            Standing::Open
        }
    };
    let parts = Part::ALL.into_iter().filter(has);
    parts.map(|part| (part, stands(part))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTH: Holds = Holds {
        classes: true,
        private: true,
    };

    #[test]
    fn what_is_there_is_done_also_if_it_was_left_out_before() {
        let all = standing(BOTH, &[Part::Rooms], &[Part::Rooms, Part::Look]);
        let of = |part| all.iter().find(|(one, _)| *one == part).unwrap().1;
        assert_eq!(all.len(), Part::ALL.len());
        assert_eq!(of(Part::Rooms), Standing::Done);
        assert_eq!(of(Part::Look), Standing::LeftOut);
        assert_eq!(of(Part::Address), Standing::Open);
    }

    #[test]
    fn a_studio_is_only_asked_for_what_it_holds() {
        let parts = |holds| -> Vec<Part> {
            let all = standing(holds, &[], &[]).into_iter();
            all.map(|(part, _)| part).collect()
        };
        let alone = parts(Holds {
            classes: false,
            private: true,
        });
        assert!(!alone.contains(&Part::Timetable) && alone.contains(&Part::PrivateSessions));
        let groups = parts(Holds {
            classes: true,
            private: false,
        });
        assert!(groups.contains(&Part::Timetable) && !groups.contains(&Part::PrivateSessions));
    }

    #[test]
    fn a_part_comes_after_the_one_it_needs() {
        let place = |part| Part::ALL.iter().position(|one| *one == part);
        for part in Part::ALL {
            if let Some(before) = part.after() {
                assert!(place(before) < place(part), "{part:?}");
            }
        }
    }
}
