//! The way back to before the steps of a newer release: `docs/design/03-data-model.md`.

use std::fmt;

use jiff::Timestamp;
use openmind_contract::upkeep::WayBack;
use openmind_ports::backups::Archive;
use openmind_ports::database::{Database, DbFault, Sql};
use openmind_ports::moments::Moments;
use openmind_ports::service::ServiceFault;

use crate::migrations::seen;

/// One object for each pair of steps before and after, which are its name. So a try that is repeated
/// writes over the one before it. Only the database that wrote them understands them: a move leaves
/// them behind.
pub const FOLDER: &str = "upgrades/";

/// Why no way back was kept. Then no step may run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoWayBack {
    Db(DbFault),
    Bucket(ServiceFault),
}

impl fmt::Display for NoWayBack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Db(fault) => write!(f, "no way back could be kept: {fault}"),
            Self::Bucket(fault) => write!(f, "no way back could be kept: {fault}"),
        }
    }
}

impl std::error::Error for NoWayBack {}

impl From<DbFault> for NoWayBack {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

impl From<ServiceFault> for NoWayBack {
    fn from(fault: ServiceFault) -> Self {
        Self::Bucket(fault)
    }
}

/// The release that is about to run, how many steps it knows, and what it finds.
#[derive(Clone, Copy, Debug)]
pub struct Next<'a> {
    pub release: Option<&'a str>,
    pub steps: usize,
    /// Of the company, if the database belongs to one.
    pub newest_event: Option<i64>,
}

/// Writes down where the database is now, in the bucket. Nothing may change it meanwhile.
pub async fn keep(
    (moments, archive): (&dyn Moments, &dyn Archive),
    database: &impl Database,
    next: Next<'_>,
    now: Timestamp,
) -> Result<WayBack, NoWayBack> {
    let steps_before = seen(database)?;
    let bookmark = moments.current().await?;
    let way_back = WayBack {
        bookmark: bookmark.0,
        at_ms: now.as_millisecond(),
        release: next.release.map(str::to_owned),
        steps_before: small(steps_before),
        steps_after: small(next.steps),
        newest_event: next.newest_event,
    };
    let bytes = serde_json::to_vec(&way_back).map_err(|_| DbFault::TooLarge)?;
    let name = name_of(way_back.steps_before, way_back.steps_after);
    archive.put(&name, bytes).await?;
    Ok(way_back)
}

/// The one from before the last steps that ran, in a database that has seen `steps`. One whose steps
/// failed changed nothing, so it is none.
pub async fn of_last_change(
    archive: &dyn Archive,
    steps: usize,
) -> Result<Option<WayBack>, ServiceFault> {
    let names = archive.names(FOLDER).await?;
    let ran = names.iter().filter_map(|name| steps_of(name));
    let Some((before, after)) = ran.filter(|(_, after)| *after <= small(steps)).max() else {
        return Ok(None);
    };
    let bytes = archive.get(&name_of(before, after)).await?;
    Ok(bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok()))
}

fn name_of(before: u32, after: u32) -> String {
    format!("{FOLDER}{before:05}-{after:05}.json")
}

fn steps_of(name: &str) -> Option<(u32, u32)> {
    let steps = name.strip_prefix(FOLDER)?.strip_suffix(".json")?;
    let (before, after) = steps.split_once('-')?;
    Some((before.parse().ok()?, after.parse().ok()?))
}

fn small(steps: usize) -> u32 {
    u32::try_from(steps).unwrap_or(u32::MAX)
}

/// The last event of a company.
pub fn newest_event(database: &impl Database) -> Result<Option<i64>, DbFault> {
    let newest = "SELECT max(seq) AS seq FROM events";
    let found = database.look(|tx| tx.rows(newest, &[], |row| row.maybe_int("seq")))?;
    Ok(found.into_iter().next().flatten())
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use futures_util::FutureExt;
    use openmind_ports::moments::Bookmark;
    use openmind_testkit::archive::Shelf;
    use openmind_testkit::sqlite::Sqlite;

    use super::*;
    use crate::migrations::{ALL, migrate};

    struct Told(Result<Bookmark, DbFault>);

    #[async_trait(?Send)]
    impl Moments for Told {
        async fn current(&self) -> Result<Bookmark, DbFault> {
            self.0.clone()
        }
    }

    const NEXT: Next<'_> = Next {
        release: Some("0.2.0"),
        steps: 5,
        newest_event: Some(41),
    };

    fn at(ms: i64) -> Timestamp {
        Timestamp::from_millisecond(ms).unwrap()
    }

    fn told(bookmark: &str) -> Told {
        Told(Ok(Bookmark(bookmark.to_owned())))
    }

    fn with_two_steps() -> Sqlite {
        let database = Sqlite::new().unwrap();
        migrate(&database, &ALL[..2], at(0)).unwrap();
        database
    }

    #[test]
    fn it_says_where_the_database_was_and_what_was_about_to_run() {
        let (shelf, database) = (Shelf::default(), with_two_steps());
        let shown = |steps| of_last_change(&shelf, steps).now_or_never().unwrap();
        assert_eq!(shown(5), Ok(None));
        for (bookmark, ms, steps) in [("first", 900, 5), ("again", 1_000, 5), ("failed", 2_000, 9)]
        {
            let next = Next { steps, ..NEXT };
            keep((&told(bookmark), &shelf), &database, next, at(ms))
                .now_or_never()
                .unwrap()
                .unwrap();
        }
        assert_eq!(shelf.kept.borrow().len(), 2, "a repeated try has one");
        assert_eq!(shown(2), Ok(None), "no step ran yet");
        let expected = WayBack {
            bookmark: "again".to_owned(),
            at_ms: 1_000,
            release: Some("0.2.0".to_owned()),
            steps_before: 2,
            steps_after: 5,
            newest_event: Some(41),
        };
        assert_eq!(shown(5), Ok(Some(expected)));
    }

    #[test]
    fn nothing_is_kept_without_a_bookmark_or_a_bucket() {
        let (shelf, database) = (Shelf::default(), with_two_steps());
        let silent = Told(Err(DbFault::Unavailable));
        let went = keep((&silent, &shelf), &database, NEXT, at(0)).now_or_never();
        assert_eq!(went, Some(Err(NoWayBack::Db(DbFault::Unavailable))));
        shelf.fails_after.set(Some(0));
        let went = keep((&told("here"), &shelf), &database, NEXT, at(0)).now_or_never();
        assert!(matches!(went, Some(Err(NoWayBack::Bucket(_)))));
        assert!(shelf.kept.borrow().is_empty());
    }

    #[test]
    fn the_newest_event_is_the_last_of_the_company() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, at(0)).unwrap();
        assert_eq!(newest_event(&database), Ok(None));
    }
}
