use futures_util::FutureExt;
use jiff::Timestamp;
use openmind_core::secret::Secret;
use openmind_ports::ambient::Clock;
use openmind_ports::http::Url;
use openmind_store::migrations::Before;
use openmind_testkit::ambient::{CountedBytes, CountedIds, SetClock};
use openmind_testkit::sqlite::Sqlite;
use serde_json::json;

use crate::book::{self, Book, InstanceState, NewAccount, NewInstance, NewOperation, ReleaseInfo};
use crate::cloudflare::{Account, Cloudflare, Entry, Uploads};
use crate::operation::{Kind, Release, State};
use crate::run::{Door, Host, Instance};
use crate::run_due;

mod buckets;
mod failing;
mod fake;
mod limits;
mod monitoring;
mod overlap;
mod packages;

use fake::Fake;
use packages::make_package;

const NOW: Timestamp = Timestamp::UNIX_EPOCH;
const DOMAIN: &str = "example.com";
const ACCOUNT: &str = "acc_harbour";
const OPERATOR: &str = "ops@example.com";

#[test]
fn a_clear_no_keeps_only_the_first_error_code() {
    let body = br#"{"success":false,"errors":[{"code":10000,"message":"outside text"},{"code":2}],"result":null}"#;
    assert_eq!(super::first_error_code(body), Some(10_000));
    assert_eq!(
        super::first_error_code(br#"{"success":false,"errors":[]}"#),
        None
    );
    assert_eq!(super::first_error_code(b"outside text"), None);
}

fn release(text: &str) -> Release {
    Release::parse(text).unwrap()
}

fn account() -> Account {
    Account {
        account_id: ACCOUNT.to_owned(),
        namespace: "openmind-cloud".to_owned(),
        token: Secret::new("cloudflare-token-made-up".to_owned()),
        api: Url::parse("https://api.cloudflare.test").unwrap(),
        monitoring: None,
    }
}

fn cloudflare<'a>(
    account: &'a Account,
    fake: &'a Fake,
    entropy: &'a CountedBytes,
) -> Cloudflare<'a> {
    Cloudflare {
        account: account.clone(),
        http: fake,
        inside: fake,
        packages: fake,
        directory: fake,
        entropy,
        uploads: Uploads::default(),
    }
}

fn run_until_settled(
    book: &Book<Sqlite>,
    host: &dyn Host,
    sealing: &openmind_core::offline::SealingKey,
    clock: &SetClock,
    entropy: &CountedBytes,
) {
    for _ in 0..1000 {
        let next = run_due(book, host, sealing, entropy, clock)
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

struct Life {
    book: Book<Sqlite>,
    id: String,
    fake: Fake,
    ids: CountedIds,
    account: Account,
    clock: SetClock,
    entropy: CountedBytes,
    sealing: openmind_core::offline::SealingKey,
}

impl Life {
    fn new(releases: &[(&str, &str, &str)], fail_at: Option<(u32, u16)>) -> Self {
        let account = account();
        let fake = Fake::new(&account);
        let book = book::open(Sqlite::new().unwrap(), DOMAIN, NOW, Before::Unknown).unwrap();
        let new = NewAccount {
            account_id: ACCOUNT.to_owned(),
            company_name: "Harbour Yoga".to_owned(),
            owner_email: "owner@example.com".to_owned(),
            is_ours: false,
        };
        book.add_account(&new, OPERATOR, NOW).unwrap();
        for (position, (version, upgrades_from, tag)) in releases.iter().enumerate() {
            let migrations: Vec<_> = releases
                .iter()
                .take(position.saturating_add(1))
                .map(|(_, _, earlier)| {
                    json!({ "tag": earlier, "new_sqlite_classes": ["CompanyStore"] })
                })
                .collect();
            let extra = json!({ "migrations": migrations });
            fake.world
                .borrow_mut()
                .add_package(make_package(version, tag, &extra));
            let info = ReleaseInfo {
                release: release(version),
                schema_version: 1,
                upgrades_from: release(upgrades_from),
                is_security: false,
                notes: "A made-up release.".to_owned(),
                archive_sha256: format!("sum-{version}"),
            };
            book.add_release(&info, OPERATOR, NOW).unwrap();
            book.offer(&release(version), OPERATOR, NOW).unwrap();
        }
        let ids = CountedIds::default();
        let instance = NewInstance {
            account_id: ACCOUNT.to_owned(),
            name: "harbour-yoga".to_owned(),
            ring: 1,
            release: release(releases[0].0),
        };
        let id = book.make_instance(&ids, &instance, OPERATOR, NOW).unwrap();
        if let Some(fail) = fail_at {
            fake.world.borrow_mut().fail_at = Some(fail);
        }
        Self {
            book,
            id,
            fake,
            ids,
            account,
            clock: SetClock::at(NOW),
            entropy: CountedBytes::default(),
            sealing: crate::fake::sealing_key(),
        }
    }

    fn host(&self) -> Cloudflare<'_> {
        cloudflare(&self.account, &self.fake, &self.entropy)
    }

    fn drive(&self) {
        run_until_settled(
            &self.book,
            &self.host(),
            &self.sealing,
            &self.clock,
            &self.entropy,
        );
    }

    fn begin(&self, kind: Kind) -> String {
        let new = NewOperation {
            instance_id: self.id.clone(),
            kind,
            sureness: crate::run::MovingSureness::Normal,
        };
        self.book
            .begin(&self.ids, &new, OPERATOR, self.clock.now())
            .unwrap()
    }

    fn row(&self) -> crate::book::InstanceRow {
        self.book.instance(&self.id).unwrap().unwrap()
    }

    fn instance(&self) -> Instance {
        let row = self.row();
        Instance {
            script: row.name.clone(),
            bucket: format!("instance-{}", row.name),
            hostname: format!("{}.{DOMAIN}", row.name),
            release: row.release,
            door: row.door,
            number: row.number,
        }
    }
}

fn assert_created(life: &Life) {
    let row = life.row();
    assert_eq!(row.state, InstanceState::Running);
    assert_eq!(row.door, Door::Open);
    assert_eq!(row.release, Some(release("1.2.3")));
    assert_eq!(row.operation.unwrap().operation.state, State::Done);
    assert_created_script(life);
    assert_created_directory(life);
}

fn assert_created_script(life: &Life) {
    let world = life.fake.world.borrow();
    let script = &world.scripts["harbour-yoga"];
    assert_eq!(script.release, "1.2.3");
    assert_eq!(script.tag.as_deref(), Some("v1"));
    assert!(script.files.contains_key("index.js"));
    assert!(script.files.contains_key("engine.wasm"));
    assert_eq!(world.root_secret_puts, 1);
    let secrets = &world.secrets["harbour-yoga"];
    assert!(secrets.contains_key("ROOT_SECRET"));
    assert!(secrets.contains_key("SETUP_CODE"));
}

fn assert_created_directory(life: &Life) {
    let entry = Entry {
        script: "harbour-yoga".to_owned(),
        door: Door::Open,
    };
    let world = life.fake.world.borrow();
    assert_eq!(world.directory["harbour-yoga.example.com"], entry);
    drop(world);
    let directory = life.book.directory().unwrap();
    assert_eq!(
        directory,
        vec![("harbour-yoga.example.com".to_owned(), entry)]
    );
}

fn assert_upgraded(life: &Life, root: &str) {
    let row = life.row();
    assert_eq!(row.release, Some(release("2.0.0")));
    assert_eq!(row.operation.unwrap().operation.state, State::Done);
    let world = life.fake.world.borrow();
    let script = &world.scripts["harbour-yoga"];
    assert_eq!(script.release, "2.0.0");
    assert_eq!(script.tag.as_deref(), Some("v2"));
    assert_eq!(world.secrets["harbour-yoga"]["ROOT_SECRET"], root);
    assert_eq!(world.root_secret_puts, 1);
    assert_eq!(
        world.buckets["instance-harbour-yoga"]
            .get("backups/keep")
            .map(Vec::as_slice),
        Some(b"kept".as_slice())
    );
    assert_eq!(world.directory["harbour-yoga.example.com"].door, Door::Open);
}

fn assert_rolled_back(life: &Life) {
    let row = life.row();
    assert_eq!(row.release, Some(release("1.2.3")));
    let world = life.fake.world.borrow();
    let script = &world.scripts["harbour-yoga"];
    assert_eq!(script.release, "1.2.3");
    // The newer classes stay after an older release is put back.
    assert_eq!(script.tag.as_deref(), Some("v2"));
}

fn assert_directory(life: &Life, door: Door) {
    let world = life.fake.world.borrow();
    assert_eq!(world.directory["harbour-yoga.example.com"].door, door);
    drop(world);
    let directory = life.book.directory().unwrap();
    assert_eq!(directory.len(), 1);
    assert_eq!(directory[0].1.door, door);
}

fn assert_deleted(life: &Life) {
    let row = life.row();
    assert_eq!(row.state, InstanceState::Deleted);
    assert_eq!(row.release, None);
    assert_eq!(row.door, Door::Closed);
    let world = life.fake.world.borrow();
    assert_eq!(world.scripts.len(), 0);
    assert_eq!(world.buckets.len(), 0);
    assert_eq!(world.secrets.len(), 0);
    assert_eq!(world.directory.len(), 0);
    assert_eq!(world.upkeep_objects().len(), 0);
    drop(world);
    assert_eq!(life.book.directory().unwrap().len(), 0);
}

#[test]
fn a_company_lives_its_whole_life_at_cloudflare() {
    let life = Life::new(&[("1.2.3", "1.2.3", "v1"), ("2.0.0", "1.2.3", "v2")], None);
    life.drive();
    assert_created(&life);
    let root = {
        let mut world = life.fake.world.borrow_mut();
        world.set_up("harbour-yoga");
        let root = world.secrets["harbour-yoga"]["ROOT_SECRET"].clone();
        world.put_object("instance-harbour-yoga", "backups/keep", b"kept");
        root
    };
    life.begin(Kind::Upgrade {
        to: release("2.0.0"),
    });
    life.drive();
    assert_upgraded(&life, &root);
    life.begin(Kind::RollBack {
        to: release("1.2.3"),
    });
    life.drive();
    assert_rolled_back(&life);
    life.begin(Kind::Suspend);
    life.drive();
    assert_directory(&life, Door::Closed);
    life.begin(Kind::Resume);
    life.drive();
    assert_directory(&life, Door::Open);
    life.begin(Kind::Suspend);
    life.drive();
    life.begin(Kind::Delete);
    life.drive();
    assert_deleted(&life);
}

fn direct_host(
    package: crate::package::Package,
    fail_at: Option<(u32, u16)>,
    no_buckets: bool,
) -> (Account, Fake, CountedBytes) {
    let account = account();
    let fake = Fake::new(&account);
    {
        let mut world = fake.world.borrow_mut();
        world.add_package(package);
        world.fail_at = fail_at;
        world.no_buckets.set(no_buckets);
    }
    (account, fake, CountedBytes::default())
}

fn instance_of(script: &str, number: u32) -> Instance {
    Instance {
        script: script.to_owned(),
        bucket: format!("instance-{script}"),
        hostname: format!("{script}.{DOMAIN}"),
        release: Some(release("1.2.3")),
        door: Door::Closed,
        number,
    }
}

fn upload_direct(host: &Cloudflare<'_>, instance: &Instance) {
    host.ensure_bucket(&instance.bucket)
        .now_or_never()
        .unwrap()
        .unwrap();
    host.put_script(instance, &release("1.2.3"))
        .now_or_never()
        .unwrap()
        .unwrap();
}

fn assert_request_debug_is_clean(record: &fake::Recorded, secrets: &[&str]) {
    let debug = format!("{:?}", record.request);
    for secret in secrets {
        assert!(!debug.contains(secret));
    }
}

fn assert_http_requests(records: &[fake::Recorded], token: &str, initial: &str, final_jwt: &str) {
    let secrets = [token, initial, final_jwt];
    let mut uploads = 0usize;
    for record in records {
        let url = record.request.url.as_str();
        assert!(url.starts_with("https://api.cloudflare.test"), "{url}");
        assert_request_debug_is_clean(record, &secrets);
        if url.ends_with("/workers/assets/upload?base64=true") {
            uploads = uploads.saturating_add(1);
            assert_eq!(record.authorization, format!("Bearer {initial}"));
        } else {
            assert_eq!(record.authorization, format!("Bearer {token}"));
        }
    }
    assert_ne!(uploads, 0);
}

fn assert_inside_requests(records: &[fake::Recorded], token: &str, initial: &str, final_jwt: &str) {
    assert_ne!(records.len(), 0);
    let secrets = [token, initial, final_jwt];
    for record in records {
        assert!(
            record
                .request
                .url
                .as_str()
                .starts_with("https://harbour-yoga.example.com/")
        );
        assert_request_debug_is_clean(record, &secrets);
        assert_ne!(record.authorization, format!("Bearer {token}"));
        assert_ne!(record.authorization, format!("Bearer {initial}"));
        assert_ne!(record.authorization, format!("Bearer {final_jwt}"));
    }
}

#[test]
fn the_token_goes_only_to_the_api_and_the_jwt_only_to_uploads() {
    let life = Life::new(&[("1.2.3", "1.2.3", "v1")], None);
    life.drive();
    let account_debug = format!("{:?}", life.account);
    let host_debug = format!("{:?}", life.host());
    let probe = life.host().probe(&life.instance()).now_or_never().unwrap();
    assert!(probe.unwrap().is_some());
    let world = life.fake.world.borrow();
    let token = world.token.clone();
    let session = world.sessions.values().next().unwrap();
    let initial = session.initial_jwt.clone();
    let final_jwt = session.final_jwt.clone();
    assert_ne!(initial, final_jwt);
    assert!(
        world.scripts["harbour-yoga"]
            .assets
            .contains_key("/index.html")
    );
    for text in [&account_debug, &host_debug] {
        for secret in [&token, &initial, &final_jwt] {
            assert!(!text.contains(secret));
        }
    }
    assert_http_requests(&world.requests, &token, &initial, &final_jwt);
    assert_inside_requests(&world.inside_requests, &token, &initial, &final_jwt);
}

#[test]
fn the_rules_for_headers_and_redirects_are_no_pages() {
    let life = Life::new(&[("1.2.3", "1.2.3", "v1")], None);
    life.drive();
    let world = life.fake.world.borrow();
    let script = &world.scripts["harbour-yoga"];
    assert_eq!(script.metadata["limits"]["cpu_ms"], 300_000);
    assert_eq!(script.metadata["limits"]["subrequests"], 1_000_000);
    let config = &script.metadata["assets"]["config"];
    let headers = "/live\n  Referrer-Policy: no-referrer\n";
    assert_eq!(config["_headers"].as_str(), Some(headers));
    assert_eq!(config["_redirects"].as_str(), Some("/old /new 302\n"));
    let pages: Vec<_> = script.assets.keys().collect();
    assert_eq!(pages, ["/index.html"]);
}

#[test]
fn the_upkeep_object_is_gone_after_a_probe_even_a_failed_one() {
    let life = Life::new(&[("1.2.3", "1.2.3", "v1")], None);
    life.drive();
    assert_eq!(life.fake.world.borrow().upkeep_objects().len(), 0);
    let host = life.host();
    let instance = life.instance();
    let health = host.probe(&instance).now_or_never().unwrap().unwrap();
    assert!(health.is_some());
    assert_eq!(life.fake.world.borrow().upkeep_objects().len(), 0);
    life.fake.world.borrow_mut().inside_fails.set(true);
    let failed = host.probe(&instance).now_or_never().unwrap().unwrap();
    assert!(failed.is_none());
    assert_eq!(life.fake.world.borrow().upkeep_objects().len(), 0);
}

#[test]
fn with_no_buckets_nothing_is_uploaded_and_the_first_jwt_is_used() {
    let package = make_package("1.2.3", "v1", &json!({}));
    let (account, fake, entropy) = direct_host(package, None, true);
    let host = cloudflare(&account, &fake, &entropy);
    let instance = instance_of("studio-one", 1);
    upload_direct(&host, &instance);
    let world = fake.world.borrow();
    assert!(world.requests.iter().all(|record| {
        !record
            .request
            .url
            .as_str()
            .contains("/workers/assets/upload")
    }));
    let session = world.sessions.values().next().unwrap();
    assert_eq!(session.initial_jwt, session.final_jwt);
    assert!(session.uploaded.is_empty());
    let script = &world.scripts["studio-one"];
    assert_eq!(
        script.metadata["assets"]["jwt"].as_str(),
        Some(session.initial_jwt.as_str())
    );
    assert!(script.assets.is_empty());
}

fn set_move_answer(life: &Life, status: u16, body: serde_json::Value) {
    life.fake
        .world
        .borrow_mut()
        .instances
        .get_mut("harbour-yoga")
        .unwrap()
        .move_answer = Some((status, body));
}

fn last_inside(life: &Life) -> (fake::Recorded, String) {
    let world = life.fake.world.borrow();
    (
        world.inside_requests.last().unwrap().clone(),
        world.token.clone(),
    )
}

#[test]
fn a_move_door_standing_goes_through_the_upkeep_door() {
    use openmind_core::moving::NewState;

    use crate::run::{MoveAnswer, MoveAsked};
    let life = Life::new(&[("1.2.3", "1.2.3", "v1")], None);
    life.drive();
    let host = life.host();
    let instance = life.instance();
    let standing =
        crate::fake::move_standing("https://old.example.com", NewState::Rehearsing, None, false);
    set_move_answer(&life, 200, serde_json::to_value(&standing).unwrap());
    let answer = host
        .move_door(&instance, MoveAsked::Standing)
        .now_or_never()
        .unwrap()
        .unwrap();
    match answer {
        MoveAnswer::Stands(standing) => assert_eq!(standing.state, NewState::Rehearsing),
        other @ (MoveAnswer::NotThere | MoveAnswer::Refused { .. }) => {
            panic!("not a standing: {other:?}")
        }
    }
    assert_eq!(life.fake.world.borrow().upkeep_objects().len(), 0);
    let (record, token) = last_inside(&life);
    assert!(
        record
            .request
            .url
            .as_str()
            .ends_with("/api/upkeep/move/standing")
    );
    assert_ne!(record.authorization, format!("Bearer {token}"));
}

#[test]
fn a_move_door_begin_sends_the_body_and_keeps_a_refusal() {
    use crate::run::{MoveAnswer, MoveAsked};
    let life = Life::new(&[("1.2.3", "1.2.3", "v1")], None);
    life.drive();
    let host = life.host();
    let instance = life.instance();
    set_move_answer(
        &life,
        409,
        json!({
            "code": "wrong_moment",
            "status": 409,
            "params": { "reason": "not_empty" },
            "fields": [],
            "reference": "ref_1"
        }),
    );
    let claim = Secret::new("claim-made-up".to_owned());
    let answer = host
        .move_door(
            &instance,
            MoveAsked::Begin {
                from: "https://old.example.com".to_owned(),
                address: "https://harbour-yoga.example.com".to_owned(),
                claim,
            },
        )
        .now_or_never()
        .unwrap()
        .unwrap();
    assert_eq!(
        answer,
        MoveAnswer::Refused {
            code: "wrong_moment".to_owned(),
            reason: "not_empty".to_owned(),
        }
    );
    let (record, _token) = last_inside(&life);
    assert_eq!(record.request.method, openmind_ports::http::Method::Post);
    assert!(
        record
            .request
            .url
            .as_str()
            .ends_with("/api/upkeep/move/begin")
    );
    assert!(!format!("{:?}", record.request).contains("claim-made-up"));
    let body = record.request.body.as_ref().unwrap();
    assert!(String::from_utf8_lossy(&body.bytes).contains("claim-made-up"));
}

#[test]
fn a_move_door_tells_not_there_and_a_later_fault() {
    use crate::run::{MoveAnswer, MoveAsked};
    let life = Life::new(&[("1.2.3", "1.2.3", "v1")], None);
    life.drive();
    let host = life.host();
    let instance = life.instance();
    set_move_answer(&life, 404, json!({}));
    let answer = host
        .move_door(&instance, MoveAsked::Standing)
        .now_or_never()
        .unwrap()
        .unwrap();
    assert_eq!(answer, MoveAnswer::NotThere);
    set_move_answer(&life, 503, json!({}));
    let answer = host
        .move_door(&instance, MoveAsked::Standing)
        .now_or_never()
        .unwrap();
    assert_eq!(answer, Err(crate::run::HostFault::Later));
    assert_eq!(life.fake.world.borrow().upkeep_objects().len(), 0);
}

#[test]
fn the_upkeep_state_carries_the_move_of_the_instance() {
    let life = Life::new(&[("1.2.3", "1.2.3", "v1")], None);
    life.drive();
    let host = life.host();
    let instance = life.instance();
    life.fake
        .world
        .borrow_mut()
        .instances
        .get_mut("harbour-yoga")
        .unwrap()
        .moving = Some(json!({
        "side": "old",
        "state": "stopped",
        "other": "https://new.example.com",
        "may_be_deleted": true
    }));
    let health = host
        .probe(&instance)
        .now_or_never()
        .unwrap()
        .unwrap()
        .unwrap();
    let moving = health.moving.unwrap();
    assert_eq!(moving.side, crate::run::MovingSide::Old);
    assert_eq!(moving.state, "stopped");
    assert_eq!(moving.to.as_deref(), Some("https://new.example.com"));
    assert!(moving.may_be_deleted);
    life.fake
        .world
        .borrow_mut()
        .instances
        .get_mut("harbour-yoga")
        .unwrap()
        .moving = Some(json!({ "side": "sideways", "state": "x" }));
    let health = host
        .probe(&instance)
        .now_or_never()
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(health.moving.is_none());
}
