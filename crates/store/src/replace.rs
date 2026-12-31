//! Puts an old copy in the place of what is there now, and holds back what may have been done since.

use jiff::{SignedDuration, Timestamp};
use openmind_core::backup::Manifest;
use openmind_core::id::{Connection, EffectRow, Id};
use openmind_core::moving::{NewSide, NewState};
use openmind_core::sign_in::after;
use openmind_ports::backups::{
    Feed, Held, HeldGoes, How, MovedHere, Replaced, Replacement, Replacer,
};
use openmind_ports::database::{Database, DbFault, Dropped, Sql};
use openmind_ports::effects::Effect;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::moves::KeptNo;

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
/// After a move, card accounts that already had a news secret ask again after this long.
const CARD_NEWS_LATER: SignedDuration = SignedDuration::from_hours(4 * 24);
/// How long asking for news may go on.
const CARD_NEWS_ASKS: SignedDuration = SignedDuration::from_hours(12);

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

fn side_of(tx: &impl Sql) -> Result<Option<String>, DbFault> {
    let found = tx.rows("SELECT side FROM moves WHERE only_one = 1", &[], |row| {
        row.text("side")
    })?;
    Ok(first(found))
}

fn has_company(tx: &impl Sql) -> Result<bool, DbFault> {
    let found = tx.rows("SELECT EXISTS (SELECT 1 FROM company) AS yes", &[], |row| {
        Ok(row.int("yes")? == 1)
    })?;
    Ok(first(found).unwrap_or_default())
}

/// A move needs the new side's row before it takes today's company away.
fn check_move_target(tx: &impl Sql) -> Result<(), DbFault> {
    let side = side_of(tx)?;
    if side.as_deref().is_some_and(|side| side != "new") {
        return Err(DbFault::Corrupt { column: "side" });
    }
    if has_company(tx)? && side.is_none() {
        return Err(DbFault::Corrupt { column: "moves" });
    }
    Ok(())
}

fn rewrite_own_address(tx: &impl Sql, old: &str, new: &str) -> Result<(), DbFault> {
    tx.run(
        "UPDATE campaigns SET origin = ?2 WHERE origin = ?1",
        &[old.into(), new.into()],
    )?;
    tx.run(
        "UPDATE auto_emails SET origin = ?2 WHERE origin = ?1",
        &[old.into(), new.into()],
    )?;
    tx.run(
        "UPDATE effects SET effect_json = json_set(effect_json, '$.about.address',
           ?2 || substr(json_extract(effect_json, '$.about.address'), length(?1) + 1))
         WHERE kind = 'SetUpCardAccount' AND state = 'waiting'
           AND substr(json_extract(effect_json, '$.about.address'), 1, length(?1)) = ?1",
        &[old.into(), new.into()],
    )?;
    tx.run(
        "UPDATE effects SET effect_json = json_set(effect_json, '$.about.page',
           ?2 || substr(json_extract(effect_json, '$.about.page'), length(?1) + 1))
         WHERE kind = 'RemindOfCard' AND state = 'waiting'
           AND substr(json_extract(effect_json, '$.about.page'), 1, length(?1)) = ?1",
        &[old.into(), new.into()],
    )?;
    Ok(())
}

fn changed_by(tx: &impl Sql) -> Result<String, DbFault> {
    let owner = "SELECT person_id FROM role_grants
         WHERE role = 'owner' AND revoked_at IS NULL ORDER BY granted_at, person_id LIMIT 1";
    let anyone = "SELECT person_id FROM people ORDER BY created_at, person_id LIMIT 1";
    for sql in [owner, anyone] {
        let found = tx.rows(sql, &[], |row| row.text("person_id"))?;
        if let Some(id) = first(found) {
            return Ok(id);
        }
    }
    Err(DbFault::Corrupt { column: "people" })
}

fn set_email_from(tx: &impl Sql, sealed: &str, now: Timestamp) -> Result<(), DbFault> {
    let by = changed_by(tx)?;
    tx.run(
        "INSERT INTO variables (name, place, value_sealed, changed_by, changed_at)
         VALUES ('EMAIL_FROM', 'live', ?, ?, ?)
         ON CONFLICT (name, place) DO UPDATE SET value_sealed = excluded.value_sealed,
           changed_by = excluded.changed_by, changed_at = excluded.changed_at",
        &[sealed.into(), by.as_str().into(), at(now)],
    )?;
    Ok(())
}

fn store_arrived(tx: &impl Sql, moved: MovedHere, now: Timestamp) -> Result<(), DbFault> {
    let mut side = moved.new_side;
    side.state = NewState::Arrived;
    side.from = moved.old_address;
    let json = serde_json::to_string(&side).map_err(|_| DbFault::TooLarge)?;
    tx.run(
        "INSERT INTO moves (only_one, side, state, facts_json, changed_at)
         VALUES (1, 'new', ?, ?, ?)
         ON CONFLICT (only_one) DO UPDATE SET side = 'new', state = excluded.state,
           facts_json = excluded.facts_json, changed_at = excluded.changed_at",
        &[word(&NewState::Arrived)?, json.as_str().into(), at(now)],
    )?;
    Ok(())
}

fn clear_running_jobs(tx: &impl Sql) -> Result<(), DbFault> {
    tx.run(
        "UPDATE jobs SET running_until = NULL,
           faults_in_a_row = max(faults_in_a_row - 1, 0)
         WHERE running_until IS NOT NULL",
        &[],
    )?;
    Ok(())
}

fn after_accident(
    database: &impl Database,
    tx: &impl Sql,
    (manifest, size_bytes): (&Manifest, u64),
    now: Timestamp,
    feed: Feed<'_>,
) -> Result<Replaced, DbFault> {
    let today = Today::read(tx, made_at(manifest)?).ok().flatten();
    let last = last_event(tx).ok();
    take_all_away(tx)?;
    restore(database, (manifest.schema_version, now), feed).map_err(plain)?;
    migrations::migrate(database, migrations::ALL, now).map_err(plain)?;
    // The copy of a stopped instance may carry its move. After an accident it is not shut.
    tx.run("DELETE FROM moves", &[])?;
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
}

fn after_move(
    database: &impl Database,
    tx: &impl Sql,
    (manifest, size_bytes): (&Manifest, u64),
    now: Timestamp,
    (moved, feed): (MovedHere, Feed<'_>),
) -> Result<Replaced, DbFault> {
    check_move_target(tx)?;
    take_all_away(tx)?;
    restore(database, (manifest.schema_version, now), feed).map_err(plain)?;
    migrations::migrate(database, migrations::ALL, now).map_err(plain)?;
    tx.run("DELETE FROM test_key", &[])?;
    end_sessions(tx, now)?;
    let new_address = moved.new_side.address.clone();
    rewrite_own_address(tx, &moved.old_address, &new_address)?;
    write_own_row(tx, manifest, size_bytes)?;
    tx.run(
        "DELETE FROM backups WHERE backup_id <> ?",
        &[manifest.backup_id.as_str().into()],
    )?;
    if let Some(sealed) = &moved.email_from {
        set_email_from(tx, sealed, now)?;
    }
    clear_running_jobs(tx)?;
    store_arrived(tx, moved, now)?;
    Ok(Replaced {
        memberships_held: 0,
        knows_today: true,
    })
}

fn keep_noes(tx: &impl Sql, noes: &[KeptNo]) -> Result<(), DbFault> {
    for no in noes {
        if !crate::repos::moves::keep_no(tx, no)? {
            return Err(DbFault::TooLarge);
        }
    }
    Ok(())
}

fn plan_card_account(
    tx: &impl Sql,
    new_address: &str,
    now: Timestamp,
    new_id: &mut dyn FnMut() -> Result<Id<EffectRow>, DbFault>,
    (connection, state): (&str, &str),
) -> Result<(), DbFault> {
    let has_secret = state != "connecting";
    let run_after = if has_secret {
        after(now, CARD_NEWS_LATER)
    } else {
        now
    };
    let give_up_at = after(run_after, CARD_NEWS_ASKS);
    let id: Id<Connection> = connection.parse().map_err(|_| DbFault::Corrupt {
        column: "connection_id",
    })?;
    let effect = Effect::SetUpCardAccount {
        connection: id,
        address: format!("{new_address}/hooks/{connection}"),
        also_with_secret: has_secret,
    };
    let json = serde_json::to_string(&effect).map_err(|_| DbFault::TooLarge)?;
    let effect_id = new_id()?;
    let once = format!(
        "set-up-cards-after-move:{connection}:{}",
        now.as_millisecond()
    );
    let lane = format!("card-account:{connection}");
    tx.run(
        "INSERT INTO effects (effect_id, kind, effect_json, merchant_id, class, once_key,
           repeat, lane, state, run_after, give_up_at, created_at)
         VALUES (?, 'SetUpCardAccount', ?, NULL, 'background', ?, 'safe', ?, 'waiting', ?, ?, ?)
         ON CONFLICT (once_key) DO NOTHING",
        &[
            effect_id.as_str().into(),
            json.as_str().into(),
            once.as_str().into(),
            lane.as_str().into(),
            at(run_after),
            at(give_up_at),
            at(now),
        ],
    )?;
    Ok(())
}

fn plan_card_accounts(
    tx: &impl Sql,
    new_address: &str,
    now: Timestamp,
    new_id: &mut dyn FnMut() -> Result<Id<EffectRow>, DbFault>,
) -> Result<(), DbFault> {
    let accounts = tx.rows(
        "SELECT connection_id, state FROM connections
         WHERE service = 'stripe' AND state <> 'removed' ORDER BY connection_id",
        &[],
        |row| Ok((row.text("connection_id")?, row.text("state")?)),
    )?;
    for (connection, state) in accounts {
        plan_card_account(tx, new_address, now, new_id, (&connection, &state))?;
    }
    Ok(())
}

fn new_side_at(tx: &impl Sql) -> Result<NewSide, DbFault> {
    let found = tx.rows(
        "SELECT side, state, facts_json FROM moves WHERE only_one = 1",
        &[],
        |row| {
            Ok((
                row.text("side")?,
                row.text("state")?,
                row.text("facts_json")?,
            ))
        },
    )?;
    let (side, state, facts) = found
        .into_iter()
        .next()
        .ok_or(DbFault::Corrupt { column: "moves" })?;
    if side != "new" {
        return Err(DbFault::Corrupt { column: "side" });
    }
    let word: NewState = serde_json::from_value(serde_json::Value::String(state))
        .map_err(|_| DbFault::Corrupt { column: "state" })?;
    let side: NewSide = serde_json::from_str(&facts).map_err(|_| DbFault::Corrupt {
        column: "facts_json",
    })?;
    if word != NewState::Arrived || side.state != NewState::Arrived {
        return Err(DbFault::Corrupt { column: "state" });
    }
    Ok(side)
}

impl<D: Database> Replacer for SqlStore<D> {
    fn replace(
        &self,
        manifest: &Manifest,
        size_bytes: u64,
        now: Timestamp,
        replacement: Replacement<'_>,
    ) -> Result<Replaced, DbFault> {
        let database = &self.0;
        let Replacement { how, feed } = replacement;
        // Everything in it is one transaction, also what has one of its own inside.
        database.transact(|tx| {
            Filling::check_later(tx)?;
            match how {
                How::AfterAccident => {
                    after_accident(database, tx, (manifest, size_bytes), now, feed)
                }
                How::Move(moved) => {
                    after_move(database, tx, (manifest, size_bytes), now, (*moved, feed))
                }
            }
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

    fn start(
        &self,
        now: Timestamp,
        noes: &[KeptNo],
        new_id: &mut dyn FnMut() -> Result<Id<EffectRow>, DbFault>,
    ) -> Result<(), DbFault> {
        self.0.transact(|tx| {
            let side = new_side_at(tx)?;
            tx.run("DELETE FROM moves WHERE only_one = 1", &[])?;
            tx.run(
                "INSERT INTO moved_from (address, at, is_told) VALUES (?, ?, 0)
                 ON CONFLICT (address) DO UPDATE SET at = excluded.at, is_told = 0",
                &[side.from.as_str().into(), at(now)],
            )?;
            keep_noes(tx, noes)?;
            tx.run(
                "INSERT INTO jobs (job, next_at) VALUES (?1, ?2)
                 ON CONFLICT DO UPDATE SET next_at = ?2 WHERE next_at < ?3",
                &[word(&JobName::BackUp)?, at(now), STANDS_STILL.into()],
            )?;
            plan_card_accounts(tx, &side.address, now, new_id)?;
            Ok(())
        })
    }

    fn throw_away(&self, now: Timestamp) -> Result<(), DbFault> {
        let database = &self.0;
        database.transact(|tx| {
            let found = tx.rows(
                "SELECT side, state, facts_json FROM moves WHERE only_one = 1",
                &[],
                |row| {
                    Ok((
                        row.text("side")?,
                        row.text("state")?,
                        row.text("facts_json")?,
                    ))
                },
            )?;
            let (side, state, facts) = first(found).ok_or(DbFault::Corrupt { column: "moves" })?;
            if side != "new" {
                return Err(DbFault::Corrupt { column: "side" });
            }
            take_all_away(tx)?;
            migrations::migrate(database, migrations::ALL, now).map_err(plain)?;
            tx.run(
                "INSERT INTO moves (only_one, side, state, facts_json, changed_at)
                 VALUES (1, 'new', ?, ?, ?)",
                &[state.as_str().into(), facts.as_str().into(), at(now)],
            )?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests;
