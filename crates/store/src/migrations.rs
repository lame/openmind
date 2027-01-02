//! Numbered, once-only steps that bring a database to the shape this release expects.

use std::fmt::{self, Write};

use jiff::Timestamp;
use openmind_ports::database::{Database, DbFault, Sql};
use sha2::{Digest, Sha256};

use crate::ledger;

/// One step. Its text never changes after a release, which its hash proves.
#[derive(Clone, Copy, Debug)]
pub struct Migration {
    pub name: &'static str,
    pub sql: &'static str,
}

/// All steps, in order. The first has version 1.
pub const ALL: &[Migration] = &[
    Migration {
        name: "company_people_engine",
        sql: include_str!("../migrations/0001_company_people_engine.sql"),
    },
    Migration {
        name: "sign_in",
        sql: include_str!("../migrations/0002_sign_in.sql"),
    },
    Migration {
        name: "client_levels",
        sql: include_str!("../migrations/0003_client_levels.sql"),
    },
    Migration {
        name: "places_and_services",
        sql: include_str!("../migrations/0004_places_and_services.sql"),
    },
    Migration {
        name: "directory",
        sql: include_str!("../migrations/0005_directory.sql"),
    },
    Migration {
        name: "marketing",
        sql: include_str!("../migrations/0006_marketing.sql"),
    },
    Migration {
        name: "links_and_tests",
        sql: include_str!("../migrations/0007_links_and_tests.sql"),
    },
    Migration {
        name: "media",
        sql: include_str!("../migrations/0008_media.sql"),
    },
    Migration {
        name: "schedule",
        sql: include_str!("../migrations/0009_schedule.sql"),
    },
    Migration {
        name: "clips",
        sql: include_str!("../migrations/0010_clips.sql"),
    },
    Migration {
        name: "agents",
        sql: include_str!("../migrations/0011_agents.sql"),
    },
    Migration {
        name: "backups",
        sql: include_str!("../migrations/0012_backups.sql"),
    },
    Migration {
        name: "books",
        sql: include_str!("../migrations/0013_books.sql"),
    },
    Migration {
        name: "bookings",
        sql: include_str!("../migrations/0014_bookings.sql"),
    },
    Migration {
        name: "sold_products",
        sql: include_str!("../migrations/0019_sold_products.sql"),
    },
    Migration {
        name: "waiting_and_earned",
        sql: include_str!("../migrations/0020_waiting_and_earned.sql"),
    },
    Migration {
        name: "private_sessions",
        sql: include_str!("../migrations/0021_private_sessions.sql"),
    },
    Migration {
        name: "pass_freezes",
        sql: include_str!("../migrations/0022_pass_freezes.sql"),
    },
    Migration {
        name: "payments",
        sql: include_str!("../migrations/0023_payments.sql"),
    },
    Migration {
        name: "requests",
        sql: include_str!("../migrations/0024_requests.sql"),
    },
    Migration {
        name: "standing_times",
        sql: include_str!("../migrations/0026_standing_times.sql"),
    },
    Migration {
        name: "memberships",
        sql: include_str!("../migrations/0025_memberships.sql"),
    },
    Migration {
        name: "client_places",
        sql: include_str!("../migrations/0027_client_places.sql"),
    },
    Migration {
        name: "forms",
        sql: include_str!("../migrations/0028_forms.sql"),
    },
    Migration {
        name: "plan_arrivals",
        sql: include_str!("../migrations/0027_plan_arrivals.sql"),
    },
    Migration {
        name: "courses",
        sql: include_str!("../migrations/0035_courses.sql"),
    },
    Migration {
        name: "connections",
        sql: include_str!("../migrations/0029_connections.sql"),
    },
    Migration {
        name: "sent_back",
        sql: include_str!("../migrations/0030_sent_back.sql"),
    },
    Migration {
        name: "booking_news",
        sql: include_str!("../migrations/0036_booking_news.sql"),
    },
    Migration {
        name: "saved_cards",
        sql: include_str!("../migrations/0031_saved_cards.sql"),
    },
    Migration {
        name: "feeds",
        sql: include_str!("../migrations/0037_feeds.sql"),
    },
    Migration {
        name: "moving_tests",
        sql: include_str!("../migrations/0038_moving_tests.sql"),
    },
    Migration {
        name: "balance",
        sql: include_str!("../migrations/0039_balance.sql"),
    },
    Migration {
        name: "discounts",
        sql: include_str!("../migrations/0040_discounts.sql"),
    },
    Migration {
        name: "campaigns",
        sql: include_str!("../migrations/0041_campaigns.sql"),
    },
    Migration {
        name: "credit",
        sql: include_str!("../migrations/0042_credit.sql"),
    },
    Migration {
        name: "media_tags",
        sql: include_str!("../migrations/0045_media_tags.sql"),
    },
    Migration {
        name: "book_checks",
        sql: include_str!("../migrations/0046_book_checks.sql"),
    },
    Migration {
        name: "codes_in_plans",
        sql: include_str!("../migrations/0047_codes_in_plans.sql"),
    },
    Migration {
        name: "sites",
        sql: include_str!("../migrations/0050_sites.sql"),
    },
    Migration {
        name: "site_sessions",
        sql: include_str!("../migrations/0051_site_sessions.sql"),
    },
    Migration {
        name: "board",
        sql: include_str!("../migrations/0043_board.sql"),
    },
    Migration {
        name: "time_cards",
        sql: include_str!("../migrations/0044_time_cards.sql"),
    },
    Migration {
        name: "appointment_bills",
        sql: include_str!("../migrations/0048_appointment_bills.sql"),
    },
    Migration {
        name: "variables",
        sql: include_str!("../migrations/0055_variables.sql"),
    },
    Migration {
        name: "flags",
        sql: include_str!("../migrations/0060_flags.sql"),
    },
    Migration {
        name: "flag_plans",
        sql: include_str!("../migrations/0061_flag_plans.sql"),
    },
    Migration {
        name: "referrals",
        sql: include_str!("../migrations/0090_referrals.sql"),
    },
    Migration {
        name: "site_orders",
        sql: include_str!("../migrations/0052_site_orders.sql"),
    },
    Migration {
        name: "box",
        sql: include_str!("../migrations/0053_box.sql"),
    },
    Migration {
        name: "imports",
        sql: include_str!("../migrations/0080_imports.sql"),
    },
    Migration {
        name: "linked_apps",
        sql: include_str!("../migrations/0070_linked_apps.sql"),
    },
    Migration {
        name: "audiences",
        sql: include_str!("../migrations/0071_audiences.sql"),
    },
    Migration {
        name: "folder_files",
        sql: include_str!("../migrations/0072_folder_files.sql"),
    },
    Migration {
        name: "flag_tests",
        sql: include_str!("../migrations/0062_flag_tests.sql"),
    },
    Migration {
        name: "substitutes",
        sql: include_str!("../migrations/0095_substitutes.sql"),
    },
    Migration {
        name: "exports",
        sql: include_str!("../migrations/0081_exports.sql"),
    },
    Migration {
        name: "import_speed",
        sql: include_str!("../migrations/0082_import_speed.sql"),
    },
    Migration {
        name: "returned_mail",
        sql: include_str!("../migrations/0091_returned_mail.sql"),
    },
    Migration {
        name: "fees",
        sql: include_str!("../migrations/0100_fees.sql"),
    },
    Migration {
        name: "card_readers",
        sql: include_str!("../migrations/0101_card_readers.sql"),
    },
    Migration {
        name: "site_keys",
        sql: include_str!("../migrations/0054_site_keys.sql"),
    },
    Migration {
        name: "texts",
        sql: include_str!("../migrations/0096_texts.sql"),
    },
    Migration {
        name: "reports",
        sql: include_str!("../migrations/0091_reports.sql"),
    },
    Migration {
        name: "report_sales",
        sql: include_str!("../migrations/0092_report_sales.sql"),
    },
    Migration {
        name: "pay",
        sql: include_str!("../migrations/0125_pay.sql"),
    },
    Migration {
        name: "lines",
        sql: include_str!("../migrations/0110_lines.sql"),
    },
    Migration {
        name: "practice",
        sql: include_str!("../migrations/0111_practice.sql"),
    },
    Migration {
        name: "card_asks",
        sql: include_str!("../migrations/0083_card_asks.sql"),
    },
    Migration {
        name: "notes",
        sql: include_str!("../migrations/0084_notes.sql"),
    },
    Migration {
        name: "joining",
        sql: include_str!("../migrations/0085_joining.sql"),
    },
    Migration {
        name: "direct",
        sql: include_str!("../migrations/0086_direct.sql"),
    },
    Migration {
        name: "expenses",
        sql: include_str!("../migrations/0126_expenses.sql"),
    },
    Migration {
        name: "auto_emails",
        sql: include_str!("../migrations/0092_auto_emails.sql"),
    },
    Migration {
        name: "auto_email_answers",
        sql: include_str!("../migrations/0093_auto_email_answers.sql"),
    },
    Migration {
        name: "try_outs",
        sql: include_str!("../migrations/0130_try_outs.sql"),
    },
    Migration {
        name: "site_rebuilds",
        sql: include_str!("../migrations/0131_site_rebuilds.sql"),
    },
    Migration {
        name: "webhook_targets",
        sql: include_str!("../migrations/0132_webhook_targets.sql"),
    },
    Migration {
        name: "videos",
        sql: include_str!("../migrations/0140_videos.sql"),
    },
    Migration {
        name: "live",
        sql: include_str!("../migrations/0141_live.sql"),
    },
    Migration {
        name: "openid",
        sql: include_str!("../migrations/0150_openid.sql"),
    },
    Migration {
        name: "accounts",
        sql: include_str!("../migrations/0151_accounts.sql"),
    },
    Migration {
        name: "postponed_tasks",
        sql: include_str!("../migrations/0155_postponed_tasks.sql"),
    },
    Migration {
        name: "time_to_the_minute",
        sql: include_str!("../migrations/0156_time_to_the_minute.sql"),
    },
    Migration {
        name: "board_emails",
        sql: include_str!("../migrations/0157_board_emails.sql"),
    },
    Migration {
        name: "own_calendars",
        sql: include_str!("../migrations/0158_own_calendars.sql"),
    },
    Migration {
        name: "try_out_cards",
        sql: include_str!("../migrations/0133_try_out_cards.sql"),
    },
    Migration {
        name: "moves",
        sql: include_str!("../migrations/0135_moves.sql"),
    },
    Migration {
        name: "email_pictures",
        sql: include_str!("../migrations/0170_email_pictures.sql"),
    },
    Migration {
        name: "old_notices",
        sql: include_str!("../migrations/0185_old_notices.sql"),
    },
    Migration {
        name: "old_answers",
        sql: include_str!("../migrations/0186_old_answers.sql"),
    },
    Migration {
        name: "box_bills",
        sql: include_str!("../migrations/0175_box_bills.sql"),
    },
    Migration {
        name: "box_networks",
        sql: include_str!("../migrations/0176_box_networks.sql"),
    },
    Migration {
        name: "older_browsers",
        sql: include_str!("../migrations/0190_older_browsers.sql"),
    },
    Migration {
        name: "restores",
        sql: include_str!("../migrations/0200_restores.sql"),
    },
    Migration {
        name: "disputes",
        sql: include_str!("../migrations/0210_disputes.sql"),
    },
    Migration {
        name: "who_opens",
        sql: include_str!("../migrations/0205_who_opens.sql"),
    },
    Migration {
        name: "tries_by_network",
        sql: include_str!("../migrations/0215_tries_by_network.sql"),
    },
    Migration {
        name: "erasures",
        sql: include_str!("../migrations/0180_erasures.sql"),
    },
    Migration {
        name: "next_authenticator",
        sql: include_str!("../migrations/0195_next_authenticator.sql"),
    },
    Migration {
        name: "replaced_lines",
        sql: include_str!("../migrations/0230_replaced_lines.sql"),
    },
    Migration {
        name: "service_troubles",
        sql: include_str!("../migrations/0245_service_troubles.sql"),
    },
    Migration {
        name: "short_reads",
        sql: include_str!("../migrations/0240_short_reads.sql"),
    },
    Migration {
        name: "own_address",
        sql: include_str!("../migrations/0260_own_address.sql"),
    },
    Migration {
        name: "favorites",
        sql: include_str!("../migrations/0265_favorites.sql"),
    },
    Migration {
        name: "kept_steps",
        sql: include_str!("../migrations/0267_kept_steps.sql"),
    },
    Migration {
        name: "desk_computers",
        sql: include_str!("../migrations/0270_desk_computers.sql"),
    },
    Migration {
        name: "person_photos",
        sql: include_str!("../migrations/0269_person_photos.sql"),
    },
    Migration {
        name: "form_pages",
        sql: include_str!("../migrations/0275_form_pages.sql"),
    },
    Migration {
        name: "own_check_ins",
        sql: include_str!("../migrations/0280_own_check_ins.sql"),
    },
];

/// The fewest steps a release must know to work with a database of this release. New steps leave it
/// alone. Raise it only when a step takes away or changes something an older release reads, which
/// comes at least one release after the last code that read it.
///
/// It is the count of [`ALL`] when the steps were first written down for a release. A release before
/// the move tables must not open this database, or it would wake an instance that a move shut.
pub const READABLE_FROM: i64 = 103;

const STEPS_TABLE: &str = "
CREATE TABLE IF NOT EXISTS schema_steps (
  version INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  sha256 TEXT NOT NULL,
  applied_at INTEGER NOT NULL
) STRICT;
";

const READERS_TABLE: &str = "
CREATE TABLE IF NOT EXISTS schema_readers (
  only_one INTEGER PRIMARY KEY CHECK (only_one = 1),
  oldest_step INTEGER NOT NULL CHECK (oldest_step > 0)
) STRICT;
";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MigrateFault {
    /// The database was written by a newer release than this one.
    NewerDatabase {
        version: i64,
    },
    /// A step that ran here is not the one in this release.
    ChangedStep {
        version: i64,
    },
    /// A step failed. The database is as it was before the first one.
    Failed {
        version: i64,
        fault: DbFault,
    },
    Db(DbFault),
    /// It holds something, and nobody has kept a way back yet. The database is unchanged.
    NeedsWayBack,
}

/// Whether there is a way back to before the steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Before {
    /// Nobody has looked. Then only a new database gets steps.
    Unknown,
    /// It was kept by [`crate::way_back::keep`].
    Kept,
}

impl fmt::Display for MigrateFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NewerDatabase { version } => {
                write!(
                    f,
                    "the database has step {version}, which this release lacks"
                )
            }
            Self::ChangedStep { version } => write!(f, "step {version} is not the one that ran"),
            Self::Failed { version, fault } => write!(f, "step {version} failed: {fault}"),
            Self::Db(fault) => fault.fmt(f),
            Self::NeedsWayBack => f.write_str("no way back was kept before the steps"),
        }
    }
}

impl std::error::Error for MigrateFault {}

impl From<DbFault> for MigrateFault {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

/// The tables in which the steps are noted.
pub(crate) fn is_own(table: &str) -> bool {
    table == "schema_steps" || table == "schema_readers"
}

/// The steps that a database of this version has seen.
pub(crate) fn until(version: u32) -> Result<&'static [Migration], MigrateFault> {
    let steps = usize::try_from(version).unwrap_or(usize::MAX);
    let newer = MigrateFault::NewerDatabase {
        version: version.into(),
    };
    ALL.get(..steps).ok_or(newer)
}

/// Notes that these steps ran, where their tables came from elsewhere.
pub(crate) fn stand_at(tx: &impl Sql, steps: &[Migration], now: Timestamp) -> Result<(), DbFault> {
    tx.script(STEPS_TABLE)?;
    for (version, step) in (1_i64..).zip(steps) {
        note(tx, version, step, &hash(step.sql), now)?;
    }
    Ok(())
}

/// Runs the steps that the database of a company lacks, all in one transaction. Whoever opens the
/// one that is in use calls this.
pub fn upgrade(
    database: &impl Database,
    now: Timestamp,
    before: Before,
) -> Result<usize, MigrateFault> {
    upgrade_from(database, (ALL, READABLE_FROM), now, before)
}

/// The same, for another list of steps and its own oldest readable step.
pub fn upgrade_from(
    database: &impl Database,
    (steps, readable_from): (&[Migration], i64),
    now: Timestamp,
    before: Before,
) -> Result<usize, MigrateFault> {
    if before == Before::Unknown {
        let seen = seen(database)?;
        if seen > 0 && seen < steps.len() {
            return Err(MigrateFault::NeedsWayBack);
        }
    }
    migrate_from(database, steps, now, readable_from)
}

/// How many steps a database has seen.
pub fn seen(database: &impl Database) -> Result<usize, DbFault> {
    database.look(|tx| {
        tx.script(STEPS_TABLE)?;
        applied(tx).map(|steps| steps.len())
    })
}

/// Runs the steps this database lacks, all in one transaction. Answers how many ran. This is for a
/// database that was filled a moment ago, as by a restore. One that is in use takes [`upgrade`].
pub fn migrate(
    database: &impl Database,
    steps: &[Migration],
    now: Timestamp,
) -> Result<usize, MigrateFault> {
    migrate_from(database, steps, now, READABLE_FROM)
}

/// The same, for another list of steps and its own oldest readable step.
pub fn migrate_from(
    database: &impl Database,
    steps: &[Migration],
    now: Timestamp,
    readable_from: i64,
) -> Result<usize, MigrateFault> {
    database.transact(ledger::lay_out)?;
    ledger::change(database, |tx| {
        tx.script(STEPS_TABLE)?;
        tx.script(READERS_TABLE)?;
        let done = applied(tx)?;
        if done.len() > steps.len() {
            return newer_or_ok(tx, &done, steps);
        }
        if done.len() < steps.len() {
            // What a step does to the rows is told by its name alone.
            ledger::before_steps(tx)?;
        }
        let mut ran = 0_usize;
        for (version, step) in (1_i64..).zip(steps) {
            let hash = hash(step.sql);
            match done.get(ran_before(version)) {
                Some(before) if *before == hash => {}
                Some(_) => return Err(MigrateFault::ChangedStep { version }),
                None => {
                    run(tx, version, step, &hash, now)?;
                    ran = ran.saturating_add(1);
                }
            }
        }
        let known = i64::try_from(steps.len()).unwrap_or(i64::MAX);
        write_oldest(tx, known.min(readable_from))?;
        ledger::go_on_recording(tx)?;
        Ok(ran)
    })
}

/// A database with more steps may still be read when what this release knows has not changed.
fn newer_or_ok(tx: &impl Sql, done: &[String], steps: &[Migration]) -> Result<usize, MigrateFault> {
    let version = i64::try_from(done.len()).unwrap_or(i64::MAX);
    let unchanged = steps
        .iter()
        .enumerate()
        .all(|(at, step)| done.get(at).is_some_and(|before| *before == hash(step.sql)));
    let known = i64::try_from(steps.len()).unwrap_or(i64::MAX);
    let readable = oldest_step(tx)?.is_some_and(|oldest| oldest <= known);
    if unchanged && readable {
        Ok(0)
    } else {
        Err(MigrateFault::NewerDatabase { version })
    }
}

fn oldest_step(tx: &impl Sql) -> Result<Option<i64>, DbFault> {
    let found = tx.rows(
        "SELECT oldest_step FROM schema_readers WHERE only_one = 1",
        &[],
        |row| row.int("oldest_step"),
    )?;
    Ok(found.into_iter().next())
}

fn write_oldest(tx: &impl Sql, oldest: i64) -> Result<(), DbFault> {
    if oldest_step(tx)? == Some(oldest) {
        return Ok(());
    }
    tx.run(
        "INSERT INTO schema_readers (only_one, oldest_step) VALUES (1, ?)
         ON CONFLICT DO UPDATE SET oldest_step = excluded.oldest_step",
        &[oldest.into()],
    )?;
    Ok(())
}

/// Where the hash of a step is in the list of those that ran.
fn ran_before(version: i64) -> usize {
    usize::try_from(version.saturating_sub(1)).unwrap_or(usize::MAX)
}

fn applied(tx: &impl Sql) -> Result<Vec<String>, DbFault> {
    let steps = tx.rows(
        "SELECT version, sha256 FROM schema_steps ORDER BY version",
        &[],
        |row| Ok((row.int("version")?, row.text("sha256")?)),
    )?;
    let in_order = (1_i64..)
        .zip(&steps)
        .all(|(wanted, (found, _))| wanted == *found);
    if !in_order {
        return Err(DbFault::Corrupt { column: "version" });
    }
    Ok(steps.into_iter().map(|(_, hash)| hash).collect())
}

fn run(
    tx: &impl Sql,
    version: i64,
    step: &Migration,
    hash: &str,
    now: Timestamp,
) -> Result<(), MigrateFault> {
    tx.script(step.sql)
        .map_err(|fault| MigrateFault::Failed { version, fault })?;
    note(tx, version, step, hash, now)?;
    ledger::note_step(tx, step.name, hash)?;
    Ok(())
}

fn note(
    tx: &impl Sql,
    version: i64,
    step: &Migration,
    hash: &str,
    now: Timestamp,
) -> Result<(), DbFault> {
    tx.run(
        "INSERT INTO schema_steps (version, name, sha256, applied_at) VALUES (?, ?, ?, ?)",
        &[
            version.into(),
            step.name.into(),
            hash.into(),
            now.as_millisecond().into(),
        ],
    )
    .map(drop)
}

pub(crate) fn hash(sql: &str) -> String {
    let mut text = String::new();
    for byte in Sha256::digest(sql.as_bytes()) {
        // Writing to a String cannot fail.
        write!(text, "{byte:02x}").ok();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use openmind_testkit::sqlite::Sqlite;

    const ONE: Migration = Migration {
        name: "one",
        sql: "CREATE TABLE one (a INTEGER) STRICT;",
    };
    const TWO: Migration = Migration {
        name: "two",
        sql: "CREATE TABLE two (a INTEGER) STRICT;",
    };
    const BROKEN: Migration = Migration {
        name: "broken",
        sql: "CREATE TABLE three (a INTEGER) STRICT; CREATE TABLE one (a INTEGER) STRICT;",
    };
    const NOW: Timestamp = Timestamp::UNIX_EPOCH;

    /// SQLite takes more than the database of a Durable Object does, which refuses a comment there.
    #[test]
    fn nothing_follows_the_last_statement() {
        for Migration { name, sql } in ALL {
            assert!(sql.trim_end().ends_with(';'), "{name}");
        }
    }

    /// The name and text of everything the steps made.
    fn shape(database: &Sqlite) -> Vec<(String, String)> {
        database
            .look(|tx| {
                tx.rows(
                    "SELECT name, sql FROM sqlite_master WHERE sql IS NOT NULL AND name NOT GLOB '_*'
                     ORDER BY name",
                    &[],
                    |row| Ok((row.text("name")?, row.text("sql")?)),
                )
            })
            .unwrap()
    }

    fn names(database: &Sqlite) -> Vec<String> {
        shape(database).into_iter().map(|(name, _)| name).collect()
    }

    fn stored_oldest(database: &Sqlite) -> Option<i64> {
        database.look(oldest_step).unwrap()
    }

    #[test]
    fn the_oldest_readable_step_is_within_the_list() {
        let readable = usize::try_from(READABLE_FROM).unwrap();
        assert!((1..=ALL.len()).contains(&readable));
    }

    #[test]
    fn runs_each_step_once() {
        let database = Sqlite::new().unwrap();
        assert_eq!(migrate(&database, &[ONE], NOW), Ok(1));
        assert_eq!(migrate(&database, &[ONE], NOW), Ok(0));
        assert_eq!(migrate(&database, &[ONE, TWO], NOW), Ok(1));
        assert_eq!(
            names(&database),
            ["one", "schema_readers", "schema_steps", "two"]
        );
    }

    #[test]
    fn a_database_in_use_waits_for_its_way_back() {
        let database = Sqlite::new().unwrap();
        let go = |steps: &[Migration], before| upgrade_from(&database, (steps, 1), NOW, before);
        assert_eq!(go(&[ONE], Before::Unknown), Ok(1), "a new one has nothing");
        assert_eq!(go(&[ONE], Before::Unknown), Ok(0), "nothing is left to do");
        let was = shape(&database);
        let waits = Err(MigrateFault::NeedsWayBack);
        assert_eq!(go(&[ONE, TWO], Before::Unknown), waits);
        assert_eq!(shape(&database), was);
        assert_eq!(seen(&database), Ok(1));
        assert_eq!(go(&[ONE, TWO], Before::Kept), Ok(1));
        assert_eq!(seen(&database), Ok(2));
        let older = go(&[ONE], Before::Unknown);
        assert_eq!(older, migrate_from(&database, &[ONE], NOW, 1));
    }

    #[test]
    fn the_oldest_readable_step_is_kept_beside_the_steps() {
        let database = Sqlite::new().unwrap();
        migrate_from(&database, &[ONE], NOW, 2).unwrap();
        assert_eq!(stored_oldest(&database), Some(1));
        migrate_from(&database, &[ONE], NOW, 2).unwrap();
        assert_eq!(stored_oldest(&database), Some(1));
        migrate_from(&database, &[ONE, TWO], NOW, 2).unwrap();
        assert_eq!(stored_oldest(&database), Some(2));
        migrate_from(&database, &[ONE, TWO], NOW, 5).unwrap();
        assert_eq!(stored_oldest(&database), Some(2));
    }

    #[test]
    fn a_database_from_before_the_readers_table_gets_its_row_at_once() {
        let database = Sqlite::new().unwrap();
        migrate_from(&database, &[ONE, TWO], NOW, 2).unwrap();
        database
            .transact(|tx| tx.run("DELETE FROM schema_readers", &[]))
            .unwrap();
        assert_eq!(stored_oldest(&database), None);
        assert_eq!(migrate_from(&database, &[ONE, TWO], NOW, 2), Ok(0));
        assert_eq!(stored_oldest(&database), Some(2));
    }

    #[test]
    fn an_older_release_opens_a_newer_database_when_it_may() {
        let database = Sqlite::new().unwrap();
        migrate_from(&database, &[ONE, TWO], NOW, 1).unwrap();
        assert_eq!(migrate_from(&database, &[ONE], NOW, 1), Ok(0));
        assert_eq!(stored_oldest(&database), Some(1));

        let later = Sqlite::new().unwrap();
        migrate_from(&later, &[ONE, TWO], NOW, 2).unwrap();
        assert_eq!(
            migrate_from(&later, &[ONE], NOW, 2),
            Err(MigrateFault::NewerDatabase { version: 2 })
        );
        later
            .transact(|tx| tx.run("DELETE FROM schema_readers", &[]))
            .unwrap();
        assert_eq!(
            migrate_from(&later, &[ONE], NOW, 2),
            Err(MigrateFault::NewerDatabase { version: 2 })
        );
    }

    #[test]
    fn a_newer_database_with_a_changed_step_is_still_newer() {
        let database = Sqlite::new().unwrap();
        migrate_from(&database, &[ONE, TWO], NOW, 1).unwrap();
        assert_eq!(
            migrate_from(&database, &[TWO], NOW, 1),
            Err(MigrateFault::NewerDatabase { version: 2 })
        );
    }

    #[test]
    fn a_failed_step_leaves_the_database_as_it_was() {
        let database = Sqlite::new().unwrap();
        migrate(&database, &[ONE], NOW).unwrap();
        let before = shape(&database);
        assert_eq!(
            migrate(&database, &[ONE, TWO, BROKEN], NOW),
            Err(MigrateFault::Failed {
                version: 3,
                fault: DbFault::Unavailable
            })
        );
        assert_eq!(shape(&database), before);
    }

    #[test]
    fn a_changed_step_or_a_newer_database_is_refused() {
        let database = Sqlite::new().unwrap();
        migrate(&database, &[ONE, TWO], NOW).unwrap();
        assert_eq!(
            migrate(&database, &[TWO, TWO], NOW),
            Err(MigrateFault::ChangedStep { version: 1 })
        );
        assert_eq!(
            migrate(&database, &[ONE], NOW),
            Err(MigrateFault::NewerDatabase { version: 2 })
        );
    }

    #[test]
    fn credit_keeps_its_rows_and_their_order_in_the_new_table() {
        let database = Sqlite::new().unwrap();
        let place = ALL
            .iter()
            .position(|step| step.name == "referrals")
            .unwrap();
        migrate(&database, &ALL[..place], NOW).unwrap();
        let rows = "INSERT INTO merchants VALUES ('m', 'M', 'USD', 'UTC', 'none', 'live', 1, 0);
             INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
             VALUES ('p', 'Bo', 'Eng', 'active', 0, 0);
             INSERT INTO credit_moves (move_id, merchant_id, person_id, amount_cents, reason, at)
             VALUES ('z', 'm', 'p', 500, 'given', 1), ('a', 'm', 'p', -200, 'spent', 1);";
        database.transact(|tx| tx.script(rows)).unwrap();
        migrate(&database, &ALL[..=place], NOW).unwrap();
        let sql = "SELECT move_id FROM credit_moves ORDER BY rowid";
        let kept = database.look(|tx| tx.rows(sql, &[], |row| row.text("move_id")));
        assert_eq!(kept.unwrap(), ["z", "a"]);
        let more =
            "INSERT INTO credit_moves (move_id, merchant_id, person_id, amount_cents, reason, at)
             VALUES ('b', 'm', 'p', -301, 'spent', 2)";
        assert!(database.transact(|tx| tx.script(more)).is_err());
    }

    /// Whether a later migration gave this table a column.
    fn is_added_to(name: &str) -> bool {
        let added = format!("ALTER TABLE {name} ADD COLUMN");
        ALL.iter().any(|migration| migration.sql.contains(&added))
    }

    fn words(sql: &str) -> String {
        let lines = sql.lines().map(|line| line.split("--").next().unwrap());
        lines.flat_map(str::split_whitespace).collect()
    }

    #[test]
    fn every_table_so_far_is_the_one_in_the_design() {
        let built = Sqlite::new().unwrap();
        migrate(&built, ALL, NOW).unwrap();
        let design = Sqlite::new().unwrap();
        // The whole file is longer than the platform takes at once, so each part goes alone.
        for part in include_str!("../../../docs/design/schema.sql").split_inclusive(";\n\n") {
            design.transact(|tx| tx.script(part)).unwrap();
        }
        let design = shape(&design);
        for (name, sql) in shape(&built) {
            let wanted = design.iter().find(|(other, _)| *other == name);
            // SQLite adds a later column behind the last comment, so then only the words are compared.
            if wanted.is_some_and(|(_, wanted)| words(wanted) == words(&sql)) && is_added_to(&name)
            {
                continue;
            }
            assert_eq!(wanted.map(|(_, sql)| sql), Some(&sql), "{name}");
        }
        // An index or trigger of a table that exists must come with it.
        let built = names(&built);
        for (name, sql) in &design {
            let of_ours = built.iter().any(|table| {
                sql.contains(&format!(" ON {table}(")) || sql.contains(&format!(" ON {table} "))
            });
            assert!(!of_ours || built.contains(name), "{name} is missing");
        }
    }

    #[test]
    fn a_line_that_replaced_another_is_still_there_with_time_to_the_minute() {
        let database = Sqlite::new().unwrap();
        let at = ALL.iter().position(|step| step.name == "postponed_tasks");
        migrate(&database, &ALL[..at.unwrap()], NOW).unwrap();
        let rows = "INSERT INTO merchants VALUES ('m', 'M', 'USD', 'UTC', 'none', 'live', 1, 0);
             INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
             VALUES ('p', 'Bo', 'Eng', 'active', 0, 0);
             INSERT INTO studios VALUES ('s', 'both', 'm', 'harbour', 'Harbour', 'UTC', 'en', '{}', 'open', 0, 1);
             INSERT INTO time_lines (time_line_id, studio_id, person_id, day, minutes, note,
               written_by, written_at, removed_by, removed_at, replaces)
             VALUES ('b', 's', 'p', '2027-01-04', 30, 'Letter', 'p', 1, 'p', 2, NULL),
               ('a', 's', 'p', '2027-01-04', 45, 'Letter', 'p', 2, NULL, NULL, 'b');
             INSERT INTO tasks (task_id, studio_id, title, notes, state, place, priority, review,
               due_on, created_at, version)
             VALUES ('t', 's', 'Mats', '', 'backlog', 1, 'low', 'not_needed', '2027-01-04', 0, 4);";
        database.transact(|tx| tx.script(rows)).unwrap();
        migrate(&database, ALL, NOW).unwrap();
        let read = |sql| {
            database
                .look(|tx| tx.rows(sql, &[], |row| row.text("said")))
                .unwrap()
        };
        let kept =
            "SELECT time_line_id || coalesce(replaces, '') AS said FROM time_lines ORDER BY rowid";
        assert_eq!(read(kept), ["b", "ab"]);
        let waits = "SELECT version || coalesce(due_on, ' no day ') || notes AS said FROM tasks";
        assert_eq!(read(waits), ["5 no day 2027-01-04"]);
    }

    /// Tables that are made anew keep their rows, and what points to them.
    #[test]
    fn a_connection_from_before_the_apps_is_still_there() {
        let database = Sqlite::new().unwrap();
        let at = ALL.iter().position(|step| step.name == "linked_apps");
        migrate(&database, &ALL[..at.unwrap()], Timestamp::UNIX_EPOCH).unwrap();
        let filled = database.transact(|tx| {
            tx.script(
                "INSERT INTO merchants VALUES ('mer_1', 'X', 'USD', 'UTC', 'none', 'setup', NULL, 0);
                 INSERT INTO connections (connection_id, service, merchant_id, outside_account,
                   credentials_sealed, via, state, switches_json, created_at)
                 VALUES ('con_1', 'stripe', 'mer_1', 'pk_1', 'sealed', 'key', 'working', '{}', 7);
                 INSERT INTO balance_reads VALUES ('con_1', 0, 0, 0, 0);",
            )
        });
        filled.unwrap();
        migrate(&database, ALL, Timestamp::UNIX_EPOCH).unwrap();
        let kept = database.look(|tx| {
            tx.rows(
                "SELECT credentials_sealed AS sealed FROM connections JOIN balance_reads
                 USING (connection_id) WHERE app_version = 1 AND created_at = 7",
                &[],
                |row| row.text("sealed"),
            )
        });
        assert_eq!(kept, Ok(vec!["sealed".to_owned()]));
        let refused: Result<_, DbFault> =
            database.transact(|tx| tx.script("DELETE FROM connections"));
        assert!(refused.is_err());
    }
}
