//! What staff write down about a client, and who of them reads it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Whom a note is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    /// Everyone who works with this client.
    AllStaff,
    /// Managers, and whoever teaches this client.
    Instructors,
    Managers,
}

/// What someone does with all clients of a studio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Nothing,
    /// They book for them, as the desk does.
    Desk,
    /// The same, and they hold the permission to read about health.
    Manager,
}

/// Someone who works here, or a program of theirs, as they stand to one client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reader {
    pub work: Work,
    /// The client comes to them, or came a moment ago.
    pub teaches_them: bool,
    pub is_program: bool,
}

impl Reader {
    fn is_manager(self) -> bool {
        self.work == Work::Manager
    }

    /// Whether anything about this client is for them.
    pub fn has_to_do_with_them(self) -> bool {
        self.work != Work::Nothing || self.teaches_them
    }

    /// What may be about someone's health. Never for a program, whoever let it in.
    pub fn may_read_sensitive(self) -> bool {
        !self.is_program && (self.is_manager() || self.teaches_them)
    }

    pub fn may_read(self, audience: Audience, sensitive: bool) -> bool {
        let is_for_them = match audience {
            Audience::AllStaff => self.has_to_do_with_them(),
            Audience::Instructors => self.is_manager() || self.teaches_them,
            Audience::Managers => self.is_manager(),
        };
        is_for_them && (!sensitive || self.may_read_sensitive())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOBODY: Reader = Reader {
        work: Work::Nothing,
        teaches_them: false,
        is_program: false,
    };

    const ALL: [Audience; 3] = [
        Audience::AllStaff,
        Audience::Instructors,
        Audience::Managers,
    ];

    fn reads(reader: Reader) -> [[bool; 3]; 2] {
        [false, true].map(|sensitive| ALL.map(|audience| reader.may_read(audience, sensitive)))
    }

    #[test]
    fn each_reads_what_is_for_them() {
        let desk = Reader {
            work: Work::Desk,
            ..NOBODY
        };
        assert_eq!(reads(desk), [[true, false, false], [false; 3]]);
        let manager = Reader {
            work: Work::Manager,
            ..NOBODY
        };
        assert_eq!(reads(manager), [[true; 3], [true; 3]]);
        let instructor = Reader {
            teaches_them: true,
            ..NOBODY
        };
        assert_eq!(reads(instructor), [[true, true, false]; 2]);
        assert_eq!(reads(NOBODY), [[false; 3]; 2]);
    }

    #[test]
    fn a_program_reads_nothing_sensitive() {
        let program = Reader {
            work: Work::Manager,
            teaches_them: true,
            is_program: true,
        };
        assert_eq!(reads(program), [[true; 3], [false; 3]]);
    }
}
