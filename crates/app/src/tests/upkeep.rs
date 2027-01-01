//! The facts of an instance and asking it for a backup, on the real SQL.

use openmind_core::backup::Manifest;
use openmind_core::id::Backup;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{Ending, Store};

use super::*;
use crate::upkeep::{ask_for_backup, facts};

fn time(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn checked(studio: &Studio, id: &Id<Backup>, at: Timestamp) {
    let manifest = Manifest {
        form: openmind_core::backup::FORM,
        backup_id: id.clone(),
        schema_version: 1,
        parts: 0,
        tables: Vec::new(),
        until: None,
        is_rebuilt: false,
        company: None,
    };
    studio
        .store
        .change(&mut |repos| {
            repos.backups().start(id, 1, at)?;
            repos.backups().checked(&manifest, 0)?;
            Ok(Ending::Keep)
        })
        .unwrap();
}

fn copying(studio: &Studio, id: &Id<Backup>, at: Timestamp) {
    studio
        .store
        .change(&mut |repos| {
            repos.backups().start(id, 1, at)?;
            Ok(Ending::Keep)
        })
        .unwrap();
}

fn failing(studio: &Studio, job: JobName, at: Timestamp) {
    studio
        .store
        .change(&mut |repos| {
            repos.jobs().failed(job, &"down", at)?;
            Ok(Ending::Keep)
        })
        .unwrap();
}

#[test]
fn facts_are_empty_before_there_is_a_company() {
    let studio = Studio::empty();
    let found = facts(&studio.store).unwrap();
    assert!(!found.is_set_up);
    assert_eq!(found.backup.newest_good_at, None);
    assert_eq!(found.backup.newest_good_id, None);
    assert!(!found.backup.is_failing);
    assert!(!found.backup.is_running);
}

#[test]
fn facts_say_what_is_set_up_and_which_backup_is_newest_good() {
    let studio = Studio::set_up();
    let found = facts(&studio.store).unwrap();
    assert!(found.is_set_up);
    assert!(!found.backup.is_failing);
    assert!(!found.backup.is_running);

    let one = id::<Backup>(1);
    let two = id::<Backup>(2);
    let three = id::<Backup>(3);
    checked(&studio, &one, time("2027-01-03T08:00:00Z"));
    checked(&studio, &two, time("2027-01-05T08:00:00Z"));
    copying(&studio, &three, time("2027-01-06T08:00:00Z"));
    failing(&studio, JobName::BackUp, time("2027-01-06T08:00:00Z"));

    let found = facts(&studio.store).unwrap();
    let newest_at = time("2027-01-05T08:00:00Z");
    assert_eq!(found.backup.newest_good_at, Some(newest_at));
    assert_eq!(found.backup.newest_good_id, Some(two));
    assert!(found.backup.is_failing);
    assert!(found.backup.is_running);
}

#[test]
fn asking_for_a_backup_hurries_it() {
    let studio = Studio::set_up();
    let now = time("2027-01-05T14:00:00Z");
    ask_for_backup(&studio.store, now).unwrap();
    let mut due = Vec::new();
    studio
        .store
        .look(&mut |repos| {
            due = repos.jobs().due(&[JobName::BackUp], now)?;
            Ok(())
        })
        .unwrap();
    let names: Vec<_> = due.iter().map(|row| row.name).collect();
    assert_eq!(names, [JobName::BackUp]);
}

#[test]
fn a_backup_being_copied_is_running() {
    let studio = Studio::empty();
    let one = id::<Backup>(1);
    copying(&studio, &one, time("2027-01-05T08:00:00Z"));
    let found = facts(&studio.store).unwrap();
    assert!(found.backup.is_running);
    assert_eq!(found.backup.newest_good_at, None);
    assert_eq!(found.backup.newest_good_id, None);
}

#[test]
fn a_backup_that_fails_after_it_was_asked_for_is_told_from_those_before() {
    let studio = Studio::set_up();
    let now = time("2027-01-05T14:00:00Z");
    let tries = || facts(&studio.store).unwrap().backup.failed_tries;
    assert_eq!(tries(), 0);
    failing(&studio, JobName::TryBackup, now);
    assert_eq!(tries(), 0);
    failing(&studio, JobName::BackUp, now);
    assert_eq!(tries(), 1);
    let begins = studio.store.change(&mut |repos| {
        repos.jobs().begin(JobName::BackUp, now)?;
        Ok(Ending::Keep)
    });
    begins.unwrap();
    assert_eq!(tries(), 1);
    failing(&studio, JobName::BackUp, now);
    assert_eq!(tries(), 2);
}
