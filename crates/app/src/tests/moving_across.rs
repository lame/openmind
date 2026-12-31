//! The new side of a move, talking to the old side through a stand-in that uses the old side's own
//! functions and a memory bucket.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use async_trait::async_trait;
use futures_util::{FutureExt, StreamExt, stream};
use jiff::{SignedDuration, Timestamp};
use openmind_contract::moving::{
    MakeMoveTicket, MoveAsksOther, MoveGiveOver, MoveStop, MoveTake, OldOrNew,
};
use openmind_contract::problem::Param;
use openmind_contract::sign_in::Token;
use openmind_contract::upkeep::{BackupAsked, RestoreAnswer, RestoreRefusal};
use openmind_core::access::OwnWork;
use openmind_core::backup::{Manifest, Seal, TableSum, Tally, Unpacker};
use openmind_core::id::{Backup, Id};
use openmind_core::keys::{Purpose, RootKey, token_hash};
use openmind_core::media::mark;
use openmind_core::moving::{MoveFault, MoveTicket, NewSide, NewState, Question, check_other};
use openmind_core::secret::Secret;
use openmind_core::variable::Values;
use openmind_ports::ambient::Clock;
use openmind_ports::backups::{
    Archive, BucketEntry, BucketObject, BucketObjects, BucketPage, Copier, Replacer, TrialRestore,
};
use openmind_ports::database::DbFault;
use openmind_ports::moving::{OldFault, OldInstance, OldInstances, OldObject, OldRefusal};
use openmind_ports::repos::moves::{MoveNow, MoveStood};
use openmind_ports::repos::{Ending, Store};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use openmind_store::backup::restore as restore_in_trial;
use openmind_store::repos::SqlStore;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::sqlite::Sqlite;

use super::office::{ANA, Office};
use super::second_factor::read;
use super::*;
use crate::action::{Ask, Stop};
use crate::backups::{Tools, run_due};
use crate::moving::door::{self, CallOff};
use crate::moving::new::{World, run};
use crate::moving::noes;
use crate::moving::old::{self, RestorePlace, World as OldWorld};
use crate::restore::{Restoring, other_side_gone, restore};

const OLD: &str = "https://studio.example";
const NEW: &str = "https://new.example.com";
const CLAIM: &str = "the-claim-the-new-side-keeps";
const START: &str = "2027-01-05T14:00:00Z";

fn start() -> Timestamp {
    START.parse().unwrap()
}

const RICH_SQL: &str = r#"
INSERT INTO authenticators (person_id, secret_sealed, last_step, confirmed_at)
VALUES ('per_00000000010000000000000000', 'sealed', 1, 0);
INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary, sign_in)
VALUES ('cnt_00000000010000000000000000', 'per_00000000010000000000000000', 'email', 'ana@example.com', 1, 1),
       ('cnt_00000000020000000000000000', 'per_00000000020000000000000000', 'email', 'bo@example.com', 1, 1);
INSERT INTO files (file_id, r2_key, purpose, media_type, bytes, sha256, visibility, person_id, created_at)
VALUES ('fil_00000000010000000000000000', 'fil_00000000010000000000000000/0', 'image', 'image/jpeg', 7,
        'a-sha-of-the-picture', 'public', NULL, 0);
INSERT INTO services (service_id, kind, slug, copy_json, minutes, default_capacity, delivery, archived_at, version)
VALUES ('ser_00000000010000000000000000', 'class', 'harbour-yoga', '{}', 60, 10, 'in_person', NULL, 1);
INSERT INTO sessions (session_id, service_id, studio_id, starts_at, ends_at, local_on, local_time, capacity, state, place, version)
VALUES ('ses_00000000010000000000000000', 'ser_00000000010000000000000000', 'stu_00000000010000000000000000',
        1799157600000, 1799159400000, '2027-01-05', '09:00', 10, 'open', 'studio', 1);
INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode, state, source, created_at, version)
VALUES ('boo_00000000010000000000000000', 'ses_00000000010000000000000000', 'per_00000000020000000000000000',
        'in_person', 'booked', 'client', 0, 1);
INSERT INTO products (product_id, merchant_id, kind, copy_json, terms_json, digital, on_sale, version)
VALUES ('pro_00000000010000000000000000', 'mer_00000000010000000000000000', 'membership', '{}', '{}', 'none', 1, 1);
INSERT INTO payment_methods (payment_method_id, person_id, merchant_id, provider_ref, kind, brand, last4, is_default, state)
VALUES ('pme_00000000010000000000000000', 'per_00000000020000000000000000', 'mer_00000000010000000000000000',
        'pm_1', 'card', 'visa', '4242', 1, 'usable');
INSERT INTO memberships (membership_id, person_id, payer_id, product_id, merchant_id, studio_id, state, terms_json,
  payment_method_id, anchor_day, started_on, next_bill_on, created_at, version)
VALUES ('mem_00000000010000000000000000', 'per_00000000020000000000000000', 'per_00000000020000000000000000',
        'pro_00000000010000000000000000', 'mer_00000000010000000000000000', 'stu_00000000010000000000000000',
        'active', '{}', 'pme_00000000010000000000000000', 5, '2027-01-01', '2027-02-01', 0, 1);
INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, channel, state, currency,
  subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents, created_at, version)
VALUES ('ord_00000000010000000000000000', 1, 'mer_00000000010000000000000000', 'stu_00000000010000000000000000',
        'per_00000000020000000000000000', 'web', 'awaiting_payment', 'USD', 2500, 0, 0, 0, 2500, 0, 1);
INSERT INTO payments (payment_id, order_id, merchant_id, tender, amount_cents, platform_fee_base_cents, state, attempt,
  idempotency_key, created_at)
VALUES ('pay_00000000010000000000000000', 'ord_00000000010000000000000000', 'mer_00000000010000000000000000',
        'card', 2500, 2500, 'uncertain', 1, 'pay-key-1', 0);
INSERT INTO gift_cards (gift_card_id, merchant_id, code_hash, code_sealed, amount_cents, state, created_at)
VALUES ('gft_00000000010000000000000000', 'mer_00000000010000000000000000', 'gift-hash-1', 'sealed-gift-1',
        5000, 'active', 0);
INSERT INTO consents (person_id, channel, purpose, state, evidence, at) VALUES
  ('per_00000000010000000000000000', 'email', 'marketing', 'granted', 'settings', 0),
  ('per_00000000020000000000000000', 'email', 'marketing', 'granted', 'settings', 0);
INSERT INTO campaigns (campaign_id, studio_id, name, audience_json, letters_json, state, send_at, origin,
  author_id, approved_by, created_at, version)
VALUES ('cam_00000000010000000000000000', 'stu_00000000010000000000000000', 'Spring', '{}', '{}', 'scheduled',
        1799157600000, 'https://studio.example', 'per_00000000010000000000000000',
        'per_00000000010000000000000000', 0, 1);
INSERT INTO auto_emails (studio_id, occasion, is_on, number, link, letters_json, origin, approved_by, version)
VALUES ('stu_00000000010000000000000000', 'birthday', 1, 1, 'https://studio.example/offers', '{}',
        'https://studio.example', 'per_00000000010000000000000000', 1);
INSERT INTO live_events (live_event_id, studio_id, kind, copy_json, language, starts_at, ends_at, at_once, seats,
  elsewhere, origin, made_by, created_at, version)
VALUES ('liv_00000000010000000000000000', 'stu_00000000010000000000000000', 'webinar', '{}', 'en',
        1799157600000, 1799159400000, 0, 10, 'https://studio.example/elsewhere',
        'https://studio.example', 'per_00000000010000000000000000', 0, 1);
INSERT INTO auth_challenges (challenge_id, kind, subject_hash, data_json, attempts_left, expires_at)
VALUES ('cha_00000000010000000000000000', 'email_code', 'subject', '{"typed_at":"https://studio.example/sign-in"}', 3, 0);
INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state, run_after, give_up_at, created_at)
VALUES ('eff_00000000090000000000000000', 'SendReceipt',
        '{"kind":"SendReceipt","about":{"order":"ord_00000000010000000000000000","refund":null}}',
        'background', 'receipt-once', 'safe', 'receipt', 'waiting', 1799157600000, 4102444800000, 0);
"#;

#[derive(Debug, Default)]
struct MemoryBucket {
    kept: RefCell<BTreeMap<String, Vec<u8>>>,
}

impl MemoryBucket {
    fn put_bytes(&self, name: &str, bytes: Vec<u8>) {
        self.kept.borrow_mut().insert(name.to_owned(), bytes);
    }

    fn has(&self, name: &str) -> bool {
        self.kept.borrow().contains_key(name)
    }

    fn remove_name(&self, name: &str) {
        self.kept.borrow_mut().remove(name);
    }
}

#[async_trait(?Send)]
impl Archive for MemoryBucket {
    async fn put(&self, name: &str, bytes: Vec<u8>) -> Result<(), ServiceFault> {
        self.put_bytes(name, bytes);
        Ok(())
    }

    async fn get(&self, name: &str) -> Result<Option<Vec<u8>>, ServiceFault> {
        Ok(self.kept.borrow().get(name).cloned())
    }

    async fn names(&self, start: &str) -> Result<Vec<String>, ServiceFault> {
        Ok(self
            .kept
            .borrow()
            .keys()
            .filter(|name| name.starts_with(start))
            .cloned()
            .collect())
    }

    async fn remove(&self, name: &str) -> Result<(), ServiceFault> {
        self.remove_name(name);
        Ok(())
    }

    async fn remove_all(&self, start: &str) -> Result<(), ServiceFault> {
        self.kept
            .borrow_mut()
            .retain(|name, _| !name.starts_with(start));
        Ok(())
    }
}

#[async_trait(?Send)]
impl BucketObjects for MemoryBucket {
    async fn page(&self, cursor: Option<&str>, at_most: u32) -> Result<BucketPage, ServiceFault> {
        let kept = self.kept.borrow();
        let all: Vec<BucketEntry> = kept
            .iter()
            .filter(|(name, _)| cursor.is_none_or(|last| name.as_str() > last))
            .map(|(name, bytes)| BucketEntry {
                name: name.clone(),
                size_bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
                etag: mark(bytes),
            })
            .collect();
        let limit = usize::try_from(at_most).unwrap_or(usize::MAX);
        let items: Vec<BucketEntry> = all.iter().take(limit).cloned().collect();
        let next = (all.len() > limit)
            .then(|| items.last().map(|entry| entry.name.clone()))
            .flatten();
        Ok(BucketPage {
            items,
            cursor: next,
        })
    }

    async fn object(&self, name: &str) -> Result<Option<BucketObject>, ServiceFault> {
        let Some(bytes) = self.kept.borrow().get(name).cloned() else {
            return Ok(None);
        };
        let size_bytes = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        Ok(Some(BucketObject {
            etag: mark(&bytes),
            size_bytes,
            bytes: Box::pin(stream::once(async move { Ok(bytes) })),
        }))
    }
}

#[derive(Debug)]
struct Trial<'a> {
    bucket: &'a MemoryBucket,
    root: RootKey,
    forgets: Rc<Cell<bool>>,
}

#[async_trait(?Send)]
impl TrialRestore for Trial<'_> {
    async fn run(&self, manifest: &Manifest) -> Result<Option<Vec<TableSum>>, ServiceFault> {
        let seal = Seal {
            root: &self.root,
            backup: &manifest.backup_id,
        };
        let parts = crate::backups::fetch(self.bucket, seal, manifest.parts).await?;
        let database = Sqlite::new().unwrap();
        let when = (manifest.schema_version, Timestamp::UNIX_EPOCH);
        let broken = |_| DbFault::Corrupt { column: "backup" };
        let restored = restore_in_trial(&database, when, |each| {
            let mut unpacker = Unpacker::default();
            for part in &parts {
                unpacker.add(part, each).map_err(broken)?;
            }
            unpacker.finish(each).map_err(broken)
        });
        if restored.is_err() {
            return Ok(None);
        }
        if self.forgets.get() {
            database
                .transact(|tx| tx.script("DELETE FROM role_grants"))
                .unwrap();
        }
        let mut tally = Tally::default();
        let copied = SqlStore(database).copy_out(&mut |line| {
            tally.add(line);
            Ok(())
        });
        if copied.is_err() {
            return Ok(None);
        }
        Ok(Some(tally.finish()))
    }
}

struct NoTrial;

#[async_trait(?Send)]
impl TrialRestore for NoTrial {
    async fn run(&self, _manifest: &Manifest) -> Result<Option<Vec<TableSum>>, ServiceFault> {
        Ok(None)
    }
}

struct OldData {
    office: Office,
    root: RootKey,
    claim: String,
    bucket: MemoryBucket,
    world: RefCell<OldWorld>,
    clock: Rc<SetClock>,
}

impl OldData {
    fn now(&self) -> Timestamp {
        self.clock.now()
    }

    fn back_up(&self) {
        let now = self.now();
        let ask = Ask {
            now,
            ..self.office.studio.ask(&Actor::Job(OwnWork::TimedJobs))
        };
        let tools = Tools {
            store: &self.office.studio.store,
            copier: &self.office.studio.store,
            archive: &self.bucket,
            trial: &NoTrial,
        };
        let done = run_due(tools, &ask).now_or_never().expect("due jobs run");
        done.unwrap();
    }
}

fn service_fault() -> OldFault {
    OldFault::Service(ServiceFault {
        service: Service::MoveOther,
        step: Step("move.call"),
        kind: FaultKind::Down,
        status: Some(503),
        code: None,
        retry_after: None,
    })
}

fn refused(stop: Stop) -> OldFault {
    match stop {
        Stop::Refused(refusal) | Stop::RefusedAndNoted(refusal) => {
            let reason = refusal.params.get("reason").map(|param| match param {
                Param::Text(text) => text.clone(),
                Param::Number(number) => number.to_string(),
            });
            OldFault::Refused(OldRefusal {
                code: refusal.code,
                reason,
            })
        }
        Stop::Db(_) => service_fault(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum When {
    NotArrived,
    AnswerLost,
    AnswerLostThenRestart,
    CalledOffBefore,
    CalledOffAfter,
}

#[derive(Debug, Default)]
struct Faults {
    calls: Cell<usize>,
    plan: RefCell<Option<(usize, When)>>,
    fired: Cell<bool>,
}

struct OldClient {
    data: Rc<OldData>,
    new: Rc<Studio>,
    faults: Rc<Faults>,
}

impl OldClient {
    fn begin(&self) -> Result<usize, OldFault> {
        let n = self.faults.calls.get().saturating_add(1);
        self.faults.calls.set(n);
        let plan = *self.faults.plan.borrow();
        if let Some((at, When::NotArrived)) = plan
            && at == n
        {
            *self.faults.plan.borrow_mut() = None;
            self.faults.fired.set(true);
            return Err(service_fault());
        }
        if let Some((at, When::CalledOffBefore)) = plan
            && at == n
        {
            self.call_off();
        }
        Ok(n)
    }

    /// Someone calls the move off while this call is under way, as the door does it.
    fn call_off(&self) {
        *self.faults.plan.borrow_mut() = None;
        self.faults.fired.set(true);
        let now = self.data.now();
        let store = &self.new.store;
        let side = door::current(store).unwrap().expect("a move");
        match door::call_off(&side, now).unwrap() {
            CallOff::NotThere => {}
            CallOff::Failed(next) | CallOff::Owing(next) => door::save(store, &next, now).unwrap(),
            CallOff::Arrived => {
                let works = side.stop_number.as_deref().is_some_and(|number| {
                    old::let_go(
                        &self.data.office.studio.store,
                        &self.data.claim,
                        number,
                        now,
                    )
                    .is_ok()
                });
                if works {
                    let next = door::failed(&side, MoveFault::CalledOff, now).unwrap();
                    store.throw_away(now, &next).unwrap();
                }
            }
        }
    }

    fn lose<T>(&self, n: usize, result: Result<T, OldFault>) -> Result<T, OldFault> {
        let plan = *self.faults.plan.borrow();
        if let Some((at, kind)) = plan
            && at == n
            && kind == When::CalledOffAfter
        {
            self.call_off();
            return result;
        }
        if let Some((at, kind)) = plan
            && at == n
            && kind != When::NotArrived
        {
            *self.faults.plan.borrow_mut() = None;
            self.faults.fired.set(true);
            return Err(service_fault());
        }
        result
    }

    fn state_now(&self) -> Result<openmind_contract::moving::MoveState, Stop> {
        let now = self.data.now();
        old::state(
            &self.data.office.studio.store,
            &self.data.claim,
            &self.data.world.borrow(),
            0,
            now,
        )
    }

    fn give_over_now(
        &self,
        number: &str,
        backup: &Id<Backup>,
    ) -> Result<openmind_contract::moving::MoveGivenOver, Stop> {
        let now = self.data.now();
        old::give_over(
            &self.data.office.studio.store,
            &self.data.claim,
            &MoveGiveOver {
                number: number.to_owned(),
                backup_id: backup.clone(),
            },
            now,
        )
    }
}

#[async_trait(?Send)]
impl OldInstance for OldClient {
    async fn state(&self) -> Result<openmind_contract::moving::MoveState, OldFault> {
        let n = self.begin()?;
        let result = self.state_now().map_err(refused);
        self.lose(n, result)
    }

    async fn ask_backup(&self) -> Result<BackupAsked, OldFault> {
        let n = self.begin()?;
        let now = self.data.now();
        let result = match old::backup(&self.data.office.studio.store, &self.data.claim, now) {
            Ok(asked) => {
                self.data.back_up();
                Ok(asked)
            }
            Err(stop) => Err(refused(stop)),
        };
        self.lose(n, result)
    }

    async fn names(
        &self,
        cursor: Option<&str>,
    ) -> Result<openmind_contract::moving::MoveNames, OldFault> {
        let n = self.begin()?;
        let now = self.data.now();
        let result = old::names(
            &self.data.bucket,
            &self.data.office.studio.store,
            &self.data.claim,
            cursor,
            now,
        )
        .await
        .map_err(refused);
        self.lose(n, result)
    }

    async fn object(&self, name: &str) -> Result<OldObject, OldFault> {
        let n = self.begin()?;
        let now = self.data.now();
        let found = match old::object(
            &self.data.bucket,
            &self.data.office.studio.store,
            &self.data.claim,
            name,
            now,
        )
        .await
        {
            Ok(found) => found,
            Err(stop) => return Err(refused(stop)),
        };
        let mut chunks = found.bytes;
        let mut bytes = Vec::new();
        while let Some(chunk) = chunks.next().await {
            match chunk {
                Ok(part) => bytes.extend(part),
                Err(fault) => return Err(OldFault::Service(fault)),
            }
        }
        self.lose(
            n,
            Ok(OldObject {
                bytes,
                etag: found.etag,
            }),
        )
    }

    async fn stop_work(
        &self,
        number: &str,
    ) -> Result<openmind_contract::moving::MoveStopped, OldFault> {
        let n = self.begin()?;
        let now = self.data.now();
        let result = old::stop_work(
            &self.data.office.studio.store,
            &self.data.claim,
            &MoveStop {
                number: number.to_owned(),
            },
            now,
        )
        .map_err(refused);
        self.lose(n, result)
    }

    async fn let_go(&self, number: &str) -> Result<(), OldFault> {
        let n = self.begin()?;
        let now = self.data.now();
        let result = old::let_go(
            &self.data.office.studio.store,
            &self.data.claim,
            number,
            now,
        )
        .map_err(refused);
        self.lose(n, result)
    }

    async fn give_over(
        &self,
        number: &str,
        backup: &Id<Backup>,
    ) -> Result<openmind_contract::moving::MoveGivenOver, OldFault> {
        let n = self.begin()?;
        let result = self.give_over_now(number, backup).map_err(refused);
        self.lose(n, result)
    }

    async fn live(&self) -> Result<(), OldFault> {
        let n = self.begin()?;
        let now = self.data.now();
        let result =
            old::live(&self.data.office.studio.store, &self.data.claim, now).map_err(refused);
        self.lose(n, result)
    }

    async fn other(
        &self,
        question: &str,
        from: &str,
    ) -> Result<openmind_contract::moving::MoveOtherAnswer, OldFault> {
        let n = self.begin()?;
        let now = self.data.now();
        let result = old::other(
            &self.data.office.studio.store,
            (&self.data.root, OLD),
            &MoveAsksOther {
                question: question.to_owned(),
                from: from.to_owned(),
            },
            now,
        )
        .map_err(refused);
        self.lose(n, result)
    }
}

struct Factory {
    client: Rc<OldClient>,
}

impl OldInstances for Factory {
    fn at(&self, _address: &str, _claim: &Secret) -> Rc<dyn OldInstance> {
        let client: Rc<dyn OldInstance> = self.client.clone();
        client
    }
}

fn take_body(ticket: &MoveTicket, claim: &str) -> MoveTake {
    let take = ticket.take();
    MoveTake {
        take: Token(Secret::new(take.reveal().to_owned())),
        origin: NEW.to_owned(),
        claim_hash: token_hash(claim),
    }
}

fn old_data() -> OldData {
    let office = Office::open();
    office.studio.script(RICH_SQL);
    let made: openmind_contract::moving::MoveTicketMade = read(office.act(ANA, &MakeMoveTicket {}));
    let ticket = MoveTicket::read(made.ticket.0.reveal()).unwrap();
    let now = office.now;
    let ask = Ask {
        now,
        ..office.studio.ask(&Actor::Visitor)
    };
    assert!(old::take(&office.studio.store, &take_body(&ticket, CLAIM), &ask).is_ok());
    let root = office.studio.secrets.root.clone();
    let world = OldWorld {
        release: Some("2026.12.26".to_owned()),
        email_from: Some("studio@example.com".to_owned()),
        given: Values::default(),
        root_key_name: Some(root.name()),
    };
    let bucket = MemoryBucket::default();
    bucket.put_bytes("fil_00000000010000000000000000/0", b"picture".to_vec());
    OldData {
        office,
        root,
        claim: CLAIM.to_owned(),
        bucket,
        world: RefCell::new(world),
        clock: Rc::new(SetClock::at(now)),
    }
}

struct Test {
    old: Rc<OldData>,
    new: Rc<Studio>,
    new_bucket: Rc<MemoryBucket>,
    clock: Rc<SetClock>,
    faults: Rc<Faults>,
    forgets: Rc<Cell<bool>>,
    now: Timestamp,
}

fn fresh() -> Test {
    let old = Rc::new(old_data());
    let clock = Rc::clone(&old.clock);
    let now = clock.now();
    let new = Rc::new(Studio::empty());
    let sealed = new
        .secrets
        .root
        .seal(
            Purpose::MoveClaim,
            "",
            &Secret::new(CLAIM.to_owned()),
            [0_u8; 24],
        )
        .unwrap();
    let side = NewSide::begin(OLD.to_owned(), NEW.to_owned(), sealed, now)
        .rehearse(None, None, now)
        .unwrap();
    new.store
        .change(&mut |repos| {
            repos.moves().set_new(&side, now)?;
            Ok(Ending::Keep)
        })
        .unwrap();
    Test {
        old,
        new,
        new_bucket: Rc::new(MemoryBucket::default()),
        clock,
        faults: Rc::new(Faults::default()),
        forgets: Rc::new(Cell::new(false)),
        now,
    }
}

impl Test {
    fn world<'a>(&'a self, factory: &'a Factory, trial: &'a Trial<'a>) -> World<'a> {
        World {
            store: &self.new.store,
            copier: &self.new.store,
            archive: &*self.new_bucket,
            ours: &*self.new_bucket,
            trial,
            replacer: &self.new.store,
            old_sides: factory,
            root: &self.new.secrets.root,
            ids: &self.new.ids,
            entropy: &self.new.bytes,
            clock: &*self.clock,
        }
    }

    async fn run_eng(&self) -> Result<Option<Timestamp>, DbFault> {
        let client = Rc::new(OldClient {
            data: Rc::clone(&self.old),
            new: Rc::clone(&self.new),
            faults: Rc::clone(&self.faults),
        });
        let factory = Factory { client };
        let trial = Trial {
            bucket: &self.new_bucket,
            root: self.new.secrets.root.clone(),
            forgets: Rc::clone(&self.forgets),
        };
        let world = self.world(&factory, &trial);
        run(&world, self.now).await
    }

    fn run(&self) -> Result<Option<Timestamp>, DbFault> {
        self.run_eng().now_or_never().expect("engine finishes")
    }

    fn side(&self) -> Option<NewSide> {
        let mut found = None;
        self.new
            .store
            .look(&mut |repos| {
                found = repos.moves().new_side()?;
                Ok(())
            })
            .unwrap();
        found
    }

    fn save(&self, side: &NewSide) {
        self.new
            .store
            .change(&mut |repos| {
                repos.moves().set_new(side, self.now)?;
                Ok(Ending::Keep)
            })
            .unwrap();
    }

    fn advance(&mut self, to: Timestamp) {
        if to > self.now {
            self.clock.pass(to.duration_since(self.now));
            self.now = to;
        }
    }

    fn go(&mut self, number: &str) {
        let side = self.side().expect("a move");
        let next = side.go(number.to_owned(), self.now).unwrap();
        self.save(&next);
    }

    fn old_count(&self, sql: &'static str) -> i64 {
        self.old.office.studio.count(sql)
    }

    fn new_count(&self, sql: &'static str) -> i64 {
        self.new.count(sql)
    }

    fn new_text(&self, sql: &'static str) -> String {
        let rows: Result<Vec<String>, DbFault> = self
            .new
            .store
            .0
            .look(|tx| tx.rows(sql, &[], |row| row.text("v")));
        rows.unwrap().remove(0)
    }

    fn old_is_working(&self) -> bool {
        let mut works = true;
        self.old
            .office
            .studio
            .store
            .look(&mut |repos| {
                works = match repos.moves().current()? {
                    None => true,
                    Some(MoveNow::Old(old)) => !old.is_shut(),
                    Some(MoveNow::New(_)) => false,
                };
                Ok(())
            })
            .unwrap();
        works
    }

    fn new_is_working(&self) -> bool {
        if self.new_count("SELECT count(*) AS n FROM company") == 0 {
            return false;
        }
        let mut is_moving = false;
        self.new
            .store
            .look(&mut |repos| {
                is_moving = repos.moves().current()?.is_some();
                Ok(())
            })
            .unwrap();
        !is_moving
    }

    fn new_is_empty(&self) -> bool {
        self.new_count("SELECT count(*) AS n FROM company") == 0
            && self.new_count("SELECT count(*) AS n FROM people") == 0
    }

    fn until_rehearsed(&mut self) -> NewSide {
        for _ in 0..200 {
            let outcome = self.run().expect("no db fault");
            let side = self.side().expect("a move");
            if side.state == NewState::Rehearsed {
                assert!(outcome.is_none(), "a person must say go");
                return side;
            }
            assert_eq!(side.state, NewState::Rehearsing, "state {:?}", side.state);
            let next = outcome.unwrap_or(self.now);
            self.advance(next.max(self.now));
        }
        panic!("the rehearsal did not end");
    }

    fn until_arrived(&mut self) -> NewSide {
        for _ in 0..500 {
            let outcome = self.run().expect("no db fault");
            let Some(side) = self.side() else {
                panic!("the move started before it arrived");
            };
            if side.state == NewState::Arrived {
                return side;
            }
            assert!(
                matches!(side.state, NewState::Going | NewState::Copying),
                "state {:?}",
                side.state
            );
            let next = outcome.expect("a time to come again");
            self.advance(next.max(self.now));
        }
        panic!("the copy did not arrive");
    }

    fn until_started(&mut self) {
        for _ in 0..500 {
            let outcome = self.run().expect("no db fault");
            let Some(side) = self.side() else {
                assert!(self.new_is_working());
                return;
            };
            assert!(
                matches!(
                    side.state,
                    NewState::Going | NewState::Copying | NewState::Arrived
                ),
                "state {:?}",
                side.state
            );
            let next = outcome.expect("a time to come again");
            self.advance(next.max(self.now));
        }
        panic!("the move did not start");
    }
}

const COMPARE_TABLES: &[&str] = &[
    "people",
    "contact_points",
    "bookings",
    "memberships",
    "payments",
    "gift_cards",
    "campaigns",
    "auto_emails",
    "live_events",
    "files",
    "consents",
    "auth_challenges",
    "bookings",
];

fn assert_same_rows(test: &Test) {
    for table in COMPARE_TABLES {
        let sql: &'static str =
            Box::leak(format!("SELECT count(*) AS n FROM {table}").into_boxed_str());
        assert_eq!(
            test.old_count(sql),
            test.new_count(sql),
            "the table {table} differs"
        );
    }
}

fn assert_move_is_right(test: &Test) {
    if test.new_is_working() {
        assert_same_rows(test);
        assert!(!test.old_is_working());
        return;
    }
    assert!(test.old_is_working(), "neither side works");
    assert!(test.new_is_empty(), "the new side kept a copy");
}

fn assert_rehearsal_report(rehearsed: &NewSide) {
    let report = rehearsed.report.as_ref().unwrap();
    assert!(report.is_equal);
    assert_eq!(report.files, 1);
    assert_eq!(report.bytes, 7);
    assert_eq!(report.passkey_only_people, 0);
}

fn assert_rewritten(test: &Test) {
    assert_eq!(test.new_text("SELECT origin AS v FROM campaigns"), NEW);
    assert_eq!(
        test.new_text("SELECT link AS v FROM auto_emails"),
        format!("{NEW}/offers")
    );
    assert_eq!(
        test.new_text("SELECT elsewhere AS v FROM live_events"),
        format!("{NEW}/elsewhere")
    );
    assert_eq!(
        test.new_text("SELECT json_extract(data_json, '$.typed_at') AS v FROM auth_challenges"),
        format!("{NEW}/sign-in")
    );
}

fn assert_picture_copied(test: &Test) {
    assert!(test.new_bucket.has("fil_00000000010000000000000000/0"));
    assert!(!test.new_bucket.has("fil_00000000099999999999999999/0"));
    assert_eq!(
        test.new_bucket
            .kept
            .borrow()
            .get("fil_00000000010000000000000000/0")
            .cloned(),
        Some(b"picture".to_vec())
    );
}

fn run_own_backup(test: &mut Test) {
    let later = test.now.checked_add(SignedDuration::from_secs(1)).unwrap();
    test.advance(later);
    for _ in 0..10 {
        test.new.ids.next("bak");
    }
    let ask = Ask {
        now: test.now,
        ..test.new.ask(&Actor::Job(OwnWork::TimedJobs))
    };
    let trial = Trial {
        bucket: &test.new_bucket,
        root: test.new.secrets.root.clone(),
        forgets: Rc::new(Cell::new(false)),
    };
    let tools = Tools {
        store: &test.new.store,
        copier: &test.new.store,
        archive: &*test.new_bucket,
        trial: &trial,
    };
    run_due(tools, &ask).now_or_never().unwrap().unwrap();
}

fn assert_tells_old_side_planned(test: &Test) {
    let effect = test.new_count("SELECT count(*) AS n FROM effects WHERE kind='TellOldSide'");
    assert_eq!(effect, 1);
    let claim =
        test.new_count("SELECT count(*) AS n FROM moved_from WHERE claim_sealed IS NOT NULL");
    assert_eq!(claim, 1);
}

#[test]
fn a_whole_move_takes_everything_and_rewrites_our_own_address() {
    let mut test = fresh();
    let rehearsed = test.until_rehearsed();
    assert_rehearsal_report(&rehearsed);
    assert!(test.new_is_empty());
    test.new_bucket
        .put_bytes("fil_00000000099999999999999999/0", b"stale".to_vec());
    test.go("stop-1");
    let arrived = test.until_arrived();
    let moved_with = arrived.backup.clone().unwrap();
    assert_eq!(arrived.state, NewState::Arrived);
    assert!(!test.new_is_working());
    test.until_started();
    assert!(test.new_is_working());
    assert!(!test.old_is_working());
    assert_moved_data(&test);
    assert_rewritten(&test);
    assert_picture_copied(&test);
    assert_tells_old_side_planned(&test);
    run_own_backup(&mut test);
    assert_eq!(
        test.new_count("SELECT count(*) AS n FROM backups WHERE state='expired'"),
        1
    );
    let prefix = format!("backups/{moved_with}/");
    assert!(
        !test
            .new_bucket
            .kept
            .borrow()
            .keys()
            .any(|name| name.starts_with(&prefix))
    );
    assert!(test.new_count("SELECT count(*) AS n FROM backups WHERE state='checked'") >= 1);
}

fn check_lost_call(n: usize, kind: When) {
    let mut test = fresh();
    test.faults.plan.replace(Some((n, kind)));
    if rehearse_with_faults(&mut test).is_err() {
        assert_move_is_right(&test);
        return;
    }
    if test.side().is_none() {
        assert!(test.new_is_working());
        assert!(!test.old_is_working());
        return;
    }
    test.go("stop-1");
    drive_after_go(&mut test);
    assert!(
        test.faults.fired.get(),
        "the fault at call {n} ({kind:?}) never fired"
    );
    assert_move_is_right(&test);
    if test.new_is_working() {
        assert_moved_data(&test);
    }
}

#[test]
fn a_lost_call_never_leaves_two_working_sides() {
    let mut clean = fresh();
    clean.until_rehearsed();
    clean.go("stop-1");
    clean.until_started();
    let total = clean.faults.calls.get();
    assert!(total > 5);
    for n in 1..=total {
        for kind in [
            When::NotArrived,
            When::AnswerLost,
            When::AnswerLostThenRestart,
            When::CalledOffBefore,
            When::CalledOffAfter,
        ] {
            check_lost_call(n, kind);
        }
    }
}

fn rehearse_with_faults(test: &mut Test) -> Result<(), Option<MoveFault>> {
    for _ in 0..800 {
        let outcome = test.run().expect("no db fault");
        let Some(side) = test.side() else {
            return Ok(());
        };
        match side.state {
            NewState::Rehearsed | NewState::Ready => {
                return Err(side.fault);
            }
            NewState::Rehearsing => {
                let next = outcome.unwrap_or(test.now);
                test.advance(next.max(test.now));
            }
            NewState::Going | NewState::Copying | NewState::Arrived => return Ok(()),
        }
    }
    panic!("rehearsal did not settle");
}

fn drive_after_go(test: &mut Test) {
    for _ in 0..800 {
        let outcome = test.run().expect("no db fault");
        assert!(
            !(test.new_is_working() && test.old_is_working()),
            "both sides worked at once"
        );
        let Some(side) = test.side() else {
            return;
        };
        match side.state {
            NewState::Ready | NewState::Rehearsed if !side.let_go_owed => return,
            NewState::Ready
            | NewState::Rehearsed
            | NewState::Going
            | NewState::Copying
            | NewState::Arrived
            | NewState::Rehearsing => {
                let next = outcome.unwrap_or(test.now);
                test.advance(next.max(test.now));
            }
        }
    }
    panic!("the move did not settle");
}

fn assert_moved_data(test: &Test) {
    assert_same_rows(test);
    assert_eq!(test.new_text("SELECT origin AS v FROM campaigns"), NEW);
    assert_eq!(
        test.new_count(
            "SELECT count(*) AS n FROM people WHERE person_id='per_00000000020000000000000000'"
        ),
        1
    );
    assert_eq!(test.new_count("SELECT count(*) AS n FROM bookings"), 1);
    assert_eq!(test.new_count("SELECT count(*) AS n FROM memberships"), 1);
    assert_eq!(test.new_count("SELECT count(*) AS n FROM gift_cards"), 1);
    assert_eq!(
        test.new_count("SELECT count(*) AS n FROM payments WHERE state='uncertain'"),
        1
    );
    assert_eq!(
        test.new_count(
            "SELECT count(*) AS n FROM effects WHERE effect_id='eff_00000000090000000000000000' AND state='waiting'"
        ),
        1
    );
}

#[test]
fn the_hour_can_end_while_copying_and_the_old_side_goes_on() {
    let mut test = fresh();
    test.until_rehearsed();
    test.go("stop-1");
    let first = test.run().expect("no db fault");
    let side = test.side().unwrap();
    assert_eq!(side.state, NewState::Copying);
    let stop_until = side.stop_until.expect("the hour is known");
    test.advance(first.unwrap_or(test.now));
    let cutoff = stop_until
        .checked_sub(SignedDuration::from_mins(5))
        .unwrap()
        .checked_add(SignedDuration::from_secs(1))
        .unwrap();
    test.advance(cutoff);
    let outcome = test.run().expect("no db fault");
    assert!(outcome.is_none());
    let side = test.side().unwrap();
    assert_eq!(side.state, NewState::Rehearsed);
    assert_eq!(side.fault, Some(MoveFault::OutOfTime));
    assert!(test.old_is_working());
    assert!(test.new_is_empty());
    assert!(test.old.side_is_taken());
}

#[test]
fn the_hour_can_end_while_arrived_and_the_old_side_goes_on() {
    let mut test = fresh();
    test.until_rehearsed();
    test.go("stop-1");
    let arrived = test.until_arrived();
    let stop_until = arrived.stop_until.expect("the hour is known");
    let next = test.faults.calls.get() + 1;
    test.faults.plan.replace(Some((next, When::NotArrived)));
    let outcome = test.run().expect("no db fault");
    assert!(outcome.is_some());
    assert_eq!(test.side().unwrap().state, NewState::Arrived);
    assert!(test.faults.fired.get());
    let after_hour = stop_until
        .checked_add(SignedDuration::from_secs(1))
        .unwrap();
    test.advance(after_hour);
    // It lets go of the old side too, which has nothing left to end.
    assert_eq!(test.run().expect("no db fault"), Some(test.now));
    assert!(test.run().expect("no db fault").is_none());
    let side = test.side().unwrap();
    assert_eq!(side.state, NewState::Rehearsed);
    assert_eq!(side.fault, Some(MoveFault::StopEnded));
    assert!(test.old_is_working());
    assert!(test.new_is_empty());
}

trait OldTaken {
    fn side_is_taken(&self) -> bool;
}

impl OldTaken for OldData {
    fn side_is_taken(&self) -> bool {
        let mut taken = false;
        self.office
            .studio
            .store
            .look(&mut |repos| {
                taken = matches!(
                    repos.moves().current()?,
                    Some(MoveNow::Old(old)) if old.state == openmind_core::moving::OldState::Taken
                );
                Ok(())
            })
            .unwrap();
        taken
    }
}

#[test]
fn a_table_that_differs_gives_up_at_once() {
    let mut test = fresh();
    test.forgets.set(true);
    let outcome = drive_to_fault(&mut test);
    assert!(outcome.is_none());
    let side = test.side().unwrap();
    assert_eq!(side.state, NewState::Ready);
    assert_eq!(side.fault, Some(MoveFault::TablesDiffer));
    assert!(test.old_is_working());
    assert!(test.new_is_empty());
}

#[test]
fn a_newer_release_gives_up_at_once() {
    let test = fresh();
    test.old.office.studio.script(
        "INSERT INTO schema_steps (version, name, sha256, applied_at) VALUES (9999, 'newer', 'sha', 0);",
    );
    let outcome = test.run().expect("no db fault");
    assert!(outcome.is_none());
    let side = test.side().unwrap();
    assert_eq!(side.state, NewState::Ready);
    assert_eq!(side.fault, Some(MoveFault::NeedsNewerRelease));
    assert!(test.old_is_working());
}

#[test]
fn another_root_key_gives_up_at_once() {
    let test = fresh();
    test.old.world.borrow_mut().root_key_name = Some("another-key".to_owned());
    let outcome = test.run().expect("no db fault");
    assert!(outcome.is_none());
    let side = test.side().unwrap();
    assert_eq!(side.state, NewState::Ready);
    assert_eq!(side.fault, Some(MoveFault::WrongRootKey));
    assert!(test.old_is_working());
}

#[test]
fn a_no_kept_while_stopped_is_carried_out_before_a_campaign_goes_on() {
    let mut test = fresh();
    test.until_rehearsed();
    test.go("stop-1");
    let first = test.run().expect("no db fault");
    test.advance(first.unwrap_or(test.now));
    assert_eq!(test.side().unwrap().state, NewState::Copying);
    let now = test.old.now();
    let person = "per_00000000010000000000000000";
    let token = format!(
        "{}.{}",
        person,
        test.old.root.mark_text(Purpose::StopMarketing, person)
    );
    let no = noes::email_no(
        &test.old.root,
        &token,
        "List-Unsubscribe=One-Click",
        (now, "203.0.113.7", 1),
    )
    .unwrap();
    noes::keep(&test.old.office.studio.store, &no).unwrap();
    test.until_started();
    assert!(test.new_is_working());
    assert_eq!(
        test.new_count(
            "SELECT count(*) AS n FROM consents WHERE person_id='per_00000000010000000000000000'
             AND channel='email' AND purpose='marketing' AND state='refused'"
        ),
        1
    );
    assert_eq!(test.new_text("SELECT origin AS v FROM campaigns"), NEW);
}

fn drive_to_fault(test: &mut Test) -> Option<Timestamp> {
    for _ in 0..200 {
        let outcome = test.run().expect("no db fault");
        let side = test.side().unwrap();
        if matches!(side.state, NewState::Ready | NewState::Rehearsed) {
            return outcome;
        }
        let next = outcome.expect("a time to come again");
        test.advance(next.max(test.now));
    }
    panic!("no fault came");
}

fn side_in(state: NewState, now: Timestamp) -> NewSide {
    let base = NewSide::begin(OLD.to_owned(), NEW.to_owned(), "sealed".to_owned(), now);
    match state {
        NewState::Ready => base,
        NewState::Rehearsing => base.rehearse(None, None, now).unwrap(),
        NewState::Rehearsed => base
            .rehearse(None, None, now)
            .unwrap()
            .rehearsed(
                openmind_core::moving::MoveReport {
                    tables: Vec::new(),
                    files: 0,
                    bytes: 0,
                    backup_seconds: 0,
                    trial_seconds: 0,
                    settings_not_travelling: Vec::new(),
                    passkey_only_people: 0,
                    is_equal: true,
                },
                now,
            )
            .unwrap(),
        NewState::Going => {
            let rehearsed = side_in(NewState::Rehearsed, now);
            rehearsed.go("stop-1".to_owned(), now).unwrap()
        }
        NewState::Copying => side_in(NewState::Going, now).stopped(now).unwrap(),
        NewState::Arrived => side_in(NewState::Copying, now)
            .arrived(id::<Backup>(1), now)
            .unwrap(),
    }
}

fn call_off_ready(now: Timestamp) {
    let side = side_in(NewState::Ready, now);
    assert!(matches!(
        door::call_off(&side, now).unwrap(),
        CallOff::NotThere
    ));
}

fn call_off_rehearsing(now: Timestamp) {
    let side = side_in(NewState::Rehearsing, now);
    match door::call_off(&side, now).unwrap() {
        CallOff::Failed(side) => {
            assert_eq!(side.state, NewState::Ready);
            assert_eq!(side.fault, Some(MoveFault::CalledOff));
        }
        CallOff::NotThere | CallOff::Owing(_) | CallOff::Arrived => {
            panic!("the rehearsal was not called off")
        }
    }
}

fn call_off_owing(state: NewState, now: Timestamp) {
    let side = side_in(state, now);
    match door::call_off(&side, now).unwrap() {
        CallOff::Owing(next) => {
            assert_eq!(next.state, NewState::Rehearsed);
            assert_eq!(next.fault, Some(MoveFault::CalledOff));
            assert!(next.let_go_owed);
        }
        CallOff::NotThere | CallOff::Failed(_) | CallOff::Arrived => {
            panic!("the move did not owe a let go")
        }
    }
}

fn call_off_arrived(now: Timestamp) {
    let side = side_in(NewState::Arrived, now);
    assert!(matches!(
        door::call_off(&side, now).unwrap(),
        CallOff::Arrived
    ));
}

#[test]
fn calling_off_does_what_each_state_allows() {
    let now = start();
    call_off_ready(now);
    call_off_rehearsing(now);
    let rehearsed = side_in(NewState::Rehearsed, now);
    assert!(matches!(
        door::call_off(&rehearsed, now).unwrap(),
        CallOff::NotThere
    ));
    call_off_owing(NewState::Going, now);
    call_off_owing(NewState::Copying, now);
    call_off_arrived(now);
}

#[test]
fn calling_off_while_going_lets_the_old_side_go_on() {
    let mut test = fresh();
    test.until_rehearsed();
    test.go("stop-1");
    let side = test.side().unwrap();
    match door::call_off(&side, test.now).unwrap() {
        CallOff::Owing(next) => test.save(&next),
        CallOff::NotThere | CallOff::Failed(_) | CallOff::Arrived => {
            panic!("the move did not owe a let go")
        }
    }
    let outcome = test.run().expect("no db fault");
    assert!(outcome.is_none());
    let side = test.side().unwrap();
    assert_eq!(side.state, NewState::Rehearsed);
    assert_eq!(side.fault, Some(MoveFault::CalledOff));
    assert!(!side.let_go_owed);
    assert!(test.old_is_working());
    assert!(test.new_is_empty());
}

#[test]
fn an_old_side_restored_after_an_accident_answers_works_and_the_new_side_throws_the_copy_away() {
    let mut test = fresh();
    test.until_rehearsed();
    test.go("stop-1");
    test.until_arrived();
    test.old
        .office
        .studio
        .store
        .change(&mut |repos| {
            repos.moves().set_old(None, test.now)?;
            Ok(Ending::Keep)
        })
        .unwrap();
    let outcome = test.run().expect("no db fault");
    assert!(outcome.is_none());
    let side = test.side().unwrap();
    assert_eq!(side.state, NewState::Rehearsed);
    assert_eq!(side.fault, Some(MoveFault::NotThere));
    assert!(test.old_is_working());
    assert!(test.new_is_empty());
}

fn side_in_store(studio: &Studio, side: &NewSide, now: Timestamp) {
    studio
        .store
        .change(&mut |repos| {
            repos.moves().set_new(side, now)?;
            Ok(Ending::Keep)
        })
        .unwrap();
}

struct HookTrial<'a> {
    bucket: &'a MemoryBucket,
    root: RootKey,
    hook: Box<dyn Fn() + 'a>,
}

#[async_trait(?Send)]
impl TrialRestore for HookTrial<'_> {
    async fn run(&self, manifest: &Manifest) -> Result<Option<Vec<TableSum>>, ServiceFault> {
        (self.hook)();
        let inner = Trial {
            bucket: self.bucket,
            root: self.root.clone(),
            forgets: Rc::new(Cell::new(false)),
        };
        inner.run(manifest).await
    }
}

fn restore_place_of_new_states(now: Timestamp) {
    for state in [
        NewState::Ready,
        NewState::Rehearsing,
        NewState::Rehearsed,
        NewState::Going,
        NewState::Copying,
    ] {
        let studio = Studio::empty();
        side_in_store(&studio, &side_in(state, now), now);
        assert_eq!(
            old::restore_moment(&studio.store).unwrap().place,
            RestorePlace::Moving,
            "state {state:?}"
        );
    }
    let studio = Studio::empty();
    side_in_store(&studio, &side_in(NewState::Arrived, now), now);
    let moment = old::restore_moment(&studio.store).unwrap();
    assert_eq!(
        moment.place,
        RestorePlace::OtherSide {
            own: NEW.to_owned(),
            other: OLD.to_owned(),
        }
    );
    assert!(matches!(moment.stood, MoveStood::New { .. }));
}

fn other_side_gone_needs_words_and_no_answer() {
    let place = RestorePlace::OtherSide {
        own: NEW.to_owned(),
        other: OLD.to_owned(),
    };
    let stood = MoveStood::Works;
    assert_eq!(
        other_side_gone(&place, false, false, stood.clone()),
        Ok(None)
    );
    assert_eq!(
        other_side_gone(&place, true, true, stood.clone()),
        Err(RestoreRefusal::OtherSideAnswers)
    );
    assert_eq!(
        other_side_gone(&place, true, false, stood.clone()),
        Ok(Some(stood))
    );
}

fn stopped_test() -> Test {
    let mut test = fresh();
    test.until_rehearsed();
    test.go("stop-1");
    let first = test.run().expect("no db fault");
    test.advance(first.unwrap_or(test.now));
    test
}

fn both_sides_answer_with_good_proof() {
    let test = stopped_test();
    let moment = old::restore_moment(&test.old.office.studio.store).unwrap();
    assert_eq!(
        moment.place,
        RestorePlace::OtherSide {
            own: OLD.to_owned(),
            other: NEW.to_owned(),
        }
    );
    let question = Question::new([1_u8; 32], OLD.to_owned(), NEW.to_owned());
    let written = question.text();
    let old_answer = old::other(
        &test.old.office.studio.store,
        (&test.old.root, OLD),
        &MoveAsksOther {
            question: written.clone(),
            from: NEW.to_owned(),
        },
        test.now,
    )
    .unwrap();
    let read = Question::read(&written).unwrap();
    assert!(check_other(
        &test.old.root,
        &read,
        OLD,
        old_answer.stands.as_str(),
        &old_answer.proof
    ));
    let new_answer = old::other(
        &test.new.store,
        (&test.new.secrets.root, NEW),
        &MoveAsksOther {
            question: written,
            from: OLD.to_owned(),
        },
        test.now,
    )
    .unwrap();
    assert!(check_other(
        &test.new.secrets.root,
        &read,
        NEW,
        new_answer.stands.as_str(),
        &new_answer.proof
    ));
    assert_eq!(old_answer.stands, OldOrNew::Shut);
    assert_eq!(new_answer.stands, OldOrNew::Arrived);
    assert_eq!(
        other_side_gone(&moment.place, true, true, moment.stood),
        Err(RestoreRefusal::OtherSideAnswers)
    );
}

fn checked_backup_in(store: &SqlStore<Sqlite>) -> Id<Backup> {
    let mut backup = None;
    store
        .look(&mut |repos| {
            let rows = repos.backups().backups()?;
            backup = rows
                .into_iter()
                .find(|row| row.state == openmind_contract::upkeep::BackupState::Checked)
                .map(|row| row.id);
            Ok(())
        })
        .unwrap();
    backup.expect("a checked backup")
}

fn checked_backup_of(test: &Test) -> Id<Backup> {
    checked_backup_in(&test.old.office.studio.store)
}

fn restore_old_side_with(
    test: &Test,
    backup: &Id<Backup>,
    after_move: Option<MoveStood>,
    hook: Option<Box<dyn Fn()>>,
) -> RestoreAnswer {
    let old_store = &test.old.office.studio.store;
    let trial = HookTrial {
        bucket: &test.old.bucket,
        root: test.old.root.clone(),
        hook: hook.unwrap_or_else(|| Box::new(|| {})),
    };
    let tools = Tools {
        store: old_store,
        copier: old_store,
        archive: &test.old.bucket,
        trial: &trial,
    };
    let clock = SetClock::at(test.now);
    restore(
        (tools, old_store),
        (&test.old.root, &clock),
        backup,
        Restoring {
            needs_fresh: false,
            after_move,
        },
    )
    .now_or_never()
    .unwrap()
    .unwrap()
}

fn restore_old_side(
    test: &Test,
    backup: &Id<Backup>,
    after_move: Option<MoveStood>,
) -> RestoreAnswer {
    restore_old_side_with(test, backup, after_move, None)
}

fn restore_new_side_with(
    test: &Test,
    backup: &Id<Backup>,
    after_move: Option<MoveStood>,
    hook: Option<Box<dyn Fn()>>,
) -> RestoreAnswer {
    let store = &test.new.store;
    let trial = HookTrial {
        bucket: &test.new_bucket,
        root: test.new.secrets.root.clone(),
        hook: hook.unwrap_or_else(|| Box::new(|| {})),
    };
    let tools = Tools {
        store,
        copier: store,
        archive: &*test.new_bucket,
        trial: &trial,
    };
    let clock = SetClock::at(test.now);
    restore(
        (tools, store),
        (&test.new.secrets.root, &clock),
        backup,
        Restoring {
            needs_fresh: false,
            after_move,
        },
    )
    .now_or_never()
    .unwrap()
    .unwrap()
}

fn old_side_of(test: &Test) -> openmind_core::moving::OldSide {
    let mut found = None;
    test.old
        .office
        .studio
        .store
        .look(&mut |repos| {
            found = repos.moves().old()?;
            Ok(())
        })
        .unwrap();
    found.expect("an old side")
}

fn backup_while_taken(test: &Test) -> Id<Backup> {
    old::backup(&test.old.office.studio.store, CLAIM, test.now).unwrap();
    test.old.back_up();
    checked_backup_of(test)
}

fn drive_a_to_moved(old: &OldData, step: &str, now: Timestamp) -> Id<Backup> {
    let store = &old.office.studio.store;
    old::stop_work(
        store,
        CLAIM,
        &MoveStop {
            number: step.to_owned(),
        },
        now,
    )
    .unwrap();
    let world = old.world.borrow();
    old::state(store, CLAIM, &world, 0, now).unwrap();
    drop(world);
    old::backup(store, CLAIM, now).unwrap();
    old.back_up();
    let backup = checked_backup_in(store);
    old::give_over(
        store,
        CLAIM,
        &MoveGiveOver {
            number: step.to_owned(),
            backup_id: backup.clone(),
        },
        now,
    )
    .unwrap();
    backup
}

fn prepare_b(test: &Test) {
    test.save(&side_in(NewState::Arrived, test.now));
    test.new.script(
        "INSERT INTO company (one, company_id, name, default_locale, brand_json, policy_json,
           version, created_at)
         VALUES (1, 'com_00000000010000000000000000', 'Harbour Yoga', 'en', '{}', '{}', 1, 0)",
    );
}

fn start_b(studio: &Studio, now: Timestamp) {
    let mut number = 100_u8;
    let mut new_id = || {
        number = number.saturating_add(1);
        Ok(Id::example(number))
    };
    let mut carry = |_: &dyn openmind_ports::repos::Repos,
                     _: &[openmind_ports::repos::moves::KeptNo],
                     _: &openmind_core::access::Actor,
                     _: Timestamp| Ok(());
    studio
        .store
        .start(now, &[], &mut new_id, &mut carry)
        .unwrap();
}

fn a_stopped_old_side_restores_only_with_words() {
    let test = stopped_test();
    let backup = checked_backup_of(&test);
    let without = restore_old_side(&test, &backup, None);
    assert!(matches!(
        without,
        RestoreAnswer::Refused {
            why: RestoreRefusal::Moving
        }
    ));
    let moment = old::restore_moment(&test.old.office.studio.store).unwrap();
    let after = other_side_gone(&moment.place, true, false, moment.stood).unwrap();
    let with = restore_old_side(&test, &backup, after);
    assert!(matches!(with, RestoreAnswer::Restored { .. }));
    let old_store = &test.old.office.studio.store;
    assert_eq!(
        old::restore_moment(old_store).unwrap().place,
        RestorePlace::Allowed
    );
    assert!(test.old_is_working());
    assert!(test.new_is_empty());
}

fn other_side_gone_goes_in_both_directions() {
    let now = start();
    assert_eq!(
        old::restore_moment(&Studio::empty().store).unwrap().place,
        RestorePlace::Allowed
    );
    restore_place_of_new_states(now);
    other_side_gone_needs_words_and_no_answer();
    both_sides_answer_with_good_proof();
    a_stopped_old_side_restores_only_with_words();
}

#[test]
fn restoring_the_other_side_goes_in_both_directions_and_never_when_it_answers() {
    other_side_gone_goes_in_both_directions();
}

#[test]
fn a_side_in_rehearsal_does_not_restore_after_a_move() {
    let studio = Studio::empty();
    let side = side_in(NewState::Rehearsing, start());
    side_in_store(&studio, &side, start());
    assert_eq!(
        old::restore_moment(&studio.store).unwrap().place,
        RestorePlace::Moving
    );
    assert_eq!(
        other_side_gone(
            &RestorePlace::OtherSide {
                own: NEW.to_owned(),
                other: OLD.to_owned(),
            },
            false,
            true,
            MoveStood::Works
        ),
        Ok(None)
    );
}

#[test]
fn a_restore_that_began_while_taken_is_refused_when_the_side_stops_and_gives_over() {
    let test = fresh();
    let backup = backup_while_taken(&test);
    prepare_b(&test);
    let old = Rc::clone(&test.old);
    let new = Rc::clone(&test.new);
    let now = test.now;
    let hook = Box::new(move || {
        drive_a_to_moved(&old, "later-stop", now);
        start_b(&new, now);
    });
    let answer = restore_old_side_with(&test, &backup, None, Some(hook));
    assert!(matches!(
        answer,
        RestoreAnswer::Refused {
            why: RestoreRefusal::Moving
        }
    ));
    assert_eq!(
        old_side_of(&test).state,
        openmind_core::moving::OldState::Moved
    );
    assert!(!test.old_is_working());
    assert!(test.new_is_working());
}

#[test]
fn a_restore_that_began_with_no_ticket_is_refused_when_a_move_finishes_during_it() {
    let test = fresh();
    let backup = backup_while_taken(&test);
    let taken = old_side_of(&test);
    test.old
        .office
        .studio
        .store
        .change(&mut |repos| {
            repos.moves().set_old(None, test.now)?;
            Ok(Ending::Keep)
        })
        .unwrap();
    prepare_b(&test);
    let old = Rc::clone(&test.old);
    let new = Rc::clone(&test.new);
    let now = test.now;
    let hook = Box::new(move || {
        old.office
            .studio
            .store
            .change(&mut |repos| {
                repos.moves().set_old(Some(&taken), now)?;
                Ok(Ending::Keep)
            })
            .unwrap();
        drive_a_to_moved(&old, "later-stop", now);
        start_b(&new, now);
    });
    let answer = restore_old_side_with(&test, &backup, None, Some(hook));
    assert!(matches!(
        answer,
        RestoreAnswer::Refused {
            why: RestoreRefusal::Moving
        }
    ));
    assert_eq!(
        old_side_of(&test).state,
        openmind_core::moving::OldState::Moved
    );
    assert!(!test.old_is_working());
    assert!(test.new_is_working());
}

#[test]
fn a_new_side_in_arrived_whose_other_side_gives_over_during_a_restore_keeps_its_data() {
    let mut test = fresh();
    test.until_rehearsed();
    test.go("stop-1");
    let arrived = test.until_arrived();
    let backup = arrived.backup.clone().expect("the backup it arrived with");
    let moment = old::restore_moment(&test.new.store).unwrap();
    let after = other_side_gone(&moment.place, true, false, moment.stood).unwrap();
    let old = Rc::clone(&test.old);
    let new = Rc::clone(&test.new);
    let now = test.now;
    let id = backup.clone();
    let hook = Box::new(move || {
        old::give_over(
            &old.office.studio.store,
            CLAIM,
            &MoveGiveOver {
                number: "stop-1".to_owned(),
                backup_id: id.clone(),
            },
            now,
        )
        .unwrap();
        start_b(&new, now);
    });
    let answer = restore_new_side_with(&test, &backup, after, Some(hook));
    assert!(matches!(
        answer,
        RestoreAnswer::Refused {
            why: RestoreRefusal::Moving
        }
    ));
    assert_eq!(
        old_side_of(&test).state,
        openmind_core::moving::OldState::Moved
    );
    assert!(test.new_is_working());
    assert_eq!(test.new_count("SELECT count(*) AS n FROM company"), 1);
    assert_eq!(test.new_count("SELECT count(*) AS n FROM bookings"), 1);
}

#[test]
fn an_ordinary_restore_on_a_taken_side_still_works() {
    let test = fresh();
    let backup = backup_while_taken(&test);
    let answer = restore_old_side(&test, &backup, None);
    assert!(matches!(answer, RestoreAnswer::Restored { .. }));
    assert!(test.old_is_working());
    assert!(test.new_is_empty());
}

#[test]
fn a_late_stop_work_after_a_called_off_move_whose_stop_was_lost_is_refused() {
    let mut test = fresh();
    test.until_rehearsed();
    test.go("stop-1");
    let side = test.side().unwrap();
    match door::call_off(&side, test.now).unwrap() {
        CallOff::Owing(next) => test.save(&next),
        CallOff::NotThere | CallOff::Failed(_) | CallOff::Arrived => {
            panic!("the move did not owe a let go")
        }
    }
    assert!(test.run().expect("no db fault").is_none());
    let side = test.side().unwrap();
    assert_eq!(side.state, NewState::Rehearsed);
    assert_eq!(side.fault, Some(MoveFault::CalledOff));
    assert!(!side.let_go_owed);
    assert!(test.old_is_working());
    let delayed = old::stop_work(
        &test.old.office.studio.store,
        CLAIM,
        &MoveStop {
            number: "stop-1".to_owned(),
        },
        test.now,
    );
    let fault = refused(delayed.unwrap_err());
    assert_eq!(
        fault,
        OldFault::Refused(OldRefusal {
            code: openmind_contract::problem::ProblemCode::WrongMoment,
            reason: Some("stop_ended".to_owned()),
        })
    );
    assert!(test.old_is_working());
}

#[test]
fn a_new_side_may_be_deleted_only_when_empty_and_owing_no_let_go() {
    let now = start();
    for state in [NewState::Ready, NewState::Rehearsing, NewState::Rehearsed] {
        let studio = Studio::empty();
        side_in_store(&studio, &side_in(state, now), now);
        let info = old::upkeep_moving(&studio.store, now).unwrap().unwrap();
        assert_eq!(info.side, "new");
        assert!(info.may_be_deleted, "{state:?}");
    }
    for state in [NewState::Going, NewState::Copying, NewState::Arrived] {
        let studio = Studio::empty();
        side_in_store(&studio, &side_in(state, now), now);
        let info = old::upkeep_moving(&studio.store, now).unwrap().unwrap();
        assert!(!info.may_be_deleted, "{state:?}");
    }
    let owing = side_in(NewState::Going, now)
        .failed_owing(MoveFault::CalledOff, now)
        .unwrap();
    assert!(owing.let_go_owed);
    let studio = Studio::empty();
    side_in_store(&studio, &owing, now);
    let info = old::upkeep_moving(&studio.store, now).unwrap().unwrap();
    assert_eq!(info.state, "rehearsed");
    assert!(!info.may_be_deleted);
    assert!(!door::can_be_forgotten(&owing));
}
