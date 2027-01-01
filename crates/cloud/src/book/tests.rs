use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_ports::ambient::{Clock, IdSource};
use openmind_ports::database::{Database, DbFault, Sql};
use openmind_testkit::ambient::{CountedBytes, CountedIds, SetClock};
use openmind_testkit::sqlite::Sqlite;

use super::operations::{Candidate, Standing, may_begin};
use super::*;
use crate::fake::{Platform, sealing_key};
use crate::operation::{Kind, Operation, Release, State, Step};
use crate::run::{Desk, Door, HostFault, NotSaved, Tools, advance};

const NOW: Timestamp = Timestamp::UNIX_EPOCH;
const DOMAIN: &str = "example.com";
const OPERATOR: &str = "ops@example.com";
const ACCOUNT: &str = "acc_harbour";

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct FreshIds;

impl IdSource for FreshIds {
    fn next(&self, prefix: &'static str) -> String {
        let number = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        format!("{prefix}_{number}")
    }
}

fn release(text: &str) -> Release {
    Release::parse(text).unwrap()
}

fn info(version: &str, upgrades_from: &str, sum: &str) -> ReleaseInfo {
    ReleaseInfo {
        release: release(version),
        schema_version: 1,
        upgrades_from: release(upgrades_from),
        is_security: false,
        notes: format!("Release {version}"),
        archive_sha256: sum.to_owned(),
    }
}

fn new_account(account_id: &str, company_name: &str, owner_email: &str) -> NewAccount {
    NewAccount {
        account_id: account_id.to_owned(),
        company_name: company_name.to_owned(),
        owner_email: owner_email.to_owned(),
        is_ours: false,
    }
}

fn new_instance(account_id: &str, name: &str, version: &str) -> NewInstance {
    NewInstance {
        account_id: account_id.to_owned(),
        name: name.to_owned(),
        ring: 1,
        release: release(version),
    }
}

fn opened() -> Book<Sqlite> {
    let database = Sqlite::new().unwrap();
    open(database, DOMAIN, NOW, Before::Unknown).unwrap()
}

fn add_company<D: Database>(book: &Book<D>, account_id: &str, email: &str) {
    let new = new_account(account_id, "Harbour Yoga", email);
    book.add_account(&new, OPERATOR, NOW).unwrap();
}

fn offer_release<D: Database>(book: &Book<D>, version: &str, upgrades_from: &str) {
    let sum = format!("sum-{version}");
    book.add_release(&info(version, upgrades_from, &sum), OPERATOR, NOW)
        .unwrap();
    book.offer(&release(version), OPERATOR, NOW).unwrap();
}

fn add_instance<D: Database>(book: &Book<D>, name: &str, version: &str) -> String {
    book.make_instance(
        &FreshIds,
        &new_instance(ACCOUNT, name, version),
        OPERATOR,
        NOW,
    )
    .unwrap()
}

fn begin<D: Database>(
    book: &Book<D>,
    id: &str,
    kind: Kind,
    now: Timestamp,
) -> Result<String, BookFault> {
    let new = NewOperation {
        instance_id: id.to_owned(),
        kind,
        sureness: crate::run::MovingSureness::Normal,
    };
    book.begin(&FreshIds, &new, OPERATOR, now)
}

fn revision<D: Database>(book: &Book<D>, operation_id: &str) -> i64 {
    book.database()
        .look(|tx| {
            let found = tx.rows(
                "SELECT revision FROM operations WHERE operation_id = ?",
                &[operation_id.into()],
                |row| row.int("revision"),
            )?;
            found
                .into_iter()
                .next()
                .ok_or(DbFault::Corrupt { column: "revision" })
        })
        .unwrap()
}

fn drive<D: Database>(book: &Book<D>, platform: &Platform, clock: &SetClock) {
    let entropy = CountedBytes::default();
    let sealing = sealing_key();
    for _ in 0..500 {
        let next = run_due(book, platform, &sealing, &entropy, clock)
            .now_or_never()
            .unwrap()
            .unwrap();
        let Some(at) = next else {
            return;
        };
        if at > clock.now() {
            clock.pass(at.duration_since(clock.now()));
        }
    }
    panic!("it never ends");
}

fn running() -> (Book<Sqlite>, String, Platform, SetClock) {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let id = add_instance(&book, "harbour-yoga", "1.0.0");
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    platform.is_set_up.set(true);
    (book, id, platform, clock)
}

fn assert_open(book: &Book<Sqlite>, id: &str, platform: &Platform) {
    let row = book.instance(id).unwrap().unwrap();
    assert_eq!((row.state, row.door), (InstanceState::Running, Door::Open));
    assert_eq!(row.release, Some(release("1.0.0")));
    assert_eq!(row.operation.unwrap().operation.state, State::Done);
    assert_eq!(platform.roots_given.get(), 1);
    assert!(platform.buckets.borrow().contains("instance-harbour-yoga"));
    assert!(
        platform
            .hostnames
            .borrow()
            .contains_key("harbour-yoga.example.com")
    );
}

#[test]
fn a_company_is_made_from_nothing_to_an_open_door() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let id = add_instance(&book, "harbour-yoga", "1.0.0");
    let made = book.instance(&id).unwrap().unwrap();
    assert_eq!(
        (made.state, made.door, made.number),
        (InstanceState::Making, Door::Closed, 1)
    );
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    assert_open(&book, &id, &platform);
    assert_eq!(
        book.accounts().unwrap().first().unwrap().owner_email,
        "owner@example.com"
    );
}

#[test]
fn the_domain_is_data_of_the_book() {
    let book = open(Sqlite::new().unwrap(), "studios.test", NOW, Before::Unknown).unwrap();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let id = add_instance(&book, "harbour-yoga", "1.0.0");
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    assert!(book.instance(&id).unwrap().is_some());
    assert!(
        platform
            .hostnames
            .borrow()
            .contains_key("harbour-yoga.studios.test")
    );
    assert!(platform.buckets.borrow().contains("instance-harbour-yoga"));
}

#[test]
fn the_door_moves_between_open_and_read_only_until_an_operation_closes_it() {
    let (book, id, platform, clock) = running();
    book.set_door(&id, Door::ReadOnly, OPERATOR, NOW).unwrap();
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::ReadOnly);
    book.set_door(&id, Door::Open, OPERATOR, NOW).unwrap();
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Open);
    assert_eq!(
        book.set_door(&id, Door::Closed, OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::NotAllowed))
    );
    assert_eq!(
        begin(&book, &id, Kind::Delete, NOW),
        Err(BookFault::Refused(Refusal::StillOpen))
    );
    begin(&book, &id, Kind::Suspend, NOW).unwrap();
    drive(&book, &platform, &clock);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Closed);
    assert_eq!(
        book.set_door(&id, Door::ReadOnly, OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::NotAllowed))
    );
}

struct Losing {
    inner: Sqlite,
    lose_at: Cell<u32>,
    attempts: Cell<u32>,
    lost: Cell<u32>,
}

impl Losing {
    fn new(inner: Sqlite) -> Self {
        Self {
            inner,
            lose_at: Cell::new(0),
            attempts: Cell::new(0),
            lost: Cell::new(0),
        }
    }
}

impl Database for Losing {
    type Tx = <Sqlite as Database>::Tx;

    fn transact<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Self::Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        let attempt = self.attempts.get().saturating_add(1);
        self.attempts.set(attempt);
        if self.lose_at.get() == attempt {
            self.lost.set(self.lost.get().saturating_add(1));
            return Err(DbFault::Unavailable.into());
        }
        self.inner.transact(work)
    }

    fn look<T, E: From<DbFault>>(
        &self,
        work: impl FnOnce(&Self::Tx) -> Result<T, E>,
    ) -> Result<T, E> {
        self.inner.look(work)
    }
}

fn retry<T>(mut work: impl FnMut() -> Result<T, BookFault>) -> T {
    for _ in 0..1000 {
        match work() {
            Ok(value) => return value,
            Err(BookFault::Database(_)) => {}
            Err(other) => panic!("{other:?}"),
        }
    }
    panic!("it never goes on");
}

fn drive_lossy<D: Database>(book: &Book<D>, platform: &Platform, clock: &SetClock) {
    let entropy = CountedBytes::default();
    let sealing = sealing_key();
    for _ in 0..500 {
        let next = match run_due(book, platform, &sealing, &entropy, clock)
            .now_or_never()
            .unwrap()
        {
            Ok(next) => next,
            Err(BookFault::Database(_)) => continue,
            Err(other) => panic!("{other:?}"),
        };
        let Some(at) = next else {
            return;
        };
        if at > clock.now() {
            clock.pass(at.duration_since(clock.now()));
        }
    }
    panic!("it never ends");
}

#[derive(Debug, PartialEq)]
struct Ending {
    state: InstanceState,
    door: Door,
    release: Option<Release>,
    number: u32,
    name: String,
    operations: Vec<(Kind, State)>,
    actions: Vec<String>,
    scripts: BTreeMap<String, Release>,
    buckets: Vec<String>,
}

fn ending<D: Database>(book: &Book<D>, id: &str, platform: &Platform) -> Ending {
    let row = book.instance(id).unwrap().unwrap();
    let operations = book
        .operations(id)
        .unwrap()
        .into_iter()
        .map(|row| (row.operation.kind, row.operation.state))
        .collect();
    let actions = book
        .audit(50)
        .unwrap()
        .into_iter()
        .map(|row| row.action)
        .collect();
    Ending {
        state: row.state,
        door: row.door,
        release: row.release,
        number: row.number,
        name: row.name,
        operations,
        actions,
        scripts: platform.scripts.borrow().clone(),
        buckets: platform.buckets.borrow().iter().cloned().collect(),
    }
}

fn lossy_flow(lose_at: u32) -> (Ending, u32) {
    let book = open(
        Losing::new(Sqlite::new().unwrap()),
        DOMAIN,
        NOW,
        Before::Unknown,
    )
    .unwrap();
    book.database().attempts.set(0);
    book.database().lose_at.set(lose_at);
    let ids = CountedIds::default();
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    retry(|| {
        book.add_account(
            &new_account(ACCOUNT, "Harbour Yoga", "owner@example.com"),
            OPERATOR,
            NOW,
        )
    });
    retry(|| book.add_release(&info("1.0.0", "1.0.0", "sum-1"), OPERATOR, NOW));
    retry(|| book.offer(&release("1.0.0"), OPERATOR, NOW));
    let id = retry(|| {
        book.make_instance(
            &ids,
            &new_instance(ACCOUNT, "harbour-yoga", "1.0.0"),
            OPERATOR,
            NOW,
        )
    });
    drive_lossy(&book, &platform, &clock);
    platform.is_set_up.set(true);
    retry(|| book.add_release(&info("2.0.0", "1.0.0", "sum-2"), OPERATOR, NOW));
    retry(|| book.offer(&release("2.0.0"), OPERATOR, NOW));
    retry(|| {
        let new = NewOperation {
            instance_id: id.clone(),
            kind: Kind::Upgrade {
                to: release("2.0.0"),
            },
            sureness: crate::run::MovingSureness::Normal,
        };
        book.begin(&ids, &new, OPERATOR, NOW)
    });
    drive_lossy(&book, &platform, &clock);
    let ending = ending(&book, &id, &platform);
    (ending, book.database().lost.get())
}

#[test]
fn after_a_lost_keep_the_operation_goes_on_from_where_it_was() {
    let (plain, none) = lossy_flow(0);
    assert_eq!(none, 0);
    let mut lost_some = false;
    let mut stopped_without_loss = false;
    for n in 1..300 {
        let (got, lost) = lossy_flow(n);
        assert_eq!(got, plain, "losing write {n}");
        if lost > 0 {
            lost_some = true;
        } else {
            stopped_without_loss = true;
            break;
        }
    }
    assert!(lost_some);
    assert!(stopped_without_loss);
}

#[test]
fn a_slow_runner_does_not_write_over_a_faster_one() {
    let (book, id, platform, clock) = running();
    offer_release(&book, "2.0.0", "1.0.0");
    let operation_id = begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        clock.now(),
    )
    .unwrap();
    let job = book
        .due(clock.now(), 6)
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    assert_eq!(job.operation.step, Step::BackUp);
    let first = book.kept(&operation_id, job.revision, &clock);
    let entropy = CountedBytes::default();
    let sealing = sealing_key();
    let tools = Tools {
        host: &platform,
        desk: &first,
        entropy: &entropy,
        sealing: &sealing,
    };
    let mut instance = job.instance.clone();
    let mut operation = job.operation.clone();
    for _ in 0..2 {
        let wait = advance(tools, &mut instance, &mut operation)
            .now_or_never()
            .unwrap()
            .unwrap();
        assert_eq!(wait, Some(SignedDuration::ZERO));
    }
    assert_eq!(
        revision(&book, &operation_id),
        job.revision.saturating_add(2)
    );
    let row = book.operations(&id).unwrap().into_iter().next().unwrap();
    assert_eq!(row.operation.state, State::Running);
    assert_eq!(row.operation.step, Step::Look);
    let second = book.kept(&operation_id, job.revision, &clock);
    let lost = second
        .keep(&job.instance, &job.operation)
        .now_or_never()
        .unwrap();
    assert_eq!(lost, Err(NotSaved));
}

#[test]
fn wait_until_counts_and_checks_the_revision() {
    let (book, id, _, clock) = running();
    offer_release(&book, "2.0.0", "1.0.0");
    let operation_id = begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        clock.now(),
    )
    .unwrap();
    let job = book
        .due(clock.now(), 6)
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    let later = clock
        .now()
        .checked_add(SignedDuration::from_secs(30))
        .unwrap();
    book.wait_until(&operation_id, job.revision, later).unwrap();
    assert_eq!(
        revision(&book, &operation_id),
        job.revision.saturating_add(1)
    );
    assert_eq!(
        book.wait_until(&operation_id, job.revision, later),
        Err(BookFault::NotThere)
    );
    assert_eq!(
        revision(&book, &operation_id),
        job.revision.saturating_add(1)
    );
}

struct SteppingClock(Cell<Timestamp>);

impl Clock for SteppingClock {
    fn now(&self) -> Timestamp {
        let now = self.0.get();
        let next = now
            .checked_add(SignedDuration::from_secs(1))
            .unwrap_or(Timestamp::MAX);
        self.0.set(next);
        now
    }
}

#[test]
fn a_wait_counts_from_after_the_step() {
    let (book, id, platform, clock) = running();
    offer_release(&book, "2.0.0", "1.0.0");
    platform.backups_fail.set(true);
    let start = clock.now();
    let operation_id = begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        start,
    )
    .unwrap();
    let stepping = SteppingClock(Cell::new(start));
    let entropy = CountedBytes::default();
    let sealing = sealing_key();
    let next = run_due(&book, &platform, &sealing, &entropy, &stepping)
        .now_or_never()
        .unwrap()
        .unwrap();
    let expected = start.checked_add(SignedDuration::from_secs(17)).unwrap();
    assert_eq!(next, Some(expected));
    let row = book
        .operations(&id)
        .unwrap()
        .into_iter()
        .find(|row| row.operation_id == operation_id)
        .unwrap();
    assert_eq!(row.due_at, Some(expected));
}

#[test]
fn only_one_operation_runs_for_an_instance() {
    let (book, id, platform, clock) = running();
    offer_release(&book, "2.0.0", "1.0.0");
    begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        NOW,
    )
    .unwrap();
    assert_eq!(
        begin(&book, &id, Kind::Suspend, NOW),
        Err(BookFault::Refused(Refusal::Busy))
    );
    drive(&book, &platform, &clock);
    begin(&book, &id, Kind::Suspend, NOW).unwrap();
}

#[test]
fn a_person_holds_others_up_until_it_is_tried_again() {
    let (book, id, platform, clock) = running();
    offer_release(&book, "2.0.0", "1.0.0");
    platform.calls.set(0);
    platform.fails_at.set(Some((0, false, HostFault::NO)));
    let operation_id = begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        NOW,
    )
    .unwrap();
    let entropy = CountedBytes::default();
    let sealing = sealing_key();
    run_due(&book, &platform, &sealing, &entropy, &clock)
        .now_or_never()
        .unwrap()
        .unwrap();
    assert_eq!(
        book.operations(&id)
            .unwrap()
            .first()
            .unwrap()
            .operation
            .state,
        State::NeedsPerson
    );
    assert_eq!(
        begin(&book, &id, Kind::Suspend, NOW),
        Err(BookFault::Refused(Refusal::Busy))
    );
    let before = revision(&book, &operation_id);
    let later = NOW.checked_add(SignedDuration::from_secs(60)).unwrap();
    book.try_again(&operation_id, OPERATOR, later).unwrap();
    assert_eq!(revision(&book, &operation_id), before.saturating_add(1));
    let again = book.operations(&id).unwrap().into_iter().next().unwrap();
    assert_eq!(
        (
            again.operation.state,
            again.operation.begun_at,
            again.due_at,
            again.operation.looks,
            again.operation.faults,
        ),
        (State::Running, later, Some(later), 0, 0)
    );
    platform.fails_at.set(None);
    platform.calls.set(0);
    clock.pass(SignedDuration::from_secs(60));
    drive(&book, &platform, &clock);
    let row = book.instance(&id).unwrap().unwrap();
    assert_eq!(row.release, Some(release("2.0.0")));
    assert_eq!(platform.backup_sinces.borrow().last(), Some(&later));
}

#[test]
fn letting_a_person_go_ends_it_as_failed_and_frees_the_instance() {
    let (book, id, platform, clock) = running();
    offer_release(&book, "2.0.0", "1.0.0");
    platform.calls.set(0);
    platform.fails_at.set(Some((0, false, HostFault::NO)));
    let operation_id = begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        NOW,
    )
    .unwrap();
    let entropy = CountedBytes::default();
    let sealing = sealing_key();
    run_due(&book, &platform, &sealing, &entropy, &clock)
        .now_or_never()
        .unwrap()
        .unwrap();
    assert_eq!(
        begin(&book, &id, Kind::Suspend, NOW),
        Err(BookFault::Refused(Refusal::Busy))
    );
    let before = revision(&book, &operation_id);
    book.let_go(&operation_id, OPERATOR, NOW).unwrap();
    assert_eq!(revision(&book, &operation_id), before.saturating_add(1));
    let gone = book.operations(&id).unwrap().into_iter().next().unwrap();
    assert_eq!(gone.operation.state, State::Failed);
    assert_eq!(gone.ended_at, Some(NOW));
    assert_eq!(
        book.instance(&id).unwrap().unwrap().release,
        Some(release("1.0.0"))
    );
    begin(&book, &id, Kind::Suspend, NOW).unwrap();
}

#[test]
fn try_again_and_let_go_need_someone_waiting() {
    let (book, id, _, clock) = running();
    offer_release(&book, "2.0.0", "1.0.0");
    let operation_id = begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        clock.now(),
    )
    .unwrap();
    assert_eq!(
        book.try_again(&operation_id, OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::NotWaiting))
    );
    assert_eq!(
        book.let_go(&operation_id, OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::NotWaiting))
    );
    assert_eq!(
        book.try_again("missing", OPERATOR, NOW),
        Err(BookFault::NotThere)
    );
    assert_eq!(
        book.let_go("missing", OPERATOR, NOW),
        Err(BookFault::NotThere)
    );
}

#[test]
fn an_ill_release_ends_failed_with_the_old_one() {
    let (book, id, platform, clock) = running();
    offer_release(&book, "2.0.0", "1.0.0");
    platform.ill.borrow_mut().insert("2.0.0".to_owned());
    begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        NOW,
    )
    .unwrap();
    drive(&book, &platform, &clock);
    let row = book.instance(&id).unwrap().unwrap();
    assert_eq!(row.release, Some(release("1.0.0")));
    assert_eq!(row.door, Door::Open);
    assert_eq!(row.operation.unwrap().operation.state, State::Failed);
}

#[test]
fn releases_are_newest_first_by_number_and_keep_their_channel() {
    let book = opened();
    let first = info("1.9.0", "1.0.0", "sum-a");
    let second = info("1.10.0", "1.0.0", "sum-b");
    book.add_release(&first, OPERATOR, NOW).unwrap();
    book.add_release(&first, OPERATOR, NOW).unwrap();
    assert_eq!(book.audit(10).unwrap().len(), 1);
    book.add_release(&second, OPERATOR, NOW).unwrap();
    let wrong = info("1.9.0", "1.0.0", "sum-other");
    assert_eq!(
        book.add_release(&wrong, OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::ReleaseDiffers))
    );
    let order: Vec<_> = book
        .releases()
        .unwrap()
        .into_iter()
        .map(|row| row.release.to_string())
        .collect();
    assert_eq!(order, ["1.10.0", "1.9.0"]);
    assert_eq!(book.releases().unwrap()[0].channel, Channel::New);
    book.offer(&release("1.10.0"), OPERATOR, NOW).unwrap();
    assert_eq!(book.releases().unwrap()[0].channel, Channel::Offered);
    book.withdraw(&release("1.9.0"), OPERATOR, NOW).unwrap();
    assert_eq!(
        book.offer(&release("1.9.0"), OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::Withdrawn))
    );
}

#[test]
fn names_are_checked_and_taken_ones_stay_taken() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let long = "a".repeat(41);
    for name in [
        "ab",
        "a-",
        "1name",
        "Harbour",
        "two--dash",
        "www",
        "openmind",
        "openmind-yoga",
        "with space",
        long.as_str(),
    ] {
        let new = new_instance(ACCOUNT, name, "1.0.0");
        assert_eq!(
            book.make_instance(&FreshIds, &new, OPERATOR, NOW),
            Err(BookFault::Refused(Refusal::NameNotGood)),
            "{name}"
        );
    }
    let new = new_instance(ACCOUNT, "harbour-yoga", "1.0.0");
    book.make_instance(&FreshIds, &new, OPERATOR, NOW).unwrap();
    assert_eq!(
        book.make_instance(&FreshIds, &new, OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::NameTaken))
    );
    book.add_release(&info("2.0.0", "1.0.0", "sum-2"), OPERATOR, NOW)
        .unwrap();
    let new = new_instance(ACCOUNT, "second-studio", "2.0.0");
    assert_eq!(
        book.make_instance(&FreshIds, &new, OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::NotOffered))
    );
}

#[test]
fn accounts_and_rings_are_checked() {
    let book = opened();
    for (company, email) in [
        ("", "owner@example.com"),
        ("   ", "owner@example.com"),
        ("Harbour Yoga", ""),
        ("Harbour Yoga", "no-at"),
        ("Harbour Yoga", "@example.com"),
        ("Harbour Yoga", "owner@"),
        ("Harbour Yoga", "a@b@c"),
    ] {
        let new = new_account("acc_bad", company, email);
        assert_eq!(
            book.add_account(&new, OPERATOR, NOW),
            Err(BookFault::Refused(Refusal::AccountNotGood)),
            "{company} / {email}"
        );
    }
    add_company(&book, ACCOUNT, "owner@example.com");
    let duplicate = new_account("acc_other", "Harbour Yoga", "Owner@Example.com");
    assert_eq!(
        book.add_account(&duplicate, OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::EmailTaken))
    );
    offer_release(&book, "1.0.0", "1.0.0");
    let mut new = new_instance(ACCOUNT, "harbour-yoga", "1.0.0");
    new.ring = 4;
    assert_eq!(
        book.make_instance(&FreshIds, &new, OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::RingNotGood))
    );
}

#[test]
fn numbers_and_names_are_never_used_again_after_a_delete() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let new = new_instance(ACCOUNT, "harbour-yoga", "1.0.0");
    let id = book.make_instance(&FreshIds, &new, OPERATOR, NOW).unwrap();
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    platform.is_set_up.set(true);
    begin(&book, &id, Kind::Suspend, NOW).unwrap();
    drive(&book, &platform, &clock);
    begin(&book, &id, Kind::Delete, NOW).unwrap();
    drive(&book, &platform, &clock);
    let gone = book.instance(&id).unwrap().unwrap();
    assert_eq!(gone.state, InstanceState::Deleted);
    assert_eq!(gone.release, None);
    assert_eq!(gone.number, 1);
    assert_eq!(
        book.make_instance(&FreshIds, &new, OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::NameTaken))
    );
    let second = new_instance(ACCOUNT, "second-studio", "1.0.0");
    let second = book
        .make_instance(&FreshIds, &second, OPERATOR, NOW)
        .unwrap();
    assert_eq!(book.instance(&second).unwrap().unwrap().number, 2);
}

#[test]
fn a_delete_let_go_halfway_leaves_nothing_to_open() {
    let (book, id, platform, clock) = running();
    begin(&book, &id, Kind::Suspend, NOW).unwrap();
    drive(&book, &platform, &clock);
    platform.calls.set(0);
    platform.fails_at.set(Some((3, false, HostFault::NO)));
    let operation_id = begin(&book, &id, Kind::Delete, NOW).unwrap();
    let entropy = CountedBytes::default();
    let sealing = sealing_key();
    run_due(&book, &platform, &sealing, &entropy, &clock)
        .now_or_never()
        .unwrap()
        .unwrap();
    let op = book.operations(&id).unwrap().into_iter().next().unwrap();
    assert_eq!(op.operation.state, State::NeedsPerson);
    book.let_go(&operation_id, OPERATOR, NOW).unwrap();
    let row = book.instance(&id).unwrap().unwrap();
    assert_eq!(
        (row.release, row.door, row.state),
        (None, Door::Closed, InstanceState::Running)
    );
    assert_eq!(
        book.set_door(&id, Door::Open, OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::NothingThere))
    );
    assert_eq!(
        begin(&book, &id, Kind::Resume, NOW),
        Err(BookFault::Refused(Refusal::NothingThere))
    );
    begin(&book, &id, Kind::Delete, NOW).unwrap();
}

#[test]
fn operation_rows_serialize_the_operation_flat() {
    let row = OperationRow {
        operation_id: "opr_1".to_owned(),
        instance_id: "ins_1".to_owned(),
        operation: Operation::begin(Kind::Suspend, NOW),
        asked_by: OPERATOR.to_owned(),
        due_at: Some(NOW),
        ended_at: None,
    };
    let json = serde_json::to_value(&row).unwrap();
    assert_eq!(json["state"], "running");
    assert_eq!(json["kind"], "suspend");
    assert!(json.get("operation").is_none());
}

#[test]
fn refusals_have_api_words() {
    assert_eq!(Refusal::NothingThere.as_str(), "nothing_there");
    assert_eq!(Refusal::NotWaiting.as_str(), "not_waiting");
    assert_eq!(Refusal::RingNotGood.as_str(), "ring_not_good");
    assert_eq!(Refusal::AccountNotGood.as_str(), "account_not_good");
    assert_eq!(Door::read(Door::ReadOnly.as_str()), Some(Door::ReadOnly));
    assert_eq!(
        Channel::read(Channel::Offered.as_str()),
        Some(Channel::Offered)
    );
    assert_eq!(
        InstanceState::read(InstanceState::Deleted.as_str()),
        Some(InstanceState::Deleted)
    );
}

#[test]
fn audit_rows_are_newest_first() {
    let (book, id, platform, clock) = running();
    let later = clock
        .now()
        .checked_add(SignedDuration::from_secs(10))
        .unwrap();
    book.set_door(&id, Door::ReadOnly, OPERATOR, later).unwrap();
    let operation_id = begin(&book, &id, Kind::Suspend, later).unwrap();
    let rows = book.audit(10).unwrap();
    let actions: Vec<_> = rows.iter().map(|row| row.action.as_str()).collect();
    assert_eq!(
        actions,
        [
            "operation.suspend",
            "instance.set_door",
            "instance.make",
            "release.offer",
            "release.add",
            "account.add",
        ]
    );
    assert_eq!(rows[0].subject.as_deref(), Some(operation_id.as_str()));
    assert_eq!(rows[1].subject.as_deref(), Some(id.as_str()));
    assert_eq!(rows[2].subject.as_deref(), Some(id.as_str()));
    assert_eq!(rows[3].subject.as_deref(), Some("1.0.0"));
    assert_eq!(rows[3].operator, OPERATOR);
    assert_eq!(rows[0].at, later);
    assert_eq!(book.audit(1).unwrap().len(), 1);
    drive(&book, &platform, &clock);
}

fn offered_from(upgrades_from: &str) -> Candidate {
    Candidate {
        channel: Channel::Offered,
        upgrades_from: release(upgrades_from),
    }
}

fn open_standing() -> Standing {
    Standing {
        state: InstanceState::Running,
        door: Door::Open,
        release: Some(release("1.0.0")),
        is_busy: false,
        moved_at: None,
        moving: None,
    }
}

#[test]
fn an_operation_may_begin_only_when_it_fits() {
    let open = open_standing();
    let closed = Standing {
        door: Door::Closed,
        ..open.clone()
    };
    let making = Standing {
        state: InstanceState::Making,
        ..open.clone()
    };
    let deleted = Standing {
        state: InstanceState::Deleted,
        ..open.clone()
    };
    let busy = Standing {
        is_busy: true,
        ..open.clone()
    };
    let cases = [
        (&Kind::Delete, &open, None, Err(Refusal::StillOpen)),
        (&Kind::Delete, &closed, None, Ok(())),
        (&Kind::Suspend, &making, None, Err(Refusal::StillMaking)),
        (&Kind::Suspend, &deleted, None, Err(Refusal::Deleted)),
        (&Kind::Suspend, &busy, None, Err(Refusal::Busy)),
    ];
    for (kind, standing, candidate, wanted) in cases {
        assert_eq!(
            may_begin(
                kind,
                standing,
                candidate,
                crate::run::MovingSureness::Normal
            ),
            wanted,
            "{kind:?}"
        );
    }
}

#[test]
fn nothing_but_delete_may_begin_without_a_release() {
    let empty = Standing {
        state: InstanceState::Running,
        door: Door::Closed,
        release: None,
        is_busy: false,
        moved_at: None,
        moving: None,
    };
    let offered = offered_from("1.0.0");
    let cases = [
        (&Kind::Suspend, None, Err(Refusal::NothingThere)),
        (&Kind::Resume, None, Err(Refusal::NothingThere)),
        (
            &Kind::Upgrade {
                to: release("2.0.0"),
            },
            Some(&offered),
            Err(Refusal::NothingThere),
        ),
        (
            &Kind::RollBack {
                to: release("0.9.0"),
            },
            Some(&offered),
            Err(Refusal::NothingThere),
        ),
        (&Kind::Delete, None, Ok(())),
    ];
    for (kind, candidate, wanted) in cases {
        assert_eq!(
            may_begin(kind, &empty, candidate, crate::run::MovingSureness::Normal),
            wanted,
            "{kind:?}"
        );
    }
}

#[test]
fn an_upgrade_needs_a_newer_offered_release_that_is_not_too_far() {
    let open = open_standing();
    let one = offered_from("1.0.0");
    let two = offered_from("2.0.0");
    let cases = [
        (
            &Kind::Upgrade {
                to: release("2.0.0"),
            },
            None,
            Err(Refusal::NotOffered),
        ),
        (
            &Kind::Upgrade {
                to: release("1.0.0"),
            },
            Some(&one),
            Err(Refusal::NotNewer),
        ),
        (
            &Kind::Upgrade {
                to: release("2.0.0"),
            },
            Some(&two),
            Err(Refusal::TooFar),
        ),
        (
            &Kind::Upgrade {
                to: release("2.0.0"),
            },
            Some(&one),
            Ok(()),
        ),
    ];
    for (kind, candidate, wanted) in cases {
        assert_eq!(
            may_begin(kind, &open, candidate, crate::run::MovingSureness::Normal),
            wanted,
            "{kind:?}"
        );
    }
}

#[test]
fn a_roll_back_needs_an_older_release_unless_it_is_the_one_already_run() {
    let open = open_standing();
    let two = Standing {
        release: Some(release("2.0.0")),
        ..open.clone()
    };
    let one = offered_from("1.0.0");
    let withdrawn = Candidate {
        channel: Channel::Withdrawn,
        upgrades_from: release("1.0.0"),
    };
    let cases = [
        (
            &Kind::RollBack {
                to: release("2.0.0"),
            },
            &open,
            Some(&one),
            Err(Refusal::NotOlder),
        ),
        (
            &Kind::RollBack {
                to: release("1.0.0"),
            },
            &two,
            Some(&withdrawn),
            Err(Refusal::Withdrawn),
        ),
        (
            &Kind::RollBack {
                to: release("1.0.0"),
            },
            &open,
            Some(&withdrawn),
            Ok(()),
        ),
    ];
    for (kind, standing, candidate, wanted) in cases {
        assert_eq!(
            may_begin(
                kind,
                standing,
                candidate,
                crate::run::MovingSureness::Normal
            ),
            wanted,
            "{kind:?}"
        );
    }
}

mod final_round;
mod mending;
mod more;
mod moving;
mod sealed;
