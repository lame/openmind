//! The apps that the company connected.

use jiff::Timestamp;
use openmind_core::id::{Connection, Id, Person, Session};
use openmind_core::linked::{LinkState, LinkTrouble, LinkVia, LinkedApp};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::linked::OutsideAccount;
use openmind_ports::repos::linked::{CalendarLink, CalendarLinkRepo, LinkRow, LinkedRepo};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, maybe_at, maybe_json, maybe_parsed, maybe_time, number, parsed,
    time, word,
};

/// The database says what service it is and whose, and not what for.
const PERSONAL: LinkedApp = LinkedApp::GoogleCalendar;

fn service(app: LinkedApp) -> Result<SqlValue, DbFault> {
    word(match app {
        LinkedApp::OwnCalendar => &PERSONAL,
        LinkedApp::GoogleCalendar | LinkedApp::GoogleDrive | LinkedApp::Mailchimp => &app,
    })
}

fn link(row: &dyn Row) -> Result<LinkRow, DbFault> {
    let person = maybe_parsed(row, "person_id")?;
    let app = chosen(row, "service")?;
    Ok(LinkRow {
        id: parsed(row, "connection_id")?,
        app: if person.is_some() && app == PERSONAL {
            LinkedApp::OwnCalendar
        } else {
            app
        },
        person,
        version: number(row, "app_version")?,
        account: OutsideAccount {
            id: row.text("outside_account")?,
            name: row.text("outside_name")?,
        },
        via: chosen(row, "via").ok(),
        place: row.maybe_text("outside_place")?,
        sealed: row.maybe_text("credentials_sealed")?,
        // A newer program may have written a word that this one does not know. That must not hide
        // the other apps.
        state: chosen(row, "state").unwrap_or(LinkState::NeedsSignIn),
        last_ok_at: maybe_time(row, "last_ok_at")?,
        trouble: maybe_json(row, "last_fault_json").unwrap_or(Some(LinkTrouble::OurFault)),
    })
}

/// The words of all apps, as a list for `json_each`.
fn apps() -> Result<SqlValue, DbFault> {
    as_json(&LinkedApp::ALL)
}

impl<S: Sql> LinkedRepo for SqlRepos<'_, S> {
    fn links(&self) -> Result<Vec<LinkRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM connections
             WHERE service IN (SELECT value FROM json_each(?)) AND state <> 'removed'
             ORDER BY connection_id",
            &[apps()?],
            link,
        )
    }

    fn link(&self, id: &Id<Connection>) -> Result<Option<LinkRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM connections
             WHERE service IN (SELECT value FROM json_each(?)) AND connection_id = ?",
            &[apps()?, id.as_str().into()],
            link,
        )?;
        Ok(first(found))
    }

    fn link_to(
        &self,
        app: LinkedApp,
        account: &str,
        person: Option<&Id<Person>>,
    ) -> Result<Option<LinkRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM connections
             WHERE service = ? AND outside_account = ? AND person_id IS ?
             ORDER BY state = 'removed', rowid DESC LIMIT 1",
            &[service(app)?, account.into(), person.map(Id::as_str).into()],
            link,
        )?;
        Ok(first(found))
    }

    fn ending_links(&self) -> Result<Vec<LinkRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM connections
             WHERE service IN (SELECT value FROM json_each(?)) AND state = 'removed' AND credentials_sealed IS NOT NULL
             ORDER BY connection_id",
            &[apps()?],
            link,
        )
    }

    fn keep_link(&self, row: &LinkRow, now: Timestamp) -> Result<(), DbFault> {
        let trouble = match &row.trouble {
            Some(trouble) => as_json(trouble)?,
            None => SqlValue::Null,
        };
        let via = row.via;
        self.0.run(
            "INSERT INTO connections (connection_id, service, person_id, app_version, outside_account, outside_name,
               outside_place, credentials_sealed, via, state, switches_json, last_ok_at,
               last_fault_json, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '{}', ?, ?, ?)
             ON CONFLICT (connection_id) DO UPDATE SET
               app_version = excluded.app_version, outside_name = excluded.outside_name,
               outside_place = excluded.outside_place,
               credentials_sealed = excluded.credentials_sealed, via = coalesce(?, via), state = excluded.state,
               last_ok_at = excluded.last_ok_at, last_fault_json = excluded.last_fault_json",
            &[
                row.id.as_str().into(),
                service(row.app)?,
                row.person.as_ref().map(Id::as_str).into(),
                i64::from(row.version).into(),
                row.account.id.as_str().into(),
                row.account.name.as_str().into(),
                row.place.as_deref().into(),
                row.sealed.as_deref().into(),
                word(&via.unwrap_or(LinkVia::OwnApp))?,
                word(&row.state)?,
                maybe_at(row.last_ok_at),
                trouble,
                at(now),
                match &via {
                    Some(via) => word(via)?,
                    None => SqlValue::Null,
                },
            ],
        )?;
        Ok(())
    }
}

impl<S: Sql> CalendarLinkRepo for SqlRepos<'_, S> {
    fn in_calendar(
        &self,
        id: &Id<Connection>,
        now: Timestamp,
    ) -> Result<Vec<CalendarLink>, DbFault> {
        self.0.rows(
            "SELECT session_id, outside_event, content_hash, ends_at, refused_at FROM calendar_links
             WHERE connection_id = ? AND ends_at > ? ORDER BY ends_at, session_id",
            &[id.as_str().into(), at(now)],
            |row| {
                Ok(CalendarLink {
                    session: parsed(row, "session_id")?,
                    event: row.text("outside_event")?,
                    content_hash: row.text("content_hash")?,
                    ends_at: time(row, "ends_at")?,
                    refused_at: maybe_time(row, "refused_at")?,
                })
            },
        )
    }

    fn put_in_calendar(&self, id: &Id<Connection>, link: &CalendarLink) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO calendar_links
               (connection_id, session_id, outside_event, content_hash, ends_at, refused_at)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT (connection_id, session_id) DO UPDATE SET
               outside_event = excluded.outside_event, content_hash = excluded.content_hash,
               ends_at = excluded.ends_at, refused_at = excluded.refused_at",
            &[
                id.as_str().into(),
                link.session.as_str().into(),
                link.event.as_str().into(),
                link.content_hash.as_str().into(),
                at(link.ends_at),
                maybe_at(link.refused_at),
            ],
        )?;
        Ok(())
    }

    fn out_of_calendar(&self, id: &Id<Connection>, session: &Id<Session>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM calendar_links WHERE connection_id = ? AND session_id = ?",
            &[id.as_str().into(), session.as_str().into()],
        )?;
        Ok(())
    }

    fn forget_calendar(&self, id: &Id<Connection>, over_by: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM calendar_links WHERE connection_id = ? AND ends_at <= ?",
            &[id.as_str().into(), at(over_by)],
        )?;
        Ok(())
    }
}
