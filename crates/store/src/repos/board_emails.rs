//! Which emails about the board someone wants.

use openmind_core::id::{Id, Person};
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::board_emails::{BoardEmailRepo, BoardEmails};

use super::SqlRepos;
use crate::columns::first;

const ALL: BoardEmails = BoardEmails {
    own: true,
    team: true,
};

impl<S: Sql> BoardEmailRepo for SqlRepos<'_, S> {
    fn of(&self, person: &Id<Person>) -> Result<BoardEmails, DbFault> {
        let found = self.0.rows(
            "SELECT own, team FROM board_emails WHERE person_id = ?",
            &[person.as_str().into()],
            |row| {
                Ok(BoardEmails {
                    own: row.int("own")? == 1,
                    team: row.int("team")? == 1,
                })
            },
        )?;
        Ok(first(found).unwrap_or(ALL))
    }

    fn set(&self, person: &Id<Person>, wants: BoardEmails) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO board_emails (person_id, own, team) VALUES (?, ?, ?)
             ON CONFLICT (person_id) DO UPDATE SET own = excluded.own, team = excluded.team",
            &[
                person.as_str().into(),
                i64::from(wants.own).into(),
                i64::from(wants.team).into(),
            ],
        )?;
        Ok(())
    }
}
