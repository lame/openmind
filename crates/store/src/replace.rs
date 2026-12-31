//! Puts an old copy in the place of what is there now, and holds back what may have been done since.

use jiff::Timestamp;
use openmind_core::backup::Manifest;
use openmind_ports::backups::{Feed, Held, HeldGoes, Replaced, Replacer};
use openmind_ports::database::{Database, DbFault, Dropped, Sql};
use openmind_ports::repos::jobs::JobName;

use crate::backup::{Filling, restore, tables};
use crate::columns::{as_json, at, first, number, word};
use crate::migrations::{self, MigrateFault};
use crate::repos::STANDS_STILL;
use crate::repos::SqlStore;
use today::Today;

mod today;

/// What a held effect says of itself. Nothing else writes this.
const RESTORED: &str = "restored";
/// Whoever lets a message go gives it at least this long.
const TO_GO_OUT_MS: i64 = 24 * 3_600_000;
/// More than may have happened since the copy was made, where nobody can tell.
const UNKNOWN_EVENTS: i64 = 1_000_000_000;

fn made_at(manifest: &Manifest) -> Result<i64, DbFault> {
    i64::try_from(manifest.backup_id.made_at_ms()).map_err(|_| DbFault::TooLarge)
}

/// In the copy it still stands as being made, and then the next night would remove it.
fn write_own_row(tx: &impl Sql, manifest: &Manifest, size: u64) -> Result<(), DbFault> {
    tx.run(
        "INSERT INTO backups (backup_id, schema_version, state, size_bytes, manifest_json,
           started_at)
         VALUES (?1, ?2, 'checked', ?3, ?4, ?5)
         ON CONFLICT DO UPDATE SET state = 'checked', manifest_json = ?4",
        &[
            manifest.backup_id.as_str().into(),
            i64::from(manifest.schema_version).into(),
            i64::try_from(size).map_err(|_| DbFault::TooLarge)?.into(),
            as_json(manifest)?,
            made_at(manifest)?.into(),
        ],
    )?;
    Ok(())
}

/// What is due by now may have been done after the copy was made. What is due later was not, but for
/// a campaign, which may have been sent earlier or called off since.
fn hold_messages(tx: &impl Sql, now: Timestamp) -> Result<(), DbFault> {
    tx.run(
        "UPDATE effects SET state = 'needs_person', lease_until = NULL,
           fault_json = json_object('v', 1, 'fault', ?2)
         WHERE state IN ('running', 'uncertain')
           OR (state = 'waiting' AND (run_after <= ?1 OR kind = 'SendCampaign'))",
        &[at(now), RESTORED.into()],
    )?;
    // News that waits belongs to the email that is held, and not to the next one.
    tx.run(
        "UPDATE booking_news SET effect_id = e.effect_id FROM effects AS e
         WHERE booking_news.effect_id IS NULL AND e.kind = 'TellOfBookings'
           AND e.effect_json ->> 'about' = booking_news.person_id
           AND e.fault_json ->> 'fault' = ?1",
        &[RESTORED.into()],
    )?;
    // Where no email is to come, it went out since, and this is no news any more.
    tx.run(
        "DELETE FROM booking_news WHERE effect_id IS NULL AND NOT EXISTS (
           SELECT 1 FROM effects AS e WHERE e.state = 'waiting' AND e.kind = 'TellOfBookings'
             AND e.effect_json ->> 'about' = booking_news.person_id)",
        &[],
    )?;
    Ok(())
}

/// Where nobody knows what was charged or ended since, every membership waits for a person.
/// Otherwise it is those due by now, a day ahead, so that no time zone is left out.
fn hold_bills(tx: &impl Sql, now: Timestamp, knows_today: bool) -> Result<u64, DbFault> {
    tx.run(
        "UPDATE memberships SET billing_hold = 'staff', version = version + 1
         WHERE state <> 'ended' AND billing_hold IS NOT 'staff'
           AND (NOT ?2 OR next_bill_on <= date(?1 / 1000 + 86400, 'unixepoch') OR EXISTS (
             SELECT 1 FROM billing_periods AS p
             WHERE p.membership_id = memberships.membership_id
               AND p.state IN ('due', 'retrying') AND p.next_try_at IS NOT NULL))",
        &[at(now), i64::from(knows_today).into()],
    )?;
    tx.run(
        "UPDATE billing_periods SET state = 'due', next_try_at = NULL
         WHERE state IN ('due', 'retrying')",
        &[],
    )?;
    // A fee for a visit that is over may have been charged. Without a yes it is only a bill.
    tx.run(
        "DELETE FROM fee_agreements WHERE booking_id IN (
           SELECT booking_id FROM bookings JOIN sessions USING (session_id) WHERE ends_at <= ?)",
        &[at(now)],
    )?;
    let held = tx.rows(
        "SELECT count(*) AS n FROM memberships WHERE state <> 'ended' AND billing_hold = 'staff'",
        &[],
        |row| number(row, "n"),
    )?;
    Ok(first(held).unwrap_or_default())
}

/// Without word of today, no email of the last days is written once more, and none sends itself until
/// someone turns it on again.
fn pass_over_numbers(tx: &impl Sql, now: Timestamp) -> Result<(), DbFault> {
    tx.run(
        "UPDATE report_emails SET sent_until = max(sent_until, date(? / 1000, 'unixepoch'))",
        &[at(now)],
    )?;
    tx.run(
        "UPDATE auto_emails SET is_on = 0, version = version + 1 WHERE is_on = 1",
        &[],
    )?;
    Ok(())
}

fn last_event(tx: &impl Sql) -> Result<i64, DbFault> {
    let last = tx.rows(
        "SELECT coalesce(max(seq), 0) AS n FROM events",
        &[],
        |row| row.int("n"),
    )?;
    Ok(first(last).unwrap_or_default())
}

/// Servers of the studio's know each event by its number, and pass over one that they had. So what
/// happens from now on gets no number that was given out after the copy was made.
fn skip_event_numbers(tx: &impl Sql, today: Option<i64>) -> Result<(), DbFault> {
    let copy = last_event(tx)?;
    let last = today.unwrap_or_else(|| copy.saturating_add(UNKNOWN_EVENTS));
    if last <= copy {
        return Ok(());
    }
    // A table remembers the highest number that it ever had.
    tx.run(
        "INSERT INTO events (seq, kind, subject_kind, subject_id, actor_kind, event_json, at)
         VALUES (?, 'Restored', '', '', 'job', '{}', 0)",
        &[last.into()],
    )?;
    tx.run("DELETE FROM events WHERE seq = ?", &[last.into()])?;
    Ok(())
}

/// Who was signed in then may have been put out since.
fn end_sessions(tx: &impl Sql, now: Timestamp) -> Result<(), DbFault> {
    let now = [at(now)];
    tx.run(
        "UPDATE auth_sessions SET revoked_at = ? WHERE revoked_at IS NULL",
        &now,
    )?;
    tx.run(
        "UPDATE site_sessions SET revoked_at = ? WHERE revoked_at IS NULL",
        &now,
    )?;
    tx.run(
        "UPDATE api_grants SET revoked_at = ? WHERE revoked_at IS NULL",
        &now,
    )?;
    tx.run("DELETE FROM api_tokens", &[])?;
    Ok(())
}

/// A server that the studio removed since would hear of clients again, and a secret that was replaced
/// would count again. So each waits until someone turns it on.
fn pause_servers(tx: &impl Sql, now: Timestamp) -> Result<(), DbFault> {
    tx.run(
        "UPDATE webhook_targets SET paused_at = ? WHERE paused_at IS NULL",
        &[at(now)],
    )?;
    // What it was being told is planned anew when it is turned on.
    tx.run("DELETE FROM effects WHERE kind = 'TellServer'", &[])?;
    Ok(())
}

/// All but the backups. They count what is over and write to people, so a person looks first.
fn stop_jobs(tx: &impl Sql) -> Result<(), DbFault> {
    tx.run("UPDATE jobs SET running_until = NULL", &[])?;
    for job in JobName::ALL {
        if !JobName::BACKUPS.contains(&job) {
            tx.run(
                "INSERT INTO jobs (job, next_at) VALUES (?1, ?2)
                 ON CONFLICT DO UPDATE SET next_at = ?2",
                &[word(&job)?, STANDS_STILL.into()],
            )?;
        }
    }
    Ok(())
}

fn take_all_away(tx: &impl Sql) -> Result<(), DbFault> {
    for view in tx.views()? {
        tx.drop_one(Dropped::View(&view))?;
    }
    // Rows go before what they point to.
    for table in tables(tx)?.iter().rev() {
        tx.drop_one(Dropped::Table(table))?;
    }
    for table in tx.tables()? {
        tx.drop_one(Dropped::Table(&table))?;
    }
    Ok(())
}

fn plain(fault: MigrateFault) -> DbFault {
    match fault {
        MigrateFault::Db(fault) | MigrateFault::Failed { fault, .. } => fault,
        MigrateFault::NewerDatabase { .. } | MigrateFault::ChangedStep { .. } => DbFault::Corrupt {
            column: "schema_version",
        },
    }
}

/// A campaign that never goes out is called off, so that staff see it and can plan it again.
fn drop_messages(tx: &impl Sql) -> Result<(), DbFault> {
    tx.run(
        "UPDATE campaigns SET state = 'cancelled', version = version + 1
         WHERE state IN ('scheduled', 'sending') AND campaign_id IN (
           SELECT effect_json ->> '$.about.campaign' FROM effects
           WHERE kind = 'SendCampaign' AND fault_json ->> 'fault' = ?)",
        &[RESTORED.into()],
    )?;
    tx.run(
        "UPDATE effects SET state = 'dropped'
         WHERE state = 'needs_person' AND fault_json ->> 'fault' = ?
           AND (kind GLOB 'Send*' OR kind GLOB 'Tell*' OR kind GLOB 'Remind*')",
        &[RESTORED.into()],
    )?;
    Ok(())
}

impl<D: Database> Replacer for SqlStore<D> {
    fn replace(
        &self,
        manifest: &Manifest,
        size_bytes: u64,
        now: Timestamp,
        feed: Feed<'_>,
    ) -> Result<Replaced, DbFault> {
        let database = &self.0;
        // Everything in it is one transaction, also what has one of its own inside.
        database.transact(|tx| {
            Filling::check_later(tx)?;
            // A database that this release cannot read may still tell it.
            let today = Today::read(tx, made_at(manifest)?).ok().flatten();
            let last = last_event(tx).ok();
            take_all_away(tx)?;
            restore(database, (manifest.schema_version, now), feed).map_err(plain)?;
            migrations::migrate(database, migrations::ALL, now).map_err(plain)?;
            // Opens nothing any more, unless it is the one of today.
            tx.run("DELETE FROM test_key", &[])?;
            // What the calendars have now is not what the copy knows of them.
            tx.run("DELETE FROM own_calendars", &[])?;
            let knows_today = match &today {
                Some(today) => today.put_into(tx)?,
                None => false,
            };
            if !knows_today {
                pass_over_numbers(tx, now)?;
            }
            skip_event_numbers(tx, last.filter(|_| knows_today))?;
            write_own_row(tx, manifest, size_bytes)?;
            hold_messages(tx, now)?;
            let memberships_held = hold_bills(tx, now, knows_today)?;
            end_sessions(tx, now)?;
            pause_servers(tx, now)?;
            stop_jobs(tx)?;
            Ok(Replaced {
                memberships_held,
                knows_today,
            })
        })
    }

    fn held(&self) -> Result<Held, DbFault> {
        self.0.look(|tx| {
            let messages = tx.rows(
                "SELECT kind, count(*) AS n FROM effects
                 WHERE state = 'needs_person' AND fault_json ->> 'fault' = ?
                 GROUP BY kind ORDER BY kind",
                &[RESTORED.into()],
                |row| Ok((row.text("kind")?, number(row, "n")?)),
            )?;
            let still = tx.rows(
                "SELECT job FROM jobs WHERE next_at >= ? LIMIT 1",
                &[STANDS_STILL.into()],
                |row| row.text("job"),
            )?;
            Ok(Held {
                messages,
                jobs_stand_still: first(still).is_some(),
            })
        })
    }

    fn let_go(&self, goes: HeldGoes, now: Timestamp) -> Result<(), DbFault> {
        self.0.transact(|tx| {
            if goes == HeldGoes::Away {
                drop_messages(tx)?;
            }
            // Questions to a provider and work without a message can be done twice, so they always go on.
            tx.run(
                "UPDATE effects SET state = 'waiting', fault_json = NULL,
                   run_after = max(run_after, ?2), give_up_at = max(give_up_at, run_after + ?3, ?2 + ?3)
                 WHERE state = 'needs_person' AND fault_json ->> 'fault' = ?1",
                &[RESTORED.into(), at(now), TO_GO_OUT_MS.into()],
            )?;
            tx.run(
                "UPDATE jobs SET next_at = ? WHERE next_at >= ?",
                &[at(now), STANDS_STILL.into()],
            )?;
            Ok(())
        })
    }
}
