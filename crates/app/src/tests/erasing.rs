//! A studio erases a client, and nothing that names them stays behind.

mod back;
mod back_tests;
mod imports;

use std::cell::Cell;
use std::rc::Rc;

use async_trait::async_trait;
use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_adapters::linked::AllApps;
use openmind_adapters::stripe::StripeAccounts;
use openmind_contract::erasing::{
    EraseMe, ErasePerson, Erasures, ListErasures, LookAtErasure, LookAtMyErasure,
};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::started::KeepStarted;
use openmind_core::access::{Actor, ApiScope, HeldRole, OwnWork, Role, RoleAt, Scope, Strength};
use openmind_core::contact::Email;
use openmind_core::erasing::{MentionIn, Unsettled};
use openmind_core::id::{Connection, EffectRow, Merchant, Person, Session, id_text};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::started::Answers;
use openmind_ports::ambient::Clock;
use openmind_ports::http::{Http, Limits, Request};
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{Ending, Store};
use openmind_ports::service::{FaultKind, Written};
use openmind_testkit::ambient::SetClock;
use openmind_testkit::files::MemoryFiles;
use openmind_testkit::http::Reply;
use openmind_testkit::mailchimp::FakeMailchimp;
use openmind_testkit::messages::Mailbox;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::stripe::{FakeStripe, Mishap};
use openmind_testkit::texts::{Phones, text_fault};
use openmind_testkit::videos::VideoShelf;
use openmind_testkit::websites::SomeWebsites;

use super::booking::{Desk, EVE};
use super::cards::{apps_through, no_apps, no_cards, through};
use super::office::{ANA, BO, CY, Office, wrong};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::action::SessionChange;
use crate::effects::{Outside, run_due};
use crate::erasing::{address_mark, client_mark, email_mark};

const MINE: &str = "studio@example.com";
const FAR: i64 = 4_102_444_800_000;

const FULL_RECORD: &str = r#"
UPDATE people SET given_name = 'Eve', family_name = 'Marsh', born_on = '1990-01-02',
  pronouns = 'she/her', locale = 'en', home_studio_id = 'stu_00000000010000000000000000'
WHERE person_id = 'per_00000000050000000000000000';
INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary) VALUES
  ('cnt_00000000950000000000000000', 'per_00000000050000000000000000', 'email',
   'eve@example.com', 1, 1),
  ('cnt_00000000960000000000000000', 'per_00000000050000000000000000', 'phone',
   '+12025550155', 0, 1);
INSERT INTO tags VALUES ('tag_00000000010000000000000000', 'Regulars', '#336699', 'person', NULL, NULL);
INSERT INTO person_tags VALUES ('per_00000000050000000000000000',
  'tag_00000000010000000000000000', 'staff', 'per_00000000010000000000000000', 0);
INSERT INTO client_levels VALUES ('lev_00000000010000000000000000', 'Gold', 1, 0, NULL);
INSERT INTO person_levels VALUES ('ple_00000000950000000000000000',
  'per_00000000050000000000000000', 'lev_00000000010000000000000000', NULL,
  'per_00000000010000000000000000', 0, 0);
INSERT INTO consents VALUES ('per_00000000050000000000000000', 'email', 'marketing',
  'granted', 'settings', 0);
INSERT INTO forms VALUES ('frm_00000000010000000000000000', 'waiver', 'Waiver', 1, 1, NULL, 1, 0, NULL);
INSERT INTO form_editions VALUES ('frm_00000000010000000000000000', 1, '{}', NULL, 0);
INSERT INTO files (file_id, r2_key, purpose, media_type, bytes, sha256, visibility, person_id,
  created_at) VALUES
  ('fil_00000000950000000000000000', 'r2/95', 'document', 'text/plain', 3, 'sha95', 'staff',
   'per_00000000050000000000000000', 0),
  ('fil_00000000960000000000000000', 'r2/96', 'document', 'text/plain', 3, 'sha96', 'staff',
   NULL, 0);
INSERT INTO form_answers (form_answer_id, form_id, edition, person_id, answers_sealed,
  signed_name, signed_at, document_file_id) VALUES
  ('fan_00000000950000000000000000', 'frm_00000000010000000000000000', 1,
   'per_00000000050000000000000000', NULL, 'Eve Marsh', 0,
   'fil_00000000960000000000000000');
INSERT INTO notes (note_id, person_id, studio_id, audience, sensitive, body, author_id, created_at,
  kind, file_id, pinned, version) VALUES
  ('nte_00000000950000000000000000', 'per_00000000050000000000000000',
   'stu_00000000010000000000000000', 'all_staff', 0, 'Eve Marsh prefers mornings',
   'per_00000000010000000000000000', 0, 'note', 'fil_00000000960000000000000000', 0, 1);
INSERT INTO texts (effect_id, person_id, merchant_id, kind, month, parts, state, outside_id, at)
VALUES ('eff_00000000950000000000000000', 'per_00000000050000000000000000',
  'mer_00000000010000000000000000', 'welcome', '2027-01', 1, 'sent', 'SM5', 0);
INSERT INTO imports (import_id, merchant_id, studio_id, source, future_uses, state, round,
  started_by, started_at) VALUES ('imp_00000000010000000000000000',
  'mer_00000000010000000000000000', 'stu_00000000010000000000000000', 'mindbody',
  'already_taken', 'applied', 1, 'per_00000000010000000000000000', 0);
INSERT INTO import_rows (import_id, part, outside_id, who, record_json, record_hash,
  troubles_json, verdict, sort, round, our_id, made) VALUES
  ('imp_00000000010000000000000000', 'people', 'OLD-5', 'OLD-5', '{}', 'h1', '[]', 'create',
   '1', 1, 'per_00000000050000000000000000', 1),
  ('imp_00000000010000000000000000', 'bookings', 'B-5', 'OLD-5', '{}', 'h2', '[]', 'create',
   '2', 1, NULL, 0);
INSERT INTO old_notices (import_id, message_id, kind, class_id, who, booking_id, at, late,
  places, taken, heard_at) VALUES ('imp_00000000010000000000000000', 'm1', 'booked', 'C-5',
  'OLD-5', 'B-5', 0, 0, 1, 1, 0);
INSERT INTO old_answers (import_id, about, outside_id, at, theirs_json, ours_json, differs)
VALUES ('imp_00000000010000000000000000', 'client', 'OLD-5', 0, '{}', '{}', 0);
INSERT INTO unheard_bookings VALUES ('imp_00000000010000000000000000', 'B-5', 0);
INSERT INTO payment_methods (payment_method_id, person_id, merchant_id, provider_ref, kind,
  brand, last4, expires, is_default, state) VALUES
  ('pmt_00000000950000000000000000', 'per_00000000050000000000000000',
   'mer_00000000010000000000000000', 'pm_5', 'card', 'visa', '4242', '2030-01', 1, 'usable');
INSERT INTO payment_customers (person_id, merchant_id, provider_customer) VALUES ('per_00000000050000000000000000',
  'mer_00000000010000000000000000', 'cus_000');
INSERT INTO connections (connection_id, service, studio_id, merchant_id, outside_account,
  outside_name, via, state, switches_json, created_at) VALUES
  ('con_00000000010000000000000000', 'mailchimp',
  'stu_00000000010000000000000000', 'mer_00000000010000000000000000', 'mailchimp-account',
  'Studio', 'key', 'working', '{}', 0);
INSERT INTO audience_links (connection_id, address, state, people_json, content_hash) VALUES
  ('con_00000000010000000000000000', 'eve@example.com', 'on',
   '["per_00000000050000000000000000"]', '');
INSERT INTO returned_mail VALUES ('eve@example.com', 0);
INSERT INTO try_out_mails (mail_no, to_email, subject, body, sent_at) VALUES
  (1, 'eve@example.com', 'Hi Eve Marsh', 'See you soon', 0);
INSERT INTO command_receipts (actor_key, idempotency_key, command, request_hash, answer_json,
  at) VALUES ('per_00000000050000000000000000', 'old-key', 'change_person', 'rh',
  '{"name":"Eve Marsh"}', 0);
INSERT INTO kept_noes (kind, about, request_json, at) VALUES
  ('email', 'eve@example.com', '{"name":"Eve Marsh"}', 0);
INSERT INTO change_sets (change_set_id, title, person_id, changes_json, previews_json,
  needs_person, state, created_at, expires_at) VALUES
  ('chg_00000000950000000000000000', 'Fix Eve Marsh', 'per_00000000050000000000000000',
   '[{"name":"Eve Marsh"}]', '[]', 0, 'open', 0, 9999999999999);
INSERT INTO auth_challenges (challenge_id, kind, subject_hash, data_json, attempts_left,
  expires_at) VALUES ('cha_00000000950000000000000000', 'email_code', 'hash',
  '{"email":"eve@example.com"}', 3, 9999999999999);
INSERT INTO auth_sessions (auth_session_id, person_id, token_hash, client, strength, created_at,
  last_seen_at, expires_at) VALUES ('aus_00000000950000000000000000',
  'per_00000000050000000000000000', 'token-hash-5', 'web', 'password', 0, 0, 9999999999999);
INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
  run_after, give_up_at, created_at) VALUES ('eff_00000000970000000000000000', 'SendNotice',
  '{"kind":"SendNotice","person":"per_00000000050000000000000000"}', 'background',
  'notice:per_00000000050000000000000000', 'safe',
  'person:per_00000000050000000000000000', 'done', 0, 9999999999999, 0);
INSERT INTO past_visits (import_id, outside_id, person_id, service_name, on_day, outcome) VALUES
  ('imp_00000000010000000000000000', 'PV-5', 'per_00000000050000000000000000', 'Flow',
   '2026-12-01', 'attended');
INSERT INTO past_sales (import_id, outside_id, person_id, on_day, description, paid_with,
  total_cents) VALUES ('imp_00000000010000000000000000', 'PS-5',
  'per_00000000050000000000000000', '2026-12-01', 'Ten classes', 'card 4242', 10000);
INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, channel, state,
  currency, subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents, created_at,
  paid_at, version) VALUES ('ord_00000000950000000000000000', 5,
  'mer_00000000010000000000000000', 'stu_00000000010000000000000000',
  'per_00000000050000000000000000', 'web', 'paid', 'USD', 10000, 0, 0, 0, 10000, 0, 0, 1);
INSERT INTO order_lines (order_line_id, order_id, product_id, for_person_id, quantity,
  unit_cents, discount_cents, tax_cents, total_cents, fulfil_json) VALUES
  ('oln_00000000950000000000000000', 'ord_00000000950000000000000000',
   'prd_00000000010000000000000000', 'per_00000000050000000000000000', 1, 10000, 0, 0,
   10000, '{}');
INSERT INTO payments (payment_id, order_id, merchant_id, tender, amount_cents,
  platform_fee_base_cents, platform_fee_cents, state, provider_ref, attempt, idempotency_key,
  created_at) VALUES ('pay_00000000950000000000000000', 'ord_00000000950000000000000000',
  'mer_00000000010000000000000000', 'card', 10000, 10000, 0, 'succeeded', 'pi_5', 1,
  'idem-pay-5', 0);
INSERT INTO journal_entries (entry_id, merchant_id, studio_id, on_day, kind, source_kind,
  source_id, created_at) VALUES ('jrn_00000000950000000000000000',
  'mer_00000000010000000000000000', 'stu_00000000010000000000000000', '2027-01-05',
  'payment', 'payment', 'pay_00000000950000000000000000', 0);
INSERT INTO journal_lines (entry_id, line, account, amount_cents) VALUES
  ('jrn_00000000950000000000000000', 1, 'provider_clearing', 10000),
  ('jrn_00000000950000000000000000', 2, 'revenue_classes', -10000);
"#;

fn check_value(table: &str, column: &str, value: &str, needles: &[&str]) {
    for needle in needles {
        assert!(
            !value.contains(needle),
            "{table}.{column} holds {needle}: {value}"
        );
    }
}

fn script(studio: &Studio, sql: String) {
    let sql: &'static str = Box::leak(sql.into_boxed_str());
    studio.script(sql);
}

fn seal(root: &RootKey, id: &str, kept: &serde_json::Value) -> String {
    let plain = serde_json::to_string(kept).unwrap();
    root.seal(Purpose::ServiceSecret, id, &Secret::new(plain), [0; 24])
        .unwrap()
}

struct World {
    stripe: Rc<FakeStripe>,
    mailchimp: Rc<FakeMailchimp>,
}

#[async_trait(?Send)]
impl Http for World {
    async fn send(&self, request: &Request, _: Limits) -> Reply {
        if request.url.as_str().contains("mailchimp.com/") {
            self.mailchimp.reply(request)
        } else {
            self.stripe.hears(request)
        }
    }
}

/// A studio with a made-up Stripe, Mailchimp and phone network behind the real adapters.
struct Scene {
    desk: Desk,
    clock: Rc<SetClock>,
    stripe: Rc<FakeStripe>,
    mailchimp: Rc<FakeMailchimp>,
    phones: Phones,
    files: MemoryFiles,
    accounts: StripeAccounts,
    apps: AllApps,
}

impl Scene {
    fn open() -> Self {
        let desk = Desk::open();
        let clock = Rc::new(SetClock::at(desk.classes.office.now));
        let stripe = Rc::new(FakeStripe::new(Rc::clone(&clock), []).with_someone());
        let mailchimp = Rc::new(FakeMailchimp::new(Rc::clone(&clock), []));
        let world = Rc::new(World {
            stripe: Rc::clone(&stripe),
            mailchimp: Rc::clone(&mailchimp),
        });
        let http: Rc<dyn Http> = world;
        let accounts = through(Rc::clone(&http), &clock);
        let apps = apps_through(http, &clock);
        Self {
            desk,
            clock,
            stripe,
            mailchimp,
            phones: Phones::default(),
            files: MemoryFiles::default(),
            accounts,
            apps,
        }
    }

    fn ready() -> Self {
        let scene = Self::open();
        scene.desk.classes.office.studio.script(FULL_RECORD);
        scene.prepare();
        scene
    }

    /// Gives the three services working accounts for the merchant.
    fn prepare(&self) {
        let studio = &self.desk.classes.office.studio;
        let root = &studio.secrets.root;
        let key = self.mailchimp.makes_key(MINE);
        let mailchimp = seal(
            root,
            "con_00000000010000000000000000",
            &serde_json::json!({
                "lasting": null,
                "access": format!("us19 {key}"),
                "until": null,
            }),
        );
        let stripe = seal(
            root,
            "con_00000000020000000000000000",
            &serde_json::json!({
                "key": "rk_live_51Example",
                "news_secret": null,
            }),
        );
        let twilio = seal(
            root,
            "con_00000000030000000000000000",
            &serde_json::json!({
                "key": "SK00000000000000000000000000000000",
                "secret": "from-twilio-secret",
                "service": "MG00000000000000000000000000000000",
            }),
        );
        script(
            studio,
            format!(
                "UPDATE connections SET outside_account = 'id-of-{MINE}',
                   outside_name = '{MINE}', outside_place = 'a1b2c3',
                   credentials_sealed = '{mailchimp}', state = 'working'
                 WHERE connection_id = 'con_00000000010000000000000000';
                 INSERT INTO connections (connection_id, service, studio_id, merchant_id,
                   outside_account, credentials_sealed, via, state, switches_json, created_at)
                 VALUES
                   ('con_00000000020000000000000000', 'stripe',
                    'stu_00000000010000000000000000', 'mer_00000000010000000000000000',
                    'pk_live_51Example', '{stripe}', 'key', 'working', '{{}}', 0),
                   ('con_00000000030000000000000000', 'twilio',
                    'stu_00000000010000000000000000', 'mer_00000000010000000000000000',
                    'AC00000000000000000000000000000000', '{twilio}', 'key', 'working',
                    '{{}}', 0);
                 INSERT INTO text_accounts VALUES
                   ('con_00000000030000000000000000', 'none', 0, 0, 1000);"
            ),
        );
        self.mailchimp.joins(MINE, "eve@example.com");
    }

    fn erased(&self) {
        let erase = ErasePerson {
            person_id: id(EVE),
            typed_name: "Eve Marsh".into(),
        };
        assert!(self.desk.act(ANA, &erase).is_ok());
    }

    fn does_effects(&self) {
        let office = &self.desk.classes.office;
        let messages = Mailbox::default();
        let files = &self.files;
        let videos = VideoShelf::default();
        let rooms = LiveHouse::default();
        let websites = SomeWebsites::default();
        let outside = Outside {
            store: &office.studio.store,
            clock: &*self.clock,
            pause: &*self.clock,
            secrets: &office.studio.secrets,
            ids: &office.studio.ids,
            messages: &messages,
            files,
            accounts: &self.accounts,
            apps: &self.apps,
            texting: &self.phones,
            videos: &videos,
            rooms: &rooms,
            entropy: &office.studio.bytes,
            websites: &websites,
            old_sides: &openmind_ports::moving::NoOldInstances,
            copy: None,
        };
        run_due(outside).now_or_never().unwrap().unwrap();
    }

    /// Runs only the daily job that tries errands again.
    fn forgets(&self) {
        let studio = &self.desk.classes.office.studio;
        let now = self.clock.now();
        let mut rows = Vec::new();
        for job in JobName::ALL {
            let next_at = if job == JobName::ForgetArrivals {
                0
            } else {
                FAR
            };
            rows.push((job, next_at));
        }
        let stored: Result<(), DbFault> = studio.store.0.transact(|tx| {
            for (job, next_at) in rows {
                let name = serde_json::to_value(job).unwrap();
                let name = name.as_str().unwrap();
                tx.run(
                    "INSERT INTO jobs (job, next_at) VALUES (?, ?)
                     ON CONFLICT (job) DO UPDATE SET next_at = excluded.next_at",
                    &[name.into(), next_at.into()],
                )?;
            }
            Ok(())
        });
        stored.unwrap();
        let ask = Ask {
            now,
            ..studio.ask(&Actor::Job(OwnWork::TimedJobs))
        };
        crate::jobs::run_at_once(&studio.store, &ask).unwrap();
    }
}

fn run_plain(desk: &Desk) {
    let office = &desk.classes.office;
    let clock = SetClock::at(office.now);
    let messages = Mailbox::default();
    let files = MemoryFiles::default();
    let accounts = no_cards();
    let apps = no_apps();
    let texting = Phones::default();
    let videos = VideoShelf::default();
    let rooms = LiveHouse::default();
    let websites = SomeWebsites::default();
    let old_sides = openmind_ports::moving::NoOldInstances;
    let outside = Outside {
        store: &office.studio.store,
        clock: &clock,
        pause: &clock,
        secrets: &office.studio.secrets,
        ids: &office.studio.ids,
        messages: &messages,
        files: &files,
        accounts: &accounts,
        apps: &apps,
        texting: &texting,
        videos: &videos,
        rooms: &rooms,
        entropy: &office.studio.bytes,
        websites: &websites,
        old_sides: &old_sides,
        copy: None,
    };
    run_due(outside).now_or_never().unwrap().unwrap();
}

fn assert_no_trace(studio: &Studio) {
    let needles = ["Eve", "Marsh", "eve@example.com", "+12025550155"];
    // `_ledger` has the rows of before until its readers took them. The one of these tests never does.
    let tables = studio
        .store
        .0
        .look(|tx| {
            tx.rows(
                "SELECT name FROM sqlite_master WHERE type = 'table'
                   AND name NOT LIKE 'sqlite_%' AND name <> '_ledger' ORDER BY name",
                &[],
                |row| row.text("name"),
            )
        })
        .unwrap();
    for table in tables {
        let columns = studio
            .store
            .0
            .look(|tx| {
                tx.rows(
                    "SELECT name FROM pragma_table_info(?) ORDER BY cid",
                    &[table.as_str().into()],
                    |row| row.text("name"),
                )
            })
            .unwrap();
        for column in columns {
            let safe = |word: &str| word.replace('"', "\"\"");
            let sql = format!(
                "SELECT CAST(\"{}\" AS TEXT) AS v FROM \"{}\" WHERE \"{}\" IS NOT NULL",
                safe(&column),
                safe(&table),
                safe(&column)
            );
            let sql: &'static str = Box::leak(sql.into_boxed_str());
            let values = studio
                .store
                .0
                .look(|tx| tx.rows(sql, &[], |row| row.maybe_text("v")))
                .unwrap();
            for value in values.into_iter().flatten() {
                check_value(&table, &column, &value, &needles);
            }
        }
    }
}

fn marks_of(studio: &Studio, person: u8) -> Vec<String> {
    studio
        .store
        .0
        .look(|tx| {
            tx.rows(
                "SELECT mark FROM erased_marks WHERE person_id = ? ORDER BY mark",
                &[id::<Person>(person).as_str().into()],
                |row| row.text("mark"),
            )
        })
        .unwrap()
}

fn sum_of_lines(studio: &Studio) -> i64 {
    studio
        .store
        .0
        .look(|tx| {
            tx.rows(
                "SELECT sum(amount_cents) AS n FROM journal_lines",
                &[],
                |row| row.int("n"),
            )
        })
        .unwrap()[0]
}

fn assert_kept(studio: &Studio, sum_before: i64) {
    let people = studio.count(
        "SELECT count(*) AS n FROM people WHERE person_id =
           'per_00000000050000000000000000' AND state = 'erased' AND given_name = 'Erased client'
           AND family_name = '' AND born_on IS NULL AND pronouns IS NULL AND home_studio_id IS NULL",
    );
    assert_eq!(people, 1);
    assert_eq!(
        (
            studio.count("SELECT count(*) AS n FROM orders WHERE buyer_id = 'per_00000000050000000000000000'"),
            studio.count("SELECT count(*) AS n FROM order_lines WHERE for_person_id = 'per_00000000050000000000000000'"),
            studio.count("SELECT count(*) AS n FROM bookings WHERE person_id = 'per_00000000050000000000000000'"),
            studio.count("SELECT count(*) AS n FROM entitlements WHERE person_id = 'per_00000000050000000000000000'"),
        ),
        (1, 1, 1, 1)
    );
    assert_eq!(sum_of_lines(studio), sum_before);
    assert_eq!(studio.count("SELECT count(*) AS n FROM files"), 0);
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM effects WHERE kind = 'DeleteFile'"),
        0
    );
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM erasure_errands WHERE service = 'files'"),
        2
    );
    assert_eq!(studio.count("SELECT count(*) AS n FROM erasure_errands"), 5);
}

fn assert_marks_and_list(desk: &Desk, studio: &Studio) {
    let root = &studio.secrets.root;
    let mut expected = vec![
        client_mark(root, &id::<Merchant>(1), "mindbody", "OLD-5"),
        email_mark(root, "eve@example.com"),
        address_mark(root, "eve@example.com", "Eve").unwrap(),
        address_mark(root, "+12025550155", "Eve").unwrap(),
    ];
    expected.sort();
    assert_eq!(marks_of(studio, EVE), expected);
    let list: Erasures = read(desk.classes.office.look::<ListErasures>(ANA));
    assert_eq!(list.items.len(), 1);
    assert_eq!(
        list.items[0].open_at,
        ["files", "mailchimp", "stripe", "twilio"]
    );
    assert!(!list.items[0].is_kept);
}

#[test]
fn nothing_knows_them_afterwards() {
    let desk = Desk::open();
    desk.classes.office.studio.is_spoiled.set(true);
    desk.give_pass(EVE, 10);
    let class = desk.class("2027-01-08", 3);
    assert!(desk.book(EVE, &class).is_ok());
    let studio = &desk.classes.office.studio;
    studio.script(FULL_RECORD);
    studio.script(
        "UPDATE entitlements SET state = 'expired' WHERE person_id =
           'per_00000000050000000000000000';
         UPDATE bookings SET state = 'attended' WHERE person_id =
           'per_00000000050000000000000000';",
    );
    assert_eq!(
        studio.count(
            "SELECT count(*) AS n FROM journal_lines WHERE entry_id =
               'jrn_00000000950000000000000000'"
        ),
        2
    );
    let sum_before = sum_of_lines(studio);
    let erase = ErasePerson {
        person_id: id(EVE),
        typed_name: "  eve   MARSH ".into(),
    };
    assert!(desk.act(ANA, &erase).is_ok());
    assert_kept(studio, sum_before);
    assert_marks_and_list(&desk, studio);
    run_plain(&desk);
    assert_eq!(studio.count("SELECT count(*) AS n FROM erasure_errands"), 0);
    let list: Erasures = read(desk.classes.office.look::<ListErasures>(ANA));
    assert_eq!(list.items[0].open_at, Vec::<String>::new());
    assert_no_trace(studio);
}

/// A command someone sent, and an email to them, each with an address.
fn sent_something(studio: &Studio, (number, at): (usize, i64), address: &str) {
    let time = u64::try_from(at).unwrap();
    let effect = id_text("eff", time, [u8::try_from(number).unwrap(); 10]);
    let sql = format!(
        r#"INSERT INTO command_receipts VALUES ('!{number:03}', 'k', 'c', 'h', '{{"to":"{address}"}}', {at});
         INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
           run_after, give_up_at, created_at) VALUES
         ('{effect}', 'SendNotice', '{{"to":"{address}"}}', 'background', 'sent:{number}', 'safe',
          'sent:{number}', 'done', {at}, {at}, {at});"#
    );
    studio.script(Box::leak(sql.into_boxed_str()));
}

fn left(studio: &Studio) -> (i64, i64) {
    (
        studio.count("SELECT count(*) AS n FROM command_receipts WHERE actor_key GLOB '!*'"),
        studio.count("SELECT count(*) AS n FROM effects WHERE once_key GLOB 'sent:*'"),
    )
}

#[test]
fn what_others_do_during_the_search_is_found_too() {
    let desk = Desk::open();
    let office = &desk.classes.office;
    let studio = &office.studio;
    studio.is_spoiled.set(true);
    studio.script(FULL_RECORD);
    let now = office.now.as_millisecond();
    sent_something(studio, (100, 1), "eve@example.com");
    sent_something(studio, (101, 1), "new@example.com");
    sent_something(studio, (102, 1), "someone@example.com");
    let erase = ErasePerson {
        person_id: id(EVE),
        typed_name: "Eve Marsh".into(),
    };
    let rounds = Cell::new(0);
    let done = office.act_between(ANA, &erase, |round| {
        rounds.set(round);
        // Each stands before the last one, where the search has been.
        if round <= 60 {
            sent_something(studio, (99 - round, now), "eve@example.com");
        }
        // The search has passed what has this address by now.
        if round == 8 {
            studio.script(
                "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
                   is_primary) VALUES ('cnt_00000000970000000000000000',
                   'per_00000000050000000000000000', 'email', 'new@example.com', 0, 0);",
            );
        }
    });
    assert!(done.is_ok());
    assert!(rounds.get() > 12, "{}", rounds.get());
    // Only the one to someone else.
    assert_eq!(left(studio), (1, 1));
}

#[test]
fn whoever_lost_their_role_during_the_search_erases_nobody() {
    let desk = Desk::open();
    let office = &desk.classes.office;
    office.studio.script(FULL_RECORD);
    let erase = ErasePerson {
        person_id: id(EVE),
        typed_name: "Eve Marsh".into(),
    };
    let refused = office.act_between(ANA, &erase, |round| {
        if round == 2 {
            office.studio.script(
                "DELETE FROM role_grants WHERE person_id = 'per_00000000010000000000000000';",
            );
        }
    });
    assert_eq!(refused.unwrap_err().problem.code, ProblemCode::NotAllowed);
    let here = "SELECT count(*) AS n FROM people WHERE family_name = 'Marsh'";
    assert_eq!(office.studio.count(here), 1);
}

#[test]
fn an_address_that_two_joined_records_share_is_theirs() {
    let desk = Desk::open();
    let office = &desk.classes.office;
    let studio = &office.studio;
    studio.is_spoiled.set(true);
    studio.script(FULL_RECORD);
    studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, merged_into, created_at,
           updated_at) VALUES ('per_00000000080000000000000000', 'Evi', 'Marsh', 'merged',
           'per_00000000050000000000000000', 0, 0);
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary)
         VALUES ('cnt_00000000980000000000000000', 'per_00000000080000000000000000', 'email',
           'eve@example.com', 0, 1);",
    );
    sent_something(studio, (1, 1), "eve@example.com");
    sent_something(studio, (2, 1), "Evi Marsh");
    sent_something(studio, (3, 1), "Evi Marshall");
    sent_something(studio, (4, 1), "someone@example.com");
    let erase = ErasePerson {
        person_id: id(EVE),
        typed_name: "Eve Marsh".into(),
    };
    assert!(office.act(ANA, &erase).is_ok());
    // The whole name counts inside a longer one too.
    assert_eq!(left(studio), (1, 1));
}

/// What a colleague began and has not finished.
#[test]
fn an_unfinished_form_that_names_them_goes() {
    let desk = Desk::open();
    let office = &desk.classes.office;
    office.studio.script(FULL_RECORD);
    // Longer than a pattern may be.
    office.studio.script(
        "UPDATE contact_points SET value =
           'eve.marsh.of.the.long.and.winding.road.by.the.harbour@example.com'
         WHERE contact_point_id = 'cnt_00000000950000000000000000';",
    );
    let texts = [
        "For eve marsh",
        "Ask Eve.Marsh.of.the.long.and.winding.road.by.the.harbour@example.com",
        EVE_ID,
        "For everyone",
    ];
    for (number, text) in texts.iter().enumerate() {
        let form = KeepStarted {
            about: number.to_string().into(),
            version: 0,
            answers: Answers::from([("copy.summary".to_owned(), vec![(*text).to_owned()])]),
            ..KeepStarted::example()
        };
        assert!(office.act(ANA, &form).is_ok());
    }
    let erase = ErasePerson {
        person_id: id(EVE),
        typed_name: "Eve Marsh".into(),
    };
    assert!(office.act(ANA, &erase).is_ok());
    let left = "SELECT count(*) AS n FROM started_forms";
    let others = "SELECT count(*) AS n FROM started_forms WHERE about = '3'";
    assert_eq!(
        (office.studio.count(left), office.studio.count(others)),
        (1, 1)
    );
}

const EVE_ID: &str = "per_00000000050000000000000000";

#[test]
fn whoever_gets_something_to_settle_during_the_search_is_not_erased() {
    let desk = Desk::open();
    let office = &desk.classes.office;
    office.studio.script(FULL_RECORD);
    let erase = ErasePerson {
        person_id: id(EVE),
        typed_name: "Eve Marsh".into(),
    };
    let refused = office.act_between(ANA, &erase, |round| {
        if round == 2 {
            desk.give_pass(EVE, 10);
        }
    });
    assert_eq!(refused.unwrap_err().problem.code, ProblemCode::NotSettled);
    let here = "SELECT count(*) AS n FROM people WHERE family_name = 'Marsh'";
    assert_eq!(office.studio.count(here), 1);
}

#[test]
fn other_companies_delete_what_they_held_and_nothing_stays() {
    let scene = Scene::ready();
    let studio = &scene.desk.classes.office.studio;
    scene.erased();
    assert_eq!(
        scene
            .desk
            .classes
            .office
            .studio
            .count("SELECT count(*) AS n FROM erasure_errands"),
        5
    );
    scene
        .files
        .0
        .borrow_mut()
        .insert("fil_00000000950000000000000000/0".to_owned(), vec![1, 2, 3]);
    scene
        .files
        .0
        .borrow_mut()
        .insert("fil_00000000960000000000000000/0".to_owned(), vec![4, 5, 6]);
    scene.does_effects();
    assert_eq!(
        scene
            .desk
            .classes
            .office
            .studio
            .count("SELECT count(*) AS n FROM erasure_errands"),
        0
    );
    assert_eq!((scene.stripe.customers(), scene.stripe.cards()), (0, 0));
    assert_eq!(scene.mailchimp.list(MINE), []);
    assert_eq!(*scene.phones.0.deleted.borrow(), ["SM5".to_owned()]);
    assert!(scene.files.0.borrow().is_empty());
    assert_no_trace(studio);
}

#[test]
fn a_service_that_is_down_keeps_its_errand_until_the_day_tries_again() {
    let scene = Scene::ready();
    let studio = &scene.desk.classes.office.studio;
    scene.erased();
    scene.stripe.meets(&[Mishap::Fail; 9]);
    scene.does_effects();
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM erasure_errands WHERE service = 'stripe'"),
        1
    );
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM erasure_errands WHERE service <> 'stripe'"),
        0
    );
    assert_eq!(scene.phones.0.deleted.borrow().len(), 1);
    assert_eq!(scene.mailchimp.list(MINE), []);

    scene.clock.pass(SignedDuration::from_hours(24));
    scene.does_effects();
    assert_eq!(studio.count("SELECT count(*) AS n FROM erasure_errands"), 1);
    scene.stripe.meets(&[]);
    scene.forgets();
    scene.does_effects();
    assert_eq!(studio.count("SELECT count(*) AS n FROM erasure_errands"), 0);
    assert_eq!((scene.stripe.customers(), scene.stripe.cards()), (0, 0));
}

#[test]
fn a_disconnected_service_does_not_keep_an_errand_open() {
    let scene = Scene::ready();
    let studio = &scene.desk.classes.office.studio;
    scene.erased();
    studio.script(
        "UPDATE connections SET state = 'removed', credentials_sealed = NULL
         WHERE connection_id = 'con_00000000010000000000000000'",
    );
    scene.does_effects();
    assert_eq!(studio.count("SELECT count(*) AS n FROM erasure_errands"), 0);
    assert_eq!(scene.mailchimp.list(MINE).len(), 1);
}

#[test]
fn an_address_shared_with_someone_else_stays_at_mailchimp() {
    let scene = Scene::ready();
    let studio = &scene.desk.classes.office.studio;
    studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
           is_primary) VALUES ('cnt_00000000970000000000000000',
           'per_00000000060000000000000000', 'email', 'eve@example.com', 0, 1);",
    );
    scene.erased();
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM erasure_errands WHERE service = 'mailchimp'"),
        0
    );
    scene.does_effects();
    assert_eq!(scene.mailchimp.list(MINE).len(), 1);
    assert_eq!(studio.count("SELECT count(*) AS n FROM erasure_errands"), 0);
}

#[test]
fn whoever_comes_back_before_the_errand_ran_stays_at_mailchimp() {
    let scene = Scene::ready();
    let studio = &scene.desk.classes.office.studio;
    scene.erased();
    let waiting =
        || studio.count("SELECT count(*) AS n FROM erasure_errands WHERE service = 'mailchimp'");
    studio.script(
        "UPDATE connections SET state = 'needs_sign_in'
         WHERE connection_id = 'con_00000000010000000000000000'",
    );
    scene.does_effects();
    assert_eq!(waiting(), 1);
    studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
           is_primary) VALUES ('cnt_00000000970000000000000000',
           'per_00000000060000000000000000', 'email', 'eve@example.com', 0, 1);",
    );
    studio.script(
        "UPDATE connections SET state = 'working'
         WHERE connection_id = 'con_00000000010000000000000000'",
    );
    scene.clock.pass(SignedDuration::from_hours(24));
    scene.forgets();
    scene.does_effects();
    assert_eq!(waiting(), 0);
    assert_eq!(scene.mailchimp.list(MINE).len(), 1);
}

fn unsettled(office: &Office, person: u8) -> Vec<Unsettled> {
    let asked = format!("person_id={}", id::<Person>(person));
    let look: openmind_contract::erasing::ErasureLook =
        read(office.ask::<LookAtErasure>(ANA, pairs(&asked)));
    look.unsettled
}

fn stopped(desk: &Desk, what: Unsettled, add: String, undo: &'static str) {
    let sql: &'static str = Box::leak(add.into_boxed_str());
    desk.classes.office.studio.script(sql);
    assert!(
        unsettled(&desk.classes.office, EVE).contains(&what),
        "{what:?}"
    );
    let erase = ErasePerson {
        person_id: id(EVE),
        typed_name: "Eve Hill".into(),
    };
    assert_eq!(code(desk.act(ANA, &erase)), Some(ProblemCode::NotSettled));
    assert_eq!(
        desk.classes
            .office
            .studio
            .count("SELECT count(*) AS n FROM erasures"),
        0
    );
    desk.classes.office.studio.script(undo);
}

fn option_insert(desk: &Desk) -> String {
    let service = desk.classes.service.as_str();
    format!(
        "INSERT INTO appointment_options (appointment_option_id, service_id, product_id, copy_json,
           minutes, people_max, place, before_minutes, after_minutes, way, pay, deposit_kept,
           uses, position) VALUES ('opt_00000000950000000000000000', '{service}',
           'prd_00000000010000000000000000', '{{}}', 60, 1, 'studio', 0, 0, 'staff_only',
           'at_booking', 'never', 1, 1);"
    )
}

fn stops_with_work(desk: &Desk) {
    stopped(
        desk,
        Unsettled::WorksHere,
        "INSERT INTO role_grants (role_grant_id, person_id, role, studio_id, granted_at)
         VALUES ('rol_00000000950000000000000000', 'per_00000000050000000000000000',
           'instructor', 'stu_00000000010000000000000000', 0);"
            .to_owned(),
        "DELETE FROM role_grants WHERE role_grant_id = 'rol_00000000950000000000000000'",
    );
    stopped(
        desk,
        Unsettled::Membership,
        "INSERT INTO memberships (membership_id, person_id, payer_id, product_id, merchant_id,
           studio_id, state, terms_json, anchor_day, started_on, next_bill_on, created_at,
           version) VALUES ('mbr_00000000950000000000000000',
           'per_00000000050000000000000000', 'per_00000000050000000000000000',
           'prd_00000000010000000000000000', 'mer_00000000010000000000000000',
           'stu_00000000010000000000000000', 'active', '{}', 1, '2027-01-01', '2027-02-01', 0, 1);"
            .to_owned(),
        "DELETE FROM memberships WHERE membership_id = 'mbr_00000000950000000000000000'",
    );
}

fn stops_with_places(desk: &Desk, class: &Id<Session>) {
    stopped(
        desk,
        Unsettled::Coming,
        format!(
            "INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode, state,
               source, created_at, version) VALUES ('bkg_00000000950000000000000000', '{class}',
               'per_00000000050000000000000000', 'in_person', 'booked', 'staff', 0, 1);"
        ),
        "DELETE FROM bookings WHERE booking_id = 'bkg_00000000950000000000000000'",
    );
    stopped(
        desk,
        Unsettled::StandingTime,
        format!(
            "{} INSERT INTO standing_appointments (standing_id, appointment_option_id,
               person_id, instructor_id, studio_id, weekday, every_weeks, local_time, from_on,
               made_until_on, version) VALUES ('std_00000000950000000000000000',
               'opt_00000000950000000000000000', 'per_00000000050000000000000000',
               'per_00000000020000000000000000', 'stu_00000000010000000000000000', 0, 1,
               '10:00', '2027-01-04', '2027-01-04', 1);",
            option_insert(desk)
        ),
        "DELETE FROM standing_appointments WHERE standing_id = 'std_00000000950000000000000000';
         DELETE FROM appointment_options WHERE appointment_option_id = 'opt_00000000950000000000000000'",
    );
    stopped(
        desk,
        Unsettled::Request,
        format!(
            "{} INSERT INTO appointment_requests (request_id, appointment_option_id,
               person_id, studio_id, times_json, message, state, note, created_at, expires_at,
               version) VALUES ('req_00000000950000000000000000',
               'opt_00000000950000000000000000', 'per_00000000050000000000000000',
               'stu_00000000010000000000000000', '[]', 'Please', 'new', '', 0, 9999999999999, 1);",
            option_insert(desk)
        ),
        "DELETE FROM appointment_requests WHERE request_id = 'req_00000000950000000000000000';
         DELETE FROM appointment_options WHERE appointment_option_id = 'opt_00000000950000000000000000'",
    );
}

/// The bank took a payment back, and nobody has settled it yet.
fn stops_with_dispute(desk: &Desk) {
    stopped(
        desk,
        Unsettled::Unpaid,
        "INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, channel, state,
           currency, subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents,
           created_at, version) VALUES ('ord_00000000960000000000000000', 6,
           'mer_00000000010000000000000000', 'stu_00000000010000000000000000',
           'per_00000000050000000000000000', 'web', 'paid', 'USD', 100, 0, 0, 0, 100, 0, 1);
         INSERT INTO payments (payment_id, order_id, merchant_id, tender, amount_cents,
           platform_fee_base_cents, state, provider_ref, attempt, idempotency_key, created_at)
         VALUES ('pay_00000000960000000000000000', 'ord_00000000960000000000000000',
           'mer_00000000010000000000000000', 'card', 100, 100, 'succeeded', 'pi_96', 1, 'k96', 0);
         INSERT INTO balance_lines (merchant_id, provider_ref, at, kind, currency, amount_cents,
           processing_fee_cents, platform_fee_cents, books_cents, elsewhere_cents, payment_id)
         VALUES ('mer_00000000010000000000000000', 'txn_96', 0, 'dispute', 'USD', -100, 0, 0,
           -100, 0, 'pay_00000000960000000000000000');"
            .to_owned(),
        "DELETE FROM balance_lines WHERE provider_ref = 'txn_96';
         DELETE FROM payments WHERE payment_id = 'pay_00000000960000000000000000';
         DELETE FROM orders WHERE order_id = 'ord_00000000960000000000000000'",
    );
}

fn stops_with_money(desk: &Desk) {
    stopped(
        desk,
        Unsettled::Unpaid,
        "INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, channel, state,
           currency, subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents,
           created_at, version) VALUES ('ord_00000000950000000000000000', 5,
           'mer_00000000010000000000000000', 'stu_00000000010000000000000000',
           'per_00000000050000000000000000', 'web', 'open', 'USD', 100, 0, 0, 0, 100, 0, 1);"
            .to_owned(),
        "DELETE FROM orders WHERE order_id = 'ord_00000000950000000000000000'",
    );
    stopped(
        desk,
        Unsettled::PaymentUnderWay,
        "INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane,
           state, run_after, give_up_at, created_at) VALUES
           ('eff_00000000950000000000000000', 'ReadCards', '{}', 'background',
           'cards:9:5', 'safe',
           'cards:mer_00000000010000000000000000:per_00000000050000000000000000', 'waiting',
           0, 9999999999999, 0);"
            .to_owned(),
        "DELETE FROM effects WHERE effect_id = 'eff_00000000950000000000000000'",
    );
    stopped(
        desk,
        Unsettled::Pass,
        "INSERT INTO entitlements (entitlement_id, person_id, product_id, merchant_id, source,
           value_cents, state, created_at) VALUES ('pas_00000000950000000000000000',
           'per_00000000050000000000000000', 'prd_00000000010000000000000000',
           'mer_00000000010000000000000000', 'courtesy', 0, 'paused', 0);"
            .to_owned(),
        "DELETE FROM entitlements WHERE entitlement_id = 'pas_00000000950000000000000000'",
    );
    stopped(
        desk,
        Unsettled::Credit,
        "INSERT INTO credit_moves (move_id, merchant_id, person_id, amount_cents, reason, at)
         VALUES ('crd_00000000950000000000000000', 'mer_00000000010000000000000000',
           'per_00000000050000000000000000', 500, 'given', 0);"
            .to_owned(),
        "DELETE FROM credit_moves WHERE move_id = 'crd_00000000950000000000000000'",
    );
}

fn stops_with_guardian_and_import(desk: &Desk) {
    stopped(
        desk,
        Unsettled::OnlyGuardian,
        "INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay) VALUES ('per_00000000050000000000000000',
           'per_00000000070000000000000000', 1, 0);"
            .to_owned(),
        "DELETE FROM guardianships WHERE guardian_id = 'per_00000000050000000000000000'",
    );
    stopped(
        desk,
        Unsettled::Import,
        "INSERT INTO imports (import_id, merchant_id, studio_id, source, future_uses, state,
           round, step_json, started_by, started_at) VALUES
           ('imp_00000000950000000000000000', 'mer_00000000010000000000000000',
           'stu_00000000010000000000000000', 'mindbody', 'already_taken', 'open', 1, '{}',
           'per_00000000020000000000000000', 0);"
            .to_owned(),
        "DELETE FROM imports WHERE import_id = 'imp_00000000950000000000000000'",
    );
}

#[test]
fn each_unsettled_stops_it_and_changes_nothing() {
    let desk = Desk::open();
    let class = desk.class("2027-01-08", 3);
    stops_with_work(&desk);
    stops_with_places(&desk, &class);
    stops_with_money(&desk);
    stops_with_dispute(&desk);
    stops_with_guardian_and_import(&desk);
}

#[test]
fn a_wrong_name_is_refused_also_with_only_the_given_name() {
    let office = Office::open();
    for (typed, wrong_with) in [
        ("Cy", FieldCode::WrongForm),
        ("Fox", FieldCode::WrongForm),
        ("C Y Fox", FieldCode::WrongForm),
        ("", FieldCode::Missing),
    ] {
        let erase = ErasePerson {
            person_id: id(CY),
            typed_name: typed.into(),
        };
        let refused = office.act(ANA, &erase);
        assert_eq!(wrong(refused), [("typed_name".to_owned(), wrong_with)]);
    }
    let erase = ErasePerson {
        person_id: id(CY),
        typed_name: "  cy   FOX ".into(),
    };
    assert!(office.act(ANA, &erase).is_ok());
    assert_eq!(
        office.studio.count(
            "SELECT count(*) AS n FROM people WHERE person_id =
               'per_00000000030000000000000000' AND state = 'erased'"
        ),
        1
    );
}

fn owner_with(office: &Office, strength: Strength) -> Actor {
    let roles = match office.person(ANA) {
        Actor::Person { roles, .. } => roles,
        Actor::Visitor | Actor::Job(_) | Actor::OnSite { .. } | Actor::Agent { .. } => Vec::new(),
    };
    Actor::Person {
        id: id(ANA),
        roles,
        held_back: Vec::new(),
        strength,
    }
}

fn staff_may_not(office: &Office) {
    for (person, role) in [(BO, Role::Manager), (CY, Role::FrontDesk)] {
        assert!(office.give(ANA, person, role, Some(1)).is_ok());
    }
    let erase = ErasePerson {
        person_id: id(CY),
        typed_name: "Cy Fox".into(),
    };
    assert_eq!(code(office.act(BO, &erase)), Some(ProblemCode::NotAllowed));
    assert_eq!(code(office.act(CY, &erase)), Some(ProblemCode::NotAllowed));
    let fresh = owner_with(office, Strength::Fresh);
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(&fresh)
    };
    let sent = Sent {
        input: Input::Json(&serde_json::to_string(&erase).unwrap()),
        idempotency_key: Some("key-erasing-1-long"),
    };
    let refused = crate::run::execute::<ErasePerson>(&office.studio.store, &ask, sent);
    assert_eq!(code(refused), Some(ProblemCode::NeedsStrongSignIn));
    let asked = format!("person_id={}", id::<Person>(CY));
    let sent = pairs(&asked);
    // Looking changes nothing, so it asks for no second proof.
    assert!(crate::run::answer::<LookAtErasure>(&office.studio.store, &ask, sent).is_ok());
    assert!(crate::run::answer::<ListErasures>(&office.studio.store, &ask, NOTHING).is_ok());
}

fn no_agent_may(office: &Office) {
    let names = [
        "look_at_erasure",
        "erase_person",
        "look_at_my_erasure",
        "erase_me",
        "list_erasures",
    ];
    let company = vec![RoleAt {
        role: HeldRole::Named(Role::Owner),
        at: Scope::Company,
    }];
    let agent = Actor::Agent {
        person: id(ANA),
        roles: company,
        held_back: Vec::new(),
        grant: id(1),
        scopes: ApiScope::ALL.to_vec(),
    };
    let mut seen: usize = 0;
    for action in actions::all() {
        if !names.contains(&action.facts.name) {
            continue;
        }
        seen = seen.saturating_add(1);
        assert!(action.facts.scope.is_none(), "{}", action.facts.name);
        let input = (action.example)();
        let sent = Sent {
            input: Input::Json(&input),
            idempotency_key: Some("key-erasing-agent"),
        };
        let outcome = (action.run)(&office.studio.store, &office.studio.ask(&agent), sent);
        assert_eq!(
            code(outcome),
            Some(ProblemCode::NeedsPerson),
            "{}",
            action.facts.name
        );
    }
    assert_eq!(seen, names.len());
}

#[test]
fn only_an_owner_with_a_second_proof_may_erase_and_no_agent_may() {
    let office = Office::open();
    staff_may_not(&office);
    no_agent_may(&office);
}

#[test]
fn erase_me_ends_the_session_and_the_old_address_knows_them_no_longer() {
    let office = Office::open();
    office.studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
           is_primary) VALUES ('cnt_00000000930000000000000000',
           'per_00000000030000000000000000', 'email', 'cy@example.com', 1, 1);
         INSERT INTO auth_sessions (auth_session_id, person_id, token_hash, client, strength,
           created_at, last_seen_at, expires_at) VALUES
           ('aus_00000000930000000000000000', 'per_00000000030000000000000000',
           'token-hash-3', 'web', 'password', 0, 0, 9999999999999);",
    );
    let erase = EraseMe {
        typed_name: "Cy Fox".into(),
    };
    let outcome = office.act(CY, &erase);
    let answer = outcome.unwrap();
    assert_eq!(answer.session, SessionChange::End);
    assert_eq!(
        office.studio.count(
            "SELECT count(*) AS n FROM auth_sessions WHERE person_id =
               'per_00000000030000000000000000'"
        ),
        0
    );
    let email: Email = "cy@example.com".parse().unwrap();
    let mut found = (None, true);
    office
        .studio
        .store
        .look(&mut |repos| {
            found = (
                repos.people().who_signs_in(&email)?,
                repos.people().is_active(&id::<Person>(CY))?,
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(found, (None, false));
}

#[test]
fn a_family_stays_whole_and_a_shared_address_stays_theirs() {
    let desk = Desk::open();
    let studio = &desk.classes.office.studio;
    studio.script(
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
           is_primary) VALUES
           ('cnt_00000000950000000000000000', 'per_00000000050000000000000000', 'email',
            'hill@example.com', 0, 1),
           ('cnt_00000000960000000000000000', 'per_00000000060000000000000000', 'email',
            'hill@example.com', 0, 1),
           ('cnt_00000000970000000000000000', 'per_00000000070000000000000000', 'phone',
            '+12025550177', 0, 1);
         INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay) VALUES
           ('per_00000000050000000000000000', 'per_00000000070000000000000000', 1, 0),
           ('per_00000000060000000000000000', 'per_00000000070000000000000000', 1, 0);
         INSERT INTO notes (note_id, person_id, studio_id, audience, sensitive, body, author_id,
           created_at, kind, pinned, version) VALUES ('nte_00000000970000000000000000',
           'per_00000000070000000000000000', 'stu_00000000010000000000000000', 'all_staff', 0,
           'Gus comes with Eve or Flo', 'per_00000000010000000000000000', 0, 'note', 0, 1);
         INSERT INTO connections (connection_id, service, studio_id, merchant_id, via, state,
           switches_json, created_at) VALUES ('con_00000000020000000000000000', 'mailchimp',
           'stu_00000000010000000000000000', 'mer_00000000010000000000000000', 'key', 'working',
           '{}', 0);
         INSERT INTO audience_links (connection_id, address, state, people_json, content_hash)
           VALUES ('con_00000000020000000000000000', 'hill@example.com', 'on', '[]', '');",
    );
    let erase = ErasePerson {
        person_id: id(EVE),
        typed_name: "Eve Hill".into(),
    };
    assert!(desk.act(ANA, &erase).is_ok());
    assert_eq!(
        (
            studio.count(
                "SELECT count(*) AS n FROM people WHERE person_id =
                   'per_00000000070000000000000000' AND state = 'active'"
            ),
            studio.count(
                "SELECT count(*) AS n FROM guardianships WHERE guardian_id =
                   'per_00000000050000000000000000'"
            ),
            studio.count(
                "SELECT count(*) AS n FROM guardianships WHERE guardian_id =
                   'per_00000000060000000000000000'"
            ),
            studio.count(
                "SELECT count(*) AS n FROM notes WHERE person_id =
                   'per_00000000070000000000000000'"
            ),
        ),
        (1, 0, 1, 1)
    );
    assert_eq!(
        (
            studio
                .count("SELECT count(*) AS n FROM contact_points WHERE value = 'hill@example.com'"),
            studio.count("SELECT count(*) AS n FROM audience_links"),
            studio.count("SELECT count(*) AS n FROM erasure_errands WHERE service = 'mailchimp'"),
        ),
        (1, 1, 0)
    );
}

#[test]
fn mentions_show_tasks_and_notes_to_staff_alone() {
    let office = Office::open();
    office.studio.script(
        "INSERT INTO tasks (task_id, studio_id, title, notes, state, place, priority, review,
           created_at, version) VALUES ('tsk_00000000950000000000000000',
           'stu_00000000010000000000000000', 'Call Cy Fox', '', 'backlog', 1, 'low',
           'not_needed', 0, 1);
         INSERT INTO notes (note_id, person_id, studio_id, audience, sensitive, body, author_id,
           created_at, kind, pinned, version) VALUES ('nte_00000000960000000000000000',
           'per_00000000020000000000000000', 'stu_00000000010000000000000000', 'all_staff', 0,
           'Remember Cy Fox', 'per_00000000010000000000000000', 0, 'note', 0, 1);",
    );
    let asked = format!("person_id={}", id::<Person>(CY));
    let look: openmind_contract::erasing::ErasureLook =
        read(office.ask::<LookAtErasure>(ANA, pairs(&asked)));
    assert_eq!(look.unsettled, []);
    let found: Vec<_> = look
        .mentions
        .iter()
        .map(|one| (one.r#in, one.about.clone()))
        .collect();
    let expected = vec![
        (MentionIn::Note, "Bo Eng".to_owned()),
        (MentionIn::Task, "Call Cy Fox".to_owned()),
    ];
    assert_eq!(found, expected);
    let mine: openmind_contract::erasing::MyErasureLook = read(office.look::<LookAtMyErasure>(CY));
    assert_eq!(mine.unsettled, []);
    assert_eq!(
        code(office.ask::<LookAtErasure>(CY, pairs(&asked))),
        Some(ProblemCode::NotAllowed)
    );
}

#[test]
fn receipts_older_than_thirty_days_go_and_younger_ones_stay() {
    let office = Office::open();
    let now = office.now.as_millisecond();
    let day = 24_i64
        .saturating_mul(60)
        .saturating_mul(60)
        .saturating_mul(1000);
    let old = now.saturating_sub(31_i64.saturating_mul(day));
    let young = now.saturating_sub(29_i64.saturating_mul(day));
    for (key, at) in [("old-key", old), ("young-key", young)] {
        let put: Result<_, DbFault> = office.studio.store.0.transact(|tx| {
            tx.run(
                "INSERT INTO command_receipts (actor_key, idempotency_key, command, request_hash,
                   answer_json, at) VALUES ('an-actor', ?, 'some_command', 'rh', '{}', ?)",
                &[key.into(), at.into()],
            )
        });
        put.unwrap();
    }
    office
        .studio
        .script("INSERT OR REPLACE INTO jobs (job, next_at) VALUES ('forget_arrivals', 0);");
    office.run_jobs();
    assert_eq!(
        (
            office.studio.count(
                "SELECT count(*) AS n FROM command_receipts WHERE idempotency_key = 'old-key'"
            ),
            office.studio.count(
                "SELECT count(*) AS n FROM command_receipts WHERE idempotency_key = 'young-key'"
            ),
        ),
        (0, 1)
    );
}

/// The first night after a long time has many of them, and all at once would hold up everyone.
#[test]
fn many_old_receipts_go_in_several_short_runs() {
    let office = Office::open();
    office.studio.script(
        "WITH RECURSIVE c(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM c WHERE n < 2500)
         INSERT INTO command_receipts SELECT 'an-actor', 'old-' || n, 'some_command', 'rh', '{}', n
           FROM c;
         INSERT OR REPLACE INTO jobs (job, next_at) VALUES ('forget_arrivals', 0);",
    );
    let left = "SELECT count(*) AS n FROM command_receipts WHERE at <= 2500";
    office.run_jobs();
    assert_eq!(office.studio.count(left), 1_700);
    let now = office.now.as_millisecond();
    let next = "SELECT next_at AS n FROM jobs WHERE job = 'forget_arrivals'";
    assert_eq!(office.studio.count(next), now.saturating_add(5_000));
    for more in [900, 100, 0] {
        office
            .studio
            .script("UPDATE jobs SET next_at = 0 WHERE job = 'forget_arrivals'");
        office.run_jobs();
        assert_eq!(office.studio.count(left), more);
    }
}

#[test]
fn marks_know_the_given_names_of_joined_records() {
    let desk = Desk::open();
    let studio = &desk.classes.office.studio;
    studio.script(
        "UPDATE people SET given_name = 'Eve', family_name = 'Marsh'
         WHERE person_id = 'per_00000000050000000000000000';
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
           is_primary) VALUES ('cnt_00000000950000000000000000',
           'per_00000000050000000000000000', 'email', 'eve@example.com', 0, 1);
         INSERT INTO people (person_id, given_name, family_name, state, merged_into,
           created_at, updated_at) VALUES ('per_00000000080000000000000000', 'Evie', 'Marsh',
           'merged', 'per_00000000050000000000000000', 0, 0);",
    );
    let erase = ErasePerson {
        person_id: id(EVE),
        typed_name: "Eve Marsh".into(),
    };
    assert!(desk.act(ANA, &erase).is_ok());
    let marks = marks_of(studio, EVE);
    let root = &studio.secrets.root;
    assert!(marks.contains(&address_mark(root, "eve@example.com", "Evie").unwrap()));
    assert!(marks.contains(&address_mark(root, "eve@example.com", "Eve").unwrap()));
}

#[test]
fn a_used_up_pass_does_not_stand_in_the_way() {
    let desk = Desk::open();
    let office = &desk.classes.office;
    office.studio.script(
        "INSERT INTO entitlements (entitlement_id, person_id, product_id, merchant_id, source,
           uses_granted, value_cents, state, created_at) VALUES
           ('pas_00000000950000000000000000', 'per_00000000050000000000000000',
            'prd_00000000010000000000000000', 'mer_00000000010000000000000000',
            'courtesy', 1, 0, 'active', 0),
           ('pas_00000000960000000000000000', 'per_00000000050000000000000000',
            'prd_00000000010000000000000000', 'mer_00000000010000000000000000',
            'courtesy', 1, 0, 'paused', 0);
         INSERT INTO entitlement_uses (use_id, entitlement_id, uses, reason, value_cents, at)
         VALUES
           ('use_00000000950000000000000000', 'pas_00000000950000000000000000', 1,
            'booking', 0, 0),
           ('use_00000000960000000000000000', 'pas_00000000960000000000000000', 1,
            'booking', 0, 0);",
    );
    assert!(!unsettled(office, EVE).contains(&Unsettled::Pass));
    office.studio.script(
        "UPDATE entitlements SET uses_granted = 2
         WHERE entitlement_id = 'pas_00000000950000000000000000';",
    );
    assert!(unsettled(office, EVE).contains(&Unsettled::Pass));
}

fn extra_texts(studio: &Studio, count: u8) {
    let rows: Vec<String> = (20..20_u8.saturating_add(count))
        .map(|number| {
            format!(
                "INSERT INTO texts (effect_id, person_id, merchant_id, kind, month, parts, state,
                   outside_id, at) VALUES ('{}', 'per_00000000050000000000000000',
                   'mer_00000000010000000000000000', 'welcome', '2027-01', 1, 'sent', 'SM{number}', 0);",
                id::<EffectRow>(number)
            )
        })
        .collect();
    script(studio, rows.join(" "));
}

#[test]
fn other_services_go_while_twilio_waits_for_a_new_sign_in() {
    let scene = Scene::ready();
    let studio = &scene.desk.classes.office.studio;
    extra_texts(studio, 11);
    studio.script("UPDATE connections SET state = 'needs_sign_in' WHERE service = 'twilio';");
    scene.erased();
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM erasure_errands WHERE service = 'twilio'"),
        12
    );
    scene.does_effects();
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM erasure_errands WHERE service <> 'twilio'"),
        0
    );
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM erasure_errands WHERE service = 'twilio'"),
        12
    );
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM erasure_errands WHERE tried_at IS NOT NULL"),
        1
    );
    assert!(scene.phones.0.deleted.borrow().is_empty());
    assert_eq!(scene.mailchimp.list(MINE), []);
}

#[test]
fn a_text_that_twilio_refuses_does_not_hold_up_the_others() {
    let scene = Scene::ready();
    let studio = &scene.desk.classes.office.studio;
    extra_texts(studio, 15);
    scene.erased();
    {
        let mut outcomes = scene.phones.0.remove_outcomes.borrow_mut();
        outcomes.push_back(Written::Not(text_fault(FaultKind::Refused, None)));
        for _ in 0..15 {
            outcomes.push_back(Written::Done(()));
        }
        outcomes.push_back(Written::Not(text_fault(FaultKind::Refused, None)));
    }
    scene.does_effects();
    assert_eq!(scene.phones.0.deleted.borrow().len(), 9);
    scene.clock.pass(SignedDuration::from_hours(24));
    scene.forgets();
    scene.does_effects();
    assert_eq!(scene.phones.0.deleted.borrow().len(), 15);
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM erasure_errands WHERE service = 'twilio'"),
        1
    );
}

#[test]
fn a_member_without_a_link_of_ours_is_erased_at_mailchimp() {
    let scene = Scene::ready();
    let studio = &scene.desk.classes.office.studio;
    studio.script("DELETE FROM audience_links;");
    scene.erased();
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM erasure_errands WHERE service = 'mailchimp'"),
        1
    );
    scene.does_effects();
    assert_eq!(scene.mailchimp.list(MINE), []);
    assert_eq!(studio.count("SELECT count(*) AS n FROM erasure_errands"), 0);
}

#[test]
fn a_mailchimp_link_for_an_erased_person_becomes_an_errand() {
    let scene = Scene::ready();
    let studio = &scene.desk.classes.office.studio;
    scene.erased();
    studio.script(
        "DELETE FROM erasure_errands;
         INSERT INTO audience_links (connection_id, address, state, people_json, content_hash)
         VALUES ('con_00000000010000000000000000', 'eve@example.com', 'on', '[]', '');",
    );
    let connection = id::<Connection>(1);
    let now = scene.clock.now();
    let root = &studio.secrets.root;
    let mut handled = None;
    let done: Result<(), DbFault> = studio.store.change(&mut |repos| {
        handled = Some(crate::erasing::forget_member(
            repos,
            root,
            (&connection, now, "eve@example.com"),
        )?);
        Ok(Ending::Keep)
    });
    done.unwrap();
    assert_eq!(handled, Some(true));
    assert_eq!(studio.count("SELECT count(*) AS n FROM audience_links"), 0);
    assert_eq!(
        studio.count(
            "SELECT count(*) AS n FROM erasure_errands WHERE service = 'mailchimp'
               AND place = 'con_00000000010000000000000000'
               AND reference = 'eve@example.com'"
        ),
        1
    );
}
