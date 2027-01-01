//! Moving in and out: the database, the health look, and what a moved instance may not do.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::FutureExt;
use jiff::{SignedDuration, Timestamp};
use openmind_core::keys::RootKey;
use openmind_core::moving::{MoveTicket, NewState};
use openmind_core::offline::SealingKey;
use openmind_core::secret::Secret;
use openmind_ports::ambient::Entropy;
use openmind_ports::database::{Database, Sql};
use openmind_store::migrations::migrate_from;
use openmind_testkit::ambient::CountedBytes;

use super::more::{add_in_ring, day_midday, offer_from, running_with_sent_invoice};
use super::*;
use crate::book::life::read_lives;
use crate::book::rows::{at, text};
use crate::fake::{move_standing, offline_key, sealing_key};
use crate::health::watch;
use crate::move_in::{self, MoveTake, MoveTaken, OldSides, TakeAnswer, TicketAsk, TicketPorts};
use crate::run::{Instance, Moving, MovingSide, MovingSureness};

const OLD_ADDRESS: &str = "https://old.example.com";

fn look(book: &Book<Sqlite>, platform: &Platform, clock: &SetClock) {
    watch(book, platform, clock)
        .now_or_never()
        .unwrap()
        .unwrap();
}

fn moving(side: MovingSide, state: &str, to: Option<&str>, may_be_deleted: bool) -> Moving {
    Moving {
        side,
        state: state.to_owned(),
        to: to.map(str::to_owned),
        may_be_deleted,
    }
}

fn add_waiting(book: &Book<Sqlite>, instance_id: &str, now: Timestamp) {
    book.database()
        .transact(|tx| {
            tx.run(
                "INSERT INTO operations
                 (operation_id, instance_id, kind, release, step, state, looks, faults,
                  revision, asked_by, begun_at, due_at, ended_at, last_fault)
                 VALUES ('opr_wait', ?, 'move_in', NULL, 'wait_for_ticket', 'waiting',
                         0, 0, 1, 'ops@example.com', ?, NULL, NULL, NULL)",
                &[text(instance_id), at(now)],
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
}

#[test]
fn migration_three_keeps_rows_of_the_earlier_steps_in_order() {
    let database = Sqlite::new().unwrap();
    migrate_from(&database, &STEPS[..2], NOW, 1).unwrap();
    database
        .transact(|tx| {
            tx.script(
                "INSERT INTO accounts (account_id, company_name, owner_email, created_at)
                 VALUES ('acc_1', 'Harbour Yoga', 'owner@example.com', 0);
                 INSERT INTO releases (release, schema_version, upgrades_from, is_security,
                   notes, archive_sha256, channel, added_at)
                 VALUES ('1.0.0', 1, '1.0.0', 0, '', 'sum', 'offered', 0);
                 INSERT INTO instances (instance_id, account_id, number, name, release, ring,
                   door, state, created_at)
                 VALUES ('ins_1', 'acc_1', 1, 'harbour-yoga', '1.0.0', 1, 'closed',
                   'running', 0);
                 INSERT INTO operations (operation_id, instance_id, kind, release, step, state,
                   looks, faults, revision, asked_by, begun_at, due_at, ended_at, last_fault)
                 VALUES ('opr_1', 'ins_1', 'create', NULL, 'open_door', 'done', 0, 0, 1,
                   'ops@example.com', 0, NULL, 2, NULL),
                   ('opr_2', 'ins_1', 'upgrade', '1.0.0', 'look', 'done', 0, 0, 1,
                   'ops@example.com', 0, NULL, 3, 'last-word');",
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
    let refused = upgrade_from(&database, (STEPS, READABLE_FROM), NOW, Before::Unknown);
    assert_eq!(refused, Err(MigrateFault::NeedsWayBack));
    let book = open(database, DOMAIN, NOW, Before::Kept).unwrap();
    let operations = book.operations("ins_1").unwrap();
    assert_eq!(operations.len(), 2);
    assert_eq!(operations[0].operation_id, "opr_2");
    assert_eq!(
        operations[0].operation.last_fault.as_deref(),
        Some("last-word")
    );
    assert_eq!(operations[1].operation_id, "opr_1");
    assert_eq!(operations[1].operation.step, Step::OpenDoor);
    let row = book.instance("ins_1").unwrap().unwrap();
    assert_eq!((row.moved_at, row.moved_to), (None, None));
}

#[test]
fn a_waiting_operation_holds_the_instance_up_in_every_busy_query() {
    let (book, id, _platform, clock) = running();
    let now = clock.now();
    add_waiting(&book, &id, now);
    assert_eq!(
        begin(&book, &id, Kind::Suspend, now),
        Err(BookFault::Refused(Refusal::Busy))
    );
    assert_eq!(
        book.set_door(&id, Door::Closed, OPERATOR, now),
        Err(BookFault::Refused(Refusal::Busy))
    );
    assert!(
        book.looks_due(now, 10)
            .unwrap()
            .iter()
            .all(|job| job.instance_id != id)
    );
    let other = opened();
    add_company(&other, ACCOUNT, "second@example.com");
    offer_release(&other, "1.0.0", "1.0.0");
    let making = other
        .make_move_in(
            &FreshIds,
            &new_instance(ACCOUNT, "waiting-yoga", "1.0.0"),
            OPERATOR,
            NOW,
        )
        .unwrap();
    other
        .database()
        .transact(|tx| {
            tx.run(
                "UPDATE operations SET step = 'wait_for_ticket', state = 'waiting',
                   due_at = NULL WHERE instance_id = ?",
                &[text(&making)],
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
    assert_eq!(
        other.entry("waiting-yoga.example.com").unwrap(),
        Address::Holding
    );
}

struct OldTaking {
    taken: MoveTaken,
}

#[async_trait::async_trait(?Send)]
impl OldSides for OldTaking {
    async fn take(&self, _from: &str, _take: &MoveTake) -> TakeAnswer {
        TakeAnswer::Taken(self.taken.clone())
    }
}

struct Whole<'a> {
    book: &'a Book<Sqlite>,
    instance_id: &'a str,
    platform: &'a Platform,
    old: &'a OldTaking,
    entropy: &'a CountedBytes,
    sealing: &'a SealingKey,
    instance: &'a Instance,
    ticket: &'a Secret,
    clock: &'a SetClock,
}

impl Whole<'_> {
    fn give(&self) -> move_in::FlowOutcome {
        let ask = TicketAsk {
            instance: self.instance,
            instance_id: self.instance_id,
            ticket: self.ticket,
            now: self.clock.now(),
        };
        let ports = TicketPorts {
            host: self.platform,
            old_sides: self.old,
            book: self.book,
            entropy: self.entropy,
            sealing: self.sealing,
        };
        move_in::give_ticket(ports, &ask).now_or_never().unwrap()
    }
}

fn table_dump(book: &Book<Sqlite>) -> String {
    const QUERIES: &[&str] = &[
        "SELECT coalesce(account_id,'') || '|' || coalesce(company_name,'') || '|' ||
                coalesce(owner_email,'') || '|' || coalesce(created_at,'') || '|' ||
                coalesce(is_ours,'') || '|' || coalesce(standing,'') AS dump FROM accounts",
        "SELECT coalesce(release,'') || '|' || coalesce(upgrades_from,'') || '|' ||
                coalesce(notes,'') || '|' || coalesce(archive_sha256,'') || '|' ||
                coalesce(channel,'') AS dump FROM releases",
        "SELECT coalesce(instance_id,'') || '|' || coalesce(account_id,'') || '|' ||
                coalesce(name,'') || '|' || coalesce(release,'') || '|' ||
                coalesce(door,'') || '|' || coalesce(state,'') || '|' ||
                coalesce(moved_to,'') AS dump FROM instances",
        "SELECT coalesce(operation_id,'') || '|' || coalesce(instance_id,'') || '|' ||
                coalesce(kind,'') || '|' || coalesce(release,'') || '|' ||
                coalesce(step,'') || '|' || coalesce(state,'') || '|' ||
                coalesce(asked_by,'') || '|' || coalesce(last_fault,'') AS dump
         FROM operations",
        "SELECT coalesce(operator,'') || '|' || coalesce(action,'') || '|' ||
                coalesce(subject,'') AS dump FROM operator_audit",
        "SELECT coalesce(instance_id,'') || '|' || coalesce(moving_side,'') || '|' ||
                coalesce(moving_state,'') || '|' || coalesce(moving_to,'') AS dump FROM health",
        "SELECT coalesce(instance_id,'') || '|' || coalesce(root_key,'') || '|' ||
                coalesce(offline_key,'') || '|' || coalesce(sealed,'') AS dump
         FROM sealed_keys",
        "SELECT coalesce(instance_id,'') || '|' || coalesce(on_day,'') || '|' ||
                coalesce(meter,'') AS dump FROM usage_days",
        "SELECT coalesce(release,'') || '|' || coalesce(instance_id,'') AS dump
         FROM rollout_left_out",
        "SELECT coalesce(release,'') || '|' || coalesce(state,'') AS dump FROM rollouts",
        "SELECT coalesce(kind,'') || '|' || coalesce(meter,'') || '|' ||
                coalesce(from_on,'') AS dump FROM rates",
        "SELECT coalesce(from_on,'') || '|' || coalesce(amount_cents,'') AS dump FROM monthly",
        "SELECT coalesce(invoice_id,'') || '|' || coalesce(account_id,'') || '|' ||
                coalesce(month,'') || '|' || coalesce(state,'') || '|' ||
                coalesce(lines_json,'') || '|' || coalesce(due_on,'') AS dump FROM invoices",
        "SELECT coalesce(account_id,'') || '|' || coalesce(invoice_id,'') AS dump FROM notices",
        "SELECT coalesce(name,'') || '|' || coalesce(on_day,'') AS dump FROM sweep_days",
    ];
    let mut all = String::new();
    for sql in QUERIES {
        let rows = book
            .database()
            .look(|tx| tx.rows(sql, &[], |row| row.text("dump")))
            .unwrap();
        for row in rows {
            all.push_str(&row);
            all.push('\n');
        }
    }
    all
}

struct Setup {
    book: Book<Sqlite>,
    id: String,
    platform: Platform,
    clock: SetClock,
    instance: Instance,
    root: RootKey,
    ticket: MoveTicket,
    old: OldTaking,
    ticket_text: Secret,
    sealing: SealingKey,
    entropy: CountedBytes,
}

impl Setup {
    fn new() -> Self {
        let book = opened();
        add_company(&book, ACCOUNT, "owner@example.com");
        offer_release(&book, "1.0.0", "1.0.0");
        let id = book
            .make_move_in(
                &FreshIds,
                &new_instance(ACCOUNT, "harbour-yoga", "1.0.0"),
                OPERATOR,
                NOW,
            )
            .unwrap();
        let platform = Platform::default();
        let clock = SetClock::at(NOW);
        drive(&book, &platform, &clock);
        let row = book.instance(&id).unwrap().unwrap();
        let instance = Instance {
            script: row.name.clone(),
            bucket: format!("instance-{}", row.name),
            hostname: format!("{}.{}", row.name, DOMAIN),
            release: row.release.clone(),
            door: row.door,
            number: row.number,
        };
        let root = RootKey::read(&URL_SAFE_NO_PAD.encode([5_u8; 32])).unwrap();
        let ticket = MoveTicket::new_random([9_u8; 32], OLD_ADDRESS.to_owned());
        let old = OldTaking {
            taken: MoveTaken {
                sealed_root: ticket.seal_root(&root, [9_u8; 12]),
                root_key_name: root.name(),
            },
        };
        let ticket_text = Secret::new(ticket.text().reveal().to_owned());
        *platform.move_standing.borrow_mut() =
            Some(move_standing(OLD_ADDRESS, NewState::Ready, None, false));
        Self {
            book,
            id,
            platform,
            clock,
            instance,
            root,
            ticket,
            old,
            ticket_text,
            sealing: sealing_key(),
            entropy: CountedBytes::default(),
        }
    }

    fn whole(&self) -> Whole<'_> {
        Whole {
            book: &self.book,
            instance_id: &self.id,
            platform: &self.platform,
            old: &self.old,
            entropy: &self.entropy,
            sealing: &self.sealing,
            instance: &self.instance,
            ticket: &self.ticket_text,
            clock: &self.clock,
        }
    }
}

fn simulated_claims() -> (String, String) {
    let simulation = CountedBytes::default();
    let mut claim_bytes = [0_u8; 32];
    simulation.fill(&mut claim_bytes);
    let claim_one = URL_SAFE_NO_PAD.encode(claim_bytes);
    simulation.fill(&mut claim_bytes);
    simulation.fill(&mut claim_bytes);
    (claim_one, URL_SAFE_NO_PAD.encode(claim_bytes))
}

#[test]
fn a_whole_move_in_saves_one_sealed_copy_before_giving_the_key() {
    let setup = Setup::new();
    let operations = setup.book.operations(&setup.id).unwrap();
    assert_eq!(operations[0].operation.state, State::Waiting);
    assert_eq!(operations[0].operation.step, Step::WaitForTicket);
    let first = setup.whole().give();
    assert_eq!(first, move_in::FlowOutcome::KeyOnItsWay);
    assert_eq!(setup.platform.roots_given.get(), 1);
    let copies = setup.book.sealed_keys(OPERATOR, setup.clock.now()).unwrap();
    assert_eq!(copies.len(), 1);
    assert_eq!(
        offline_key()
            .open("harbour-yoga", &copies[0].sealed)
            .unwrap()
            .text()
            .reveal(),
        setup.root.text().reveal()
    );
}

#[test]
fn the_same_ticket_then_begins_the_whole_move_in_once() {
    let setup = Setup::new();
    assert_eq!(setup.whole().give(), move_in::FlowOutcome::KeyOnItsWay);
    let second = setup.whole().give();
    assert_eq!(second, move_in::FlowOutcome::Begun);
    assert_eq!(setup.platform.roots_given.get(), 1);
    let operations = setup.book.operations(&setup.id).unwrap();
    assert_eq!(operations[0].operation.step, Step::Look);
    assert_eq!(operations[0].operation.state, State::Running);
}

#[test]
fn a_whole_move_in_writes_no_secret_in_the_book_or_the_answers() {
    let setup = Setup::new();
    let first = setup.whole().give();
    let second = setup.whole().give();
    let (claim_one, claim_two) = simulated_claims();
    let dump = table_dump(&setup.book);
    let answers = format!("{first:?} {second:?}");
    for secret in [
        setup.ticket.text().reveal().to_owned(),
        setup.ticket.take().reveal().to_owned(),
        claim_one,
        claim_two,
        setup.root.text().reveal().to_owned(),
    ] {
        assert!(!dump.contains(&secret), "the book holds a secret");
        assert!(!answers.contains(&secret), "an answer holds a secret");
    }
}

fn step_past_wait(setup: &Setup, from: Step, to: Step) {
    let waiting = setup.book.waiting_at(&setup.id, from).unwrap().unwrap();
    setup
        .book
        .move_on(
            &waiting.operation_id,
            waiting.revision,
            to,
            setup.clock.now(),
        )
        .unwrap();
}

#[test]
fn a_finished_move_in_runs_and_counts_as_made_from_then() {
    let setup = Setup::new();
    step_past_wait(&setup, Step::WaitForTicket, Step::Look);
    drive(&setup.book, &setup.platform, &setup.clock);
    *setup.platform.move_standing.borrow_mut() =
        Some(move_standing(OLD_ADDRESS, NewState::Rehearsed, None, true));
    step_past_wait(&setup, Step::WaitForWord, Step::Rehearse);
    drive(&setup.book, &setup.platform, &setup.clock);
    setup.platform.is_set_up.set(true);
    *setup.platform.move_standing.borrow_mut() = None;
    *setup.platform.moving.borrow_mut() = None;
    step_past_wait(&setup, Step::WaitForWord, Step::MoveOver);
    drive(&setup.book, &setup.platform, &setup.clock);
    let row = setup.book.instance(&setup.id).unwrap().unwrap();
    assert_eq!(row.state, InstanceState::Running);
    let operations = setup.book.operations(&setup.id).unwrap();
    assert_eq!(operations[0].operation.state, State::Done);
    let lives = setup.book.database().look(read_lives).unwrap();
    let life = lives
        .into_iter()
        .find(|life| life.instance_id == setup.id)
        .unwrap();
    assert_eq!(life.made_at, operations[0].ended_at);
}

#[test]
fn a_look_that_sees_the_old_side_moved_records_it_and_opens_the_door() {
    let (book, id, platform, clock) = running();
    begin(&book, &id, Kind::Suspend, clock.now()).unwrap();
    drive(&book, &platform, &clock);
    clock.pass(SignedDuration::from_secs(1));
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Closed);
    *platform.moving.borrow_mut() = Some(moving(
        MovingSide::Old,
        "moved",
        Some("https://new.example.com"),
        true,
    ));
    let at = clock.now();
    look(&book, &platform, &clock);
    let row = book.instance(&id).unwrap().unwrap();
    assert_eq!(row.moved_at, Some(at));
    assert_eq!(row.moved_to.as_deref(), Some("https://new.example.com"));
    assert_eq!(row.door, Door::Open);
    let health = book.health_of(&id).unwrap().unwrap();
    assert!(health.is_well);
    assert_eq!(health.trouble, None);
    assert_eq!(health.moving.unwrap().state, "moved");
    let door_by = book
        .database()
        .look(|tx| {
            tx.rows(
                "SELECT door_by FROM instances WHERE instance_id = ?",
                &[text(&id)],
                |row| row.text("door_by"),
            )
        })
        .unwrap();
    assert_eq!(door_by, ["operator"]);
}

#[test]
fn a_failed_publish_of_the_open_door_is_tried_again_on_the_next_look() {
    let (book, id, platform, clock) = running();
    begin(&book, &id, Kind::Suspend, clock.now()).unwrap();
    drive(&book, &platform, &clock);
    clock.pass(SignedDuration::from_secs(1));
    platform.calls.set(0);
    platform.fails_at.set(Some((1, false, HostFault::Later)));
    *platform.moving.borrow_mut() = Some(moving(
        MovingSide::Old,
        "moved",
        Some("https://new.example.com"),
        true,
    ));
    let at = clock.now();
    look(&book, &platform, &clock);
    let row = book.instance(&id).unwrap().unwrap();
    assert_eq!(row.moved_at, Some(at));
    assert_eq!(row.door, Door::Closed);
    platform.fails_at.set(None);
    clock.pass(SignedDuration::from_mins(16));
    look(&book, &platform, &clock);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Open);
}

#[test]
fn silence_keeps_moved_at_and_a_clear_answer_clears_it() {
    let (book, id, platform, clock) = running();
    *platform.moving.borrow_mut() = Some(moving(
        MovingSide::Old,
        "moved",
        Some("https://new.example.com"),
        true,
    ));
    let at = clock.now();
    look(&book, &platform, &clock);
    assert_eq!(book.instance(&id).unwrap().unwrap().moved_at, Some(at));
    platform
        .probe_fails
        .borrow_mut()
        .insert("harbour-yoga".to_owned());
    clock.pass(SignedDuration::from_mins(16));
    look(&book, &platform, &clock);
    let row = book.instance(&id).unwrap().unwrap();
    assert_eq!(row.moved_at, Some(at));
    assert_eq!(row.moved_to.as_deref(), Some("https://new.example.com"));
    let heard = book.health_of(&id).unwrap().unwrap();
    assert_eq!(heard.moving.unwrap().state, "moved");
    assert_eq!(heard.trouble, Some(crate::health::Trouble::NoAnswer));
    platform.probe_fails.borrow_mut().clear();
    *platform.moving.borrow_mut() = None;
    clock.pass(SignedDuration::from_mins(16));
    look(&book, &platform, &clock);
    let row = book.instance(&id).unwrap().unwrap();
    assert_eq!((row.moved_at, row.moved_to), (None, None));
}

#[test]
fn a_moved_instance_refuses_changes_and_may_be_deleted_without_a_closed_door() {
    let (book, id, platform, clock) = running();
    *platform.moving.borrow_mut() = Some(moving(
        MovingSide::Old,
        "moved",
        Some("https://new.example.com"),
        false,
    ));
    look(&book, &platform, &clock);
    let now = clock.now();
    assert_eq!(
        begin(&book, &id, Kind::Suspend, now),
        Err(BookFault::Refused(Refusal::Moving))
    );
    assert_eq!(
        begin(&book, &id, Kind::Resume, now),
        Err(BookFault::Refused(Refusal::Moving))
    );
    assert_eq!(
        book.set_door(&id, Door::Closed, OPERATOR, now),
        Err(BookFault::Refused(Refusal::Moving))
    );
    assert_eq!(
        begin(
            &book,
            &id,
            Kind::Upgrade {
                to: release("2.0.0")
            },
            now
        ),
        Err(BookFault::Refused(Refusal::Moving))
    );
    assert_eq!(
        begin(&book, &id, Kind::Delete, now),
        Err(BookFault::Refused(Refusal::Moving))
    );
    book.database()
        .transact(|tx| {
            tx.run(
                "UPDATE health SET moving_may_be_deleted = 1 WHERE instance_id = ?",
                &[text(&id)],
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Open);
    assert!(begin(&book, &id, Kind::Delete, now).is_ok());
}

#[test]
fn an_old_side_stopping_or_a_new_side_going_is_refused_delete_and_upgrade() {
    let (book, id, platform, clock) = running();
    *platform.moving.borrow_mut() = Some(moving(MovingSide::Old, "stopping", None, false));
    look(&book, &platform, &clock);
    assert_eq!(
        begin(&book, &id, Kind::Delete, clock.now()),
        Err(BookFault::Refused(Refusal::Moving))
    );
    assert_eq!(
        begin(
            &book,
            &id,
            Kind::Upgrade {
                to: release("2.0.0")
            },
            clock.now()
        ),
        Err(BookFault::Refused(Refusal::Moving))
    );
    let (book, id, platform, clock) = running();
    *platform.moving.borrow_mut() = Some(moving(
        MovingSide::New,
        "going",
        Some("https://new.example.com"),
        false,
    ));
    look(&book, &platform, &clock);
    assert_eq!(
        begin(&book, &id, Kind::Delete, clock.now()),
        Err(BookFault::Refused(Refusal::Moving))
    );
}

#[test]
fn the_bill_treats_a_moved_instance_as_gone_from_when_it_moved() {
    let (book, id, _platform, clock) = running();
    let moved_at = clock
        .now()
        .checked_add(SignedDuration::from_hours(10))
        .unwrap();
    let deleted_at = clock
        .now()
        .checked_add(SignedDuration::from_hours(20))
        .unwrap();
    book.database()
        .transact(|tx| {
            tx.run(
                "UPDATE instances SET moved_at = ?, moved_to = ? WHERE instance_id = ?",
                &[at(moved_at), text("https://new.example.com"), text(&id)],
            )?;
            tx.run(
                "INSERT INTO operations
                 (operation_id, instance_id, kind, release, step, state, looks, faults,
                  revision, asked_by, begun_at, due_at, ended_at, last_fault)
                 VALUES ('opr_del', ?, 'delete', NULL, 'remove_bucket', 'done', 0, 0, 1,
                         'ops@example.com', 0, NULL, ?, NULL)",
                &[text(&id), at(deleted_at)],
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
    let lives = book.database().look(read_lives).unwrap();
    let life = lives
        .into_iter()
        .find(|life| life.instance_id == id)
        .unwrap();
    assert_eq!(life.deleted_at, Some(moved_at));
    let later = clock
        .now()
        .checked_add(SignedDuration::from_hours(30))
        .unwrap();
    book.database()
        .transact(|tx| {
            tx.run(
                "UPDATE instances SET moved_at = ? WHERE instance_id = ?",
                &[at(later), text(&id)],
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
    let lives = book.database().look(read_lives).unwrap();
    let life = lives
        .into_iter()
        .find(|life| life.instance_id == id)
        .unwrap();
    assert_eq!(life.deleted_at, Some(deleted_at));
}

#[test]
fn an_instance_that_is_only_moving_still_lives_for_the_bill() {
    let (book, id, _platform, clock) = running();
    book.database()
        .transact(|tx| {
            tx.run(
                "INSERT INTO health
                 (instance_id, looked_at, is_well, release, trouble, ill_since,
                  set_up_seen_at, moving_side, moving_state, moving_to,
                  moving_may_be_deleted)
                 VALUES (?, ?, 1, '1.0.0', NULL, NULL, NULL, 'old', 'stopping', NULL, 0)",
                &[text(&id), at(clock.now())],
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
    let lives = book.database().look(read_lives).unwrap();
    let life = lives
        .into_iter()
        .find(|life| life.instance_id == id)
        .unwrap();
    assert_eq!(life.deleted_at, None);
}

#[test]
fn a_rollout_skips_a_moved_instance_in_rings_and_left_behind() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_from(&book, "0.9.0", "0.9.0", false);
    offer_from(&book, "1.0.0", "0.9.0", false);
    let moved = add_in_ring(&book, ACCOUNT, "moved-yoga", "0.9.0", 0);
    let normal = add_in_ring(&book, ACCOUNT, "normal-yoga", "1.0.0", 0);
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    book.database()
        .transact(|tx| {
            tx.run(
                "UPDATE instances SET moved_at = ?, moved_to = ? WHERE instance_id = ?",
                &[
                    at(clock.now()),
                    text("https://new.example.com"),
                    text(&moved),
                ],
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
    offer_from(&book, "2.0.0", "1.0.0", false);
    book.begin_rollout(&release("2.0.0"), OPERATOR, clock.now())
        .unwrap();
    let rolled = book.roll(&FreshIds, clock.now()).unwrap();
    assert_eq!(rolled.began, 1);
    let view = book.rollout_view().unwrap().unwrap();
    assert_eq!(view.left_behind.len(), 0);
    let moved_ops = book.operations(&moved).unwrap();
    assert!(
        moved_ops
            .iter()
            .all(|row| !matches!(row.operation.kind, Kind::Upgrade { .. }))
    );
    let normal_ops = book.operations(&normal).unwrap();
    assert!(
        normal_ops
            .iter()
            .any(|row| matches!(row.operation.kind, Kind::Upgrade { .. }))
    );
}

#[test]
fn a_rollout_does_not_upgrade_a_stopping_old_side_now() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_from(&book, "1.0.0", "1.0.0", false);
    offer_from(&book, "2.0.0", "1.0.0", false);
    let stopping = add_in_ring(&book, ACCOUNT, "stopping-yoga", "1.0.0", 0);
    let normal = add_in_ring(&book, ACCOUNT, "normal-yoga", "1.0.0", 0);
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    book.database()
        .transact(|tx| {
            tx.run(
                "INSERT INTO health
                 (instance_id, looked_at, is_well, release, trouble, ill_since,
                  set_up_seen_at, moving_side, moving_state, moving_to,
                  moving_may_be_deleted)
                 VALUES (?, ?, 1, '1.0.0', NULL, NULL, NULL, 'old', 'stopping', NULL, 0)",
                &[text(&stopping), at(clock.now())],
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
    book.begin_rollout(&release("2.0.0"), OPERATOR, clock.now())
        .unwrap();
    let rolled = book.roll(&FreshIds, clock.now()).unwrap();
    assert_eq!(rolled.began, 1);
    assert!(
        book.operations(&stopping)
            .unwrap()
            .iter()
            .all(|row| !matches!(row.operation.kind, Kind::Upgrade { .. }))
    );
    assert!(
        book.operations(&normal)
            .unwrap()
            .iter()
            .any(|row| matches!(row.operation.kind, Kind::Upgrade { .. }))
    );
}

#[test]
fn overdue_leaves_a_moved_instance_alone() {
    let due = jiff::civil::date(2027, 1, 31);
    let (book, id, _platform, _clock) = running_with_sent_invoice(due);
    book.database()
        .transact(|tx| {
            tx.run(
                "UPDATE instances SET moved_at = ?, moved_to = ? WHERE instance_id = ?",
                &[at(NOW), text("https://new.example.com"), text(&id)],
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
    let day21 = due.checked_add(jiff::ToSpan::days(21)).unwrap();
    let report = book.overdue(&FreshIds, day_midday(day21)).unwrap();
    assert!(!report.changed);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Open);
}

#[test]
fn let_go_works_while_waiting_but_not_at_move_over() {
    let (book, id, _platform, clock) = running();
    let now = clock.now();
    add_waiting(&book, &id, now);
    book.let_go("opr_wait", OPERATOR, now).unwrap();
    let operations = book.operations(&id).unwrap();
    assert_eq!(operations[0].operation.state, State::Failed);
    let (book, id, _platform, clock) = running();
    book.database()
        .transact(|tx| {
            tx.run(
                "INSERT INTO operations
                 (operation_id, instance_id, kind, release, step, state, looks, faults,
                  revision, asked_by, begun_at, due_at, ended_at, last_fault)
                 VALUES ('opr_over', ?, 'move_in', NULL, 'move_over', 'needs_person',
                         0, 0, 1, 'ops@example.com', ?, NULL, NULL, NULL)",
                &[text(&id), at(clock.now())],
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
    assert_eq!(
        book.let_go("opr_over", OPERATOR, clock.now()),
        Err(BookFault::Refused(Refusal::Moving))
    );
}

fn sure_delete(book: &Book<Sqlite>, id: &str, now: Timestamp) -> Result<String, BookFault> {
    let new = NewOperation {
        instance_id: id.to_owned(),
        kind: Kind::Delete,
        sureness: MovingSureness::Sure,
    };
    book.begin(&FreshIds, &new, OPERATOR, now)
}

#[test]
fn a_sure_delete_lets_a_gone_old_side_go_and_keeps_the_rest() {
    let (book, id, platform, clock) = running();
    *platform.moving.borrow_mut() = Some(moving(
        MovingSide::Old,
        "moved",
        Some("https://new.example.com"),
        false,
    ));
    look(&book, &platform, &clock);
    assert_eq!(
        begin(&book, &id, Kind::Delete, clock.now()),
        Err(BookFault::Refused(Refusal::Moving))
    );
    sure_delete(&book, &id, clock.now()).unwrap();
    let audit = book.audit(10).unwrap();
    assert!(
        audit
            .iter()
            .any(|row| row.action == "operation.delete.sure")
    );

    let (book, id, platform, clock) = running();
    *platform.moving.borrow_mut() = Some(moving(MovingSide::Old, "stopping", None, false));
    look(&book, &platform, &clock);
    assert_eq!(
        sure_delete(&book, &id, clock.now()),
        Err(BookFault::Refused(Refusal::Moving))
    );

    let (book, id, platform, clock) = running();
    *platform.moving.borrow_mut() = Some(moving(
        MovingSide::New,
        "rehearsed",
        Some("https://old.example.com"),
        false,
    ));
    look(&book, &platform, &clock);
    assert_eq!(
        sure_delete(&book, &id, clock.now()),
        Err(BookFault::Refused(Refusal::Moving))
    );
}

#[test]
fn a_move_in_ticket_is_used_after_the_wait_or_once_its_key_is_sealed() {
    let setup = Setup::new();
    assert!(!setup.book.move_in_ticket_used(&setup.id).unwrap());
    setup
        .book
        .database()
        .transact(|tx| {
            tx.run(
                "INSERT INTO sealed_keys (instance_id, root_key, offline_key, sealed, made_at)
                 VALUES (?, 'root', 'offline', 'sealed', 0)",
                &[text(&setup.id)],
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
    assert!(setup.book.move_in_ticket_used(&setup.id).unwrap());

    let setup = Setup::new();
    setup
        .book
        .database()
        .transact(|tx| {
            tx.run(
                "UPDATE operations SET step = 'look' WHERE instance_id = ?",
                &[text(&setup.id)],
            )?;
            Ok::<(), DbFault>(())
        })
        .unwrap();
    assert!(setup.book.move_in_ticket_used(&setup.id).unwrap());
}
