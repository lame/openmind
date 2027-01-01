//! How the installation does, as the page and the alerts see it.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::health::Health;
use openmind_contract::upkeep::LedgerSet;
use openmind_core::sign_in::after;
use openmind_core::watch::Trouble;
use openmind_ports::ledger::LedgerBook as _;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{Ending, Repos, Store};

use super::*;
use crate::watch::{GetHealth, Looked, gauges, look};

const NOW: &str = "2027-01-05T14:00:00Z";

fn now() -> Timestamp {
    NOW.parse().unwrap()
}

fn change(studio: &Studio, write: impl Fn(&dyn Repos) -> Result<(), DbFault>) {
    let changed = studio.store.change(&mut |repos| {
        write(repos)?;
        Ok(Ending::Keep)
    });
    changed.unwrap();
}

fn looked(studio: &Studio) -> Looked {
    let mut found = None;
    let read = studio.store.look(&mut |repos| {
        found = look(repos, now())?;
        Ok(())
    });
    read.unwrap();
    found.unwrap()
}

/// Every job has run a minute ago, and a backup last night.
fn well() -> Studio {
    let studio = Studio::set_up();
    studio.script(
        "INSERT INTO backups (backup_id, schema_version, state, started_at)
         VALUES ('bak_00000000010000000000000000', 1, 'checked', unixepoch('2027-01-05T08:00:00Z') * 1000)",
    );
    change(&studio, |repos| {
        for job in JobName::ALL {
            let next = after(now(), SignedDuration::from_mins(1));
            repos.jobs().went_well(job, now(), next)?;
        }
        Ok(())
    });
    studio
}

fn health(studio: &Studio) -> Health {
    let ana = owner(1);
    let ask = Ask {
        now: now(),
        ..studio.ask(&ana)
    };
    let sent = Sent {
        input: Input::Pairs(""),
        idempotency_key: None,
    };
    let text = body(answer::<GetHealth>(&studio.store, &ask, sent)).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn effect(studio: &Studio, sql: &'static str) {
    studio.script("DELETE FROM effects");
    studio.script(sql);
}

#[test]
fn nothing_is_expected_before_the_set_up() {
    let studio = Studio::empty();
    let read = studio.store.look(&mut |repos| {
        assert_eq!(look(repos, now())?, None);
        Ok(())
    });
    read.unwrap();
}

#[test]
fn a_usual_day_shows_no_trouble() {
    let found = health(&well());
    assert_eq!(found.troubles, []);
    assert_eq!(found.work, []);
    assert_eq!(
        found.backup_at,
        Some("2027-01-05T08:00:00Z".parse().unwrap())
    );
    assert!(found.database_bytes > 0);
}

#[test]
fn work_that_is_late_or_fails_is_named_with_its_reason() {
    let studio = well();
    change(&studio, |repos| {
        let long_ago = after(now(), SignedDuration::from_mins(-20));
        repos.jobs().hurry(JobName::MoveWaitlists, long_ago)?;
        for _ in 0..3 {
            let next = after(now(), SignedDuration::from_mins(4));
            let fault = DbFault::Corrupt { column: "bookings" };
            repos.jobs().failed(JobName::SettleVisits, &fault, next)?;
        }
        Ok(())
    });
    let found = health(&studio);
    assert_eq!(found.troubles, [Trouble::WorkLate, Trouble::WorkFails]);
    let work = found.work.iter().map(|work| {
        let name = work.name.as_str();
        (name, work.late_minutes, work.faults_in_a_row)
    });
    let work: Vec<_> = work.collect();
    assert_eq!(work, [("move_waitlists", 20, 0), ("settle_visits", 0, 3)]);

    let looked = looked(&studio);
    let said: Vec<_> = looked.failed_jobs().map(|job| job.to_string()).collect();
    assert_eq!(
        said,
        ["settle_visits failed: unexpected content in bookings"]
    );
}

#[test]
fn what_cannot_be_sent_is_trouble_and_what_waits_for_its_time_is_not() {
    let studio = well();
    let insert = |state: &str, attempt: u8, run_after: &str| {
        format!(
            "INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane,
               state, attempt, run_after, give_up_at, created_at)
             VALUES ('efx_1', 'SendReceipt', '{{}}', 'background', 'once', 'safe', 'lane',
               '{state}', {attempt}, unixepoch('{run_after}') * 1000, 0, 0)"
        )
    };
    for (state, attempt, run_after, troubles) in [
        ("waiting", 0, "2027-01-06T14:00:00Z", vec![]),
        ("waiting", 0, "2027-01-05T13:50:00Z", vec![]),
        (
            "waiting",
            0,
            "2027-01-05T13:40:00Z",
            vec![Trouble::SendingStuck],
        ),
        (
            "waiting",
            7,
            "2027-01-05T14:10:00Z",
            vec![Trouble::SendingStuck],
        ),
        (
            "needs_person",
            1,
            "2027-01-05T13:00:00Z",
            vec![Trouble::SendingFailed],
        ),
        // One address that does not exist, and something of last week.
        ("failed", 1, "2027-01-05T13:00:00Z", vec![]),
        ("needs_person", 1, "2026-12-29T13:00:00Z", vec![]),
        ("done", 9, "2027-01-05T13:00:00Z", vec![]),
    ] {
        effect(&studio, insert(state, attempt, run_after).leak());
        assert_eq!(health(&studio).troubles, troubles, "{state} {run_after}");
    }
}

#[test]
fn a_missed_night_is_trouble_and_the_numbers_say_so_too() {
    let studio = well();
    studio.script("UPDATE backups SET started_at = started_at - 30 * 3600000 - 1000");
    assert_eq!(health(&studio).troubles, [Trouble::BackupOld]);
    let gauges = gauges(&looked(&studio), now());
    let of = |name: &str, of: Option<&str>| {
        let is = |gauge: &&openmind_core::telemetry::Gauge| {
            gauge.name == name && gauge.of.as_ref().map(|(_, of)| of.as_str()) == of
        };
        gauges.iter().find(is).map(|gauge| gauge.value)
    };
    assert_eq!(of("openmind.backup.age", None), Some(36 * 3600 + 1));
    assert_eq!(of("openmind.trouble", Some("backup_old")), Some(1));
    assert_eq!(of("openmind.trouble", Some("work_late")), Some(0));
    assert_eq!(of("openmind.job.late", Some("back_up")), Some(0));
}

/// A ledger that began an hour ago.
fn sends_changes(studio: &Studio, what: &'static str) -> Vec<Trouble> {
    let long_ago = after(now(), SignedDuration::from_hours(-1));
    let generation = "gen_00000000010000000000000000".parse().unwrap();
    studio.store.begin(&generation, "here", long_ago).unwrap();
    studio.script(what);
    health(studio).troubles
}

#[test]
fn changes_that_do_not_reach_the_ledger_are_trouble_after_five_minutes() {
    for (what, troubles) in [
        (
            "UPDATE _ledger_sender SET arrived_at = unixepoch('2027-01-05T13:00:00Z') * 1000",
            vec![],
        ),
        (
            "UPDATE _ledger_sender SET arrived_at = unixepoch('2027-01-05T12:54:00Z') * 1000",
            vec![Trouble::LedgerLate],
        ),
        (
            "UPDATE _ledger_sender SET begun_at = begun_at - 360000",
            vec![Trouble::LedgerLate],
        ),
        (
            "UPDATE _ledger_sender SET arrived_at = unixepoch('2027-01-05T14:00:00Z') * 1000,
               begun_at = unixepoch('2027-01-03T13:00:00Z') * 1000",
            vec![Trouble::LedgerCopyLate],
        ),
        (
            "UPDATE _ledger_sender SET arrived_at = unixepoch('2027-01-05T14:00:00Z') * 1000,
               begun_at = 1, copied_at = unixepoch('2026-12-28T14:00:00Z') * 1000",
            vec![],
        ),
        (
            "UPDATE _ledger_sender SET arrived_at = unixepoch('2027-01-05T14:00:00Z') * 1000,
               off_at = unixepoch('2026-12-07T14:00:00Z') * 1000",
            vec![Trouble::LedgerOff],
        ),
        (
            "UPDATE _ledger_sender SET off_at = unixepoch('2026-12-05T14:00:00Z') * 1000",
            vec![],
        ),
        (
            r#"UPDATE _ledger_sender SET arrived_at = unixepoch('2027-01-05T14:00:00Z') * 1000,
                 copied_at = unixepoch('2027-01-04T14:00:00Z') * 1000;
               INSERT INTO _ledger_care VALUES (1, '{"generation":"gen_00000000010000000000000000",
                 "base":null,"needed_from":0,"prove_next_at":null,"marks_since":null,"notes_since":null,"locked_at":null,
                 "locked_after":null,"next_at":"2027-01-05T14:00:00Z",
                 "failed":{"generation":"gen_00000000010000000000000000",
                   "at":"2027-01-05T14:00:00Z","what":"bookings"}}')"#,
            vec![Trouble::LedgerUnproven],
        ),
        ("DELETE FROM _ledger_sender", vec![]),
        (
            "DELETE FROM _ledger_sender; INSERT INTO _ledger_wrong VALUES (1, 1)",
            vec![Trouble::LedgerOff],
        ),
    ] {
        assert_eq!(sends_changes(&well(), what), troubles, "{what}");
    }
}

#[test]
fn a_change_that_waits_is_late_by_its_own_time() {
    let studio = well();
    let what = "UPDATE _ledger_sender SET arrived_at = unixepoch('2027-01-05T14:00:00Z') * 1000";
    assert_eq!(sends_changes(&studio, what), []);
    studio.script("INSERT INTO _ledger (kind, at, mark) VALUES ('end', unixepoch('2027-01-05T13:54:00Z') * 1000, 'ab')");
    assert_eq!(health(&studio).troubles, [Trouble::LedgerLate]);
    let facts = crate::upkeep::ledger(&studio.store, LedgerSet::On, now()).unwrap();
    assert!(facts.is_late && !facts.is_copy_late);
    assert_eq!(facts.arrived_at, Some(now()));
    let gauges = gauges(&looked(&studio), now());
    let late = gauges.iter().find(|one| one.name == "openmind.ledger.late");
    assert_eq!(late.unwrap().value, 360);
}
