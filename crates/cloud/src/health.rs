//! Whether an instance is well, and the quiet looks that find out.

use futures_util::future::join_all;
use jiff::{SignedDuration, Timestamp};
use openmind_ports::ambient::Clock;
use openmind_ports::database::Database;
use serde::Serialize;

use crate::book::{Book, BookFault, HealthLook, Look};
use crate::operation::Release;
use crate::run::{Door, Health, Host, MovingSide};
use crate::words::words;

const OLD_AFTER: SignedDuration = SignedDuration::from_hours(72);
const AT_ONCE: usize = 6;
const AT_MOST: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Trouble {
    NoAnswer,
    DatabaseRefused,
    NoRootKey,
    OtherRelease,
    BackupOld,
    RootKeyNotNamed,
    NoSealedKey,
}

words! {
    Trouble {
        NoAnswer = "no_answer",
        DatabaseRefused = "database_refused",
        NoRootKey = "no_root_key",
        OtherRelease = "other_release",
        BackupOld = "backup_old",
        RootKeyNotNamed = "root_key_not_named",
        NoSealedKey = "no_sealed_key",
    }; read
}

fn is_backup_old(health: &Health, set_up_seen_at: Option<Timestamp>, now: Timestamp) -> bool {
    if health.is_set_up != Some(true) {
        return false;
    }
    let Some(seen_at) = set_up_seen_at else {
        return false;
    };
    if now.duration_since(seen_at) <= OLD_AFTER {
        return false;
    }
    health
        .newest_good_at
        .is_none_or(|newest| now.duration_since(newest) > OLD_AFTER)
}

/// What is wrong with an instance now, if anything. An empty instance needs no backup.
pub fn trouble(
    health: Option<&Health>,
    wanted: &Release,
    set_up_seen_at: Option<Timestamp>,
    now: Timestamp,
    has_sealed_key: bool,
) -> Option<Trouble> {
    let Some(health) = health else {
        return Some(Trouble::NoAnswer);
    };
    let is_moved_old = health
        .moving
        .as_ref()
        .is_some_and(|moving| moving.side == MovingSide::Old && moving.state == "moved");
    if is_moved_old {
        return None;
    }
    if !health.is_database_ready {
        return Some(Trouble::DatabaseRefused);
    }
    if !health.has_root_key {
        return Some(Trouble::NoRootKey);
    }
    if health.release.as_ref() != Some(wanted) {
        return Some(Trouble::OtherRelease);
    }
    if is_backup_old(health, set_up_seen_at, now) {
        return Some(Trouble::BackupOld);
    }
    if health.root_key.is_none() {
        return Some(Trouble::RootKeyNotNamed);
    }
    if !has_sealed_key {
        return Some(Trouble::NoSealedKey);
    }
    None
}

/// Looks at up to twenty instances that have not been looked at for fifteen minutes, six at once.
pub async fn watch<D: Database>(
    book: &Book<D>,
    host: &dyn Host,
    clock: &dyn Clock,
) -> Result<(), BookFault> {
    let started = clock.now();
    let jobs = book.looks_due(started, AT_MOST)?;
    for chunk in jobs.chunks(AT_ONCE) {
        let looked = chunk.iter().map(|job| look(book, host, started, job));
        let outcomes: Vec<Result<(), BookFault>> = join_all(looked).await;
        for outcome in outcomes {
            outcome?;
        }
    }
    Ok(())
}

async fn look<D: Database>(
    book: &Book<D>,
    host: &dyn Host,
    started: Timestamp,
    job: &Look,
) -> Result<(), BookFault> {
    let Some(wanted) = job.instance.release.as_ref() else {
        return Ok(());
    };
    let health = host.probe(&job.instance).await.unwrap_or(None);
    let seen = match health.as_ref().map(|health| health.is_set_up) {
        Some(Some(true)) => job.set_up_seen_at.or(Some(started)),
        Some(Some(false)) => None,
        _ => job.set_up_seen_at,
    };
    let root_key = health
        .as_ref()
        .filter(|health| health.has_root_key)
        .and_then(|health| health.root_key.as_deref());
    let has_sealed_key = match root_key {
        Some(name) => book.has_sealed_key(&job.instance_id, name, started)?,
        None => false,
    };
    let found = trouble(health.as_ref(), wanted, seen, started, has_sealed_key);
    let moving = health.as_ref().and_then(|health| health.moving.as_ref());
    let is_moved =
        moving.is_some_and(|moving| moving.side == MovingSide::Old && moving.state == "moved");
    let is_door_published_open = if is_moved && job.instance.door != Door::Open {
        host.publish(&job.instance.hostname, &job.instance.script, Door::Open)
            .await
            .is_ok()
    } else {
        false
    };
    let look = HealthLook {
        release: health.as_ref().and_then(|health| health.release.as_ref()),
        trouble: found,
        set_up_seen_at: seen,
        has_heard: health.is_some(),
        moving,
        is_door_published_open,
    };
    book.record_health(&job.instance_id, started, look)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Timestamp = Timestamp::UNIX_EPOCH;

    fn release(text: &str) -> Release {
        Release::parse(text).unwrap()
    }

    fn health() -> Health {
        Health {
            release: Some(release("2.0.0")),
            is_database_ready: true,
            is_set_up: Some(true),
            has_root_key: true,
            root_key: Some("root-key-made-up".to_owned()),
            has_set_up_code: true,
            newest_good_at: Some(NOW),
            moving: None,
        }
    }

    #[test]
    fn each_trouble_has_its_word_and_a_healthy_one_none() {
        let wanted = release("2.0.0");
        let old_set_up = NOW.checked_sub(SignedDuration::from_hours(96)).unwrap();
        assert_eq!(
            trouble(None, &wanted, Some(old_set_up), NOW, true),
            Some(Trouble::NoAnswer)
        );
        let mut broken = health();
        broken.is_database_ready = false;
        assert_eq!(
            trouble(Some(&broken), &wanted, Some(old_set_up), NOW, true),
            Some(Trouble::DatabaseRefused)
        );
        let mut no_key = health();
        no_key.has_root_key = false;
        assert_eq!(
            trouble(Some(&no_key), &wanted, Some(old_set_up), NOW, true),
            Some(Trouble::NoRootKey)
        );
        assert_eq!(
            trouble(
                Some(&health()),
                &release("3.0.0"),
                Some(old_set_up),
                NOW,
                true
            ),
            Some(Trouble::OtherRelease)
        );
        assert_eq!(
            trouble(Some(&health()), &wanted, Some(old_set_up), NOW, true),
            None
        );
        assert_eq!(trouble(Some(&health()), &wanted, None, NOW, true), None);
        assert_eq!(
            Trouble::read(Trouble::BackupOld.as_str()),
            Some(Trouble::BackupOld)
        );
    }

    #[test]
    fn a_missing_copy_and_a_missing_name_have_their_words() {
        let wanted = release("2.0.0");
        let old_set_up = NOW.checked_sub(SignedDuration::from_hours(96)).unwrap();
        assert_eq!(
            trouble(Some(&health()), &wanted, Some(old_set_up), NOW, false),
            Some(Trouble::NoSealedKey)
        );
        let mut unnamed = health();
        unnamed.root_key = None;
        assert_eq!(
            trouble(Some(&unnamed), &wanted, Some(old_set_up), NOW, false),
            Some(Trouble::RootKeyNotNamed)
        );
        assert_eq!(
            Trouble::read(Trouble::RootKeyNotNamed.as_str()),
            Some(Trouble::RootKeyNotNamed)
        );
        assert_eq!(
            Trouble::read(Trouble::NoSealedKey.as_str()),
            Some(Trouble::NoSealedKey)
        );
    }

    #[test]
    fn the_backup_clock_starts_at_the_first_look_that_saw_it_set_up() {
        let wanted = release("2.0.0");
        let old_set_up = NOW.checked_sub(SignedDuration::from_hours(96)).unwrap();
        let mut stale = health();
        stale.newest_good_at = None;
        assert_eq!(
            trouble(Some(&stale), &wanted, Some(old_set_up), NOW, true),
            Some(Trouble::BackupOld)
        );
        assert_eq!(
            trouble(Some(&stale), &wanted, Some(old_set_up), NOW, false),
            Some(Trouble::BackupOld),
            "a backup older than 72 hours comes first"
        );
        assert_eq!(
            trouble(Some(&stale), &wanted, Some(NOW), NOW, true),
            None,
            "a company just set up needs no backup yet"
        );
        let mut empty = health();
        empty.is_set_up = Some(false);
        empty.newest_good_at = None;
        assert_eq!(
            trouble(Some(&empty), &wanted, Some(old_set_up), NOW, true),
            None
        );
    }
}
