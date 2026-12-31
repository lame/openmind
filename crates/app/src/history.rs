//! What happened with a client, for staff.

use jiff::SignedDuration;
use openmind_contract::history::{ClientHistory, GetClientHistory, HistoryLine, HistorySession};
use openmind_core::access::{ApiScope, Need, Permission};
use openmind_core::id::Id;
use openmind_core::sign_in::after;
use openmind_ports::repos::Repos;
use openmind_ports::repos::history::HistoryRow;

use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::people::known;

const PAGE: u32 = 50;

fn line(row: HistoryRow) -> HistoryLine {
    HistoryLine {
        at: row.at,
        what: row.what,
        by: row.by,
        by_program: row.by_program,
        session: row.session.map(|session| HistorySession {
            service_id: session.service,
            starts_at: session.starts_at,
            time_zone: session.zone.name().to_owned(),
        }),
    }
}

impl Query for GetClientHistory {
    type Answer = ClientHistory;
    const FACTS: Facts = Facts {
        name: "get_client_history",
        path: "/api/v1/people/history",
        title: "What happened with a client",
        description: "One list of what was changed, booked, bought and sent, the newest first. It names no notes and no sign-ins.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            before: None,
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleView)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ClientHistory, Stop> {
        let person = known(&self.person_id, repos)?.id;
        // What happens at this very moment is part of it.
        let before = self
            .before
            .unwrap_or_else(|| after(ask.now, SignedDuration::from_secs(1)));
        let rows = repos.history().history(&person, before, PAGE)?;
        let is_full = u32::try_from(rows.len()).is_ok_and(|found| found >= PAGE);
        Ok(ClientHistory {
            next: rows.last().filter(|_| is_full).map(|row| row.at),
            items: rows.into_iter().map(line).collect(),
        })
    }
}
