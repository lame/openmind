//! A move against a restore after an accident, a stopped copy, and what a move keeps.

use openmind_core::backup::{Line, Manifest};
use openmind_core::id::{Backup, EffectRow, Id};
use openmind_core::moving::{NewSide, NewState};
use openmind_ports::backups::{Copier, How, MovedHere, Replacement, Replacer};
use openmind_ports::database::{Database, DbFault, Sql, SqlValue};
use openmind_ports::effects::Lanes;
use openmind_ports::repos::moves::{KeptNo, NoKind};
use openmind_ports::repos::{Ending, Store};
use openmind_testkit::sqlite::Sqlite;

use crate::migrations::{self, ALL};
use crate::repos::SqlStore;

const NOW: &str = "2027-01-05T14:00:00Z";
const OLD: &str = "https://old.example.com";
const NEW: &str = "https://new.example.com";

fn now() -> jiff::Timestamp {
    NOW.parse().unwrap()
}

fn migrated() -> SqlStore<Sqlite> {
    let database = Sqlite::new().unwrap();
    migrations::migrate(&database, ALL, now()).unwrap();
    SqlStore(database)
}

const COMPANY: &str = "INSERT INTO company
  (one, company_id, name, default_locale, brand_json, policy_json, version, created_at)
  VALUES (1, 'com_00000000010000000000000000', 'Harbour Yoga', 'en', '{}', '{}', 1, 0);
 INSERT INTO merchants (merchant_id, name, currency, time_zone, tax_mode, state, live_from_at,
  created_at)
  VALUES ('mer_00000000010000000000000000', 'Harbour Yoga', 'USD', 'UTC', 'none', 'live', 0, 0);
 INSERT INTO studios (studio_id, style, merchant_id, slug, name, time_zone, locale,
  policy_json, state, created_at, version)
  VALUES ('stu_00000000010000000000000000', 'both', 'mer_00000000010000000000000000',
  'harbour-yoga', 'Harbour Yoga', 'UTC', 'en', '{}', 'open', 0, 1);
 INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
  VALUES ('per_00000000010000000000000000', 'Ana', 'Diaz', 'active', 0, 0),
   ('per_00000000020000000000000000', 'Bo', 'Eng', 'active', 0, 0);
 INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
  VALUES ('rol_00000000010000000000000000', 'per_00000000010000000000000000', 'owner', 0);
 INSERT INTO products VALUES ('prd_00000000010000000000000000', 'mer_00000000010000000000000000',
  'membership', '{}', '{}', 'none', NULL, NULL, 1, 1, NULL);
 INSERT INTO memberships (membership_id, person_id, payer_id, product_id, merchant_id, studio_id,
  state, terms_json, anchor_day, started_on, next_bill_on, created_at, version)
  VALUES ('mem_00000000010000000000000000', 'per_00000000020000000000000000',
  'per_00000000020000000000000000', 'prd_00000000010000000000000000',
  'mer_00000000010000000000000000', 'stu_00000000010000000000000000', 'active', '{}', 4,
  '2026-12-04', '2027-01-04', 0, 1);
 INSERT INTO auth_sessions (auth_session_id, person_id, token_hash, client, strength, created_at,
  last_seen_at, expires_at)
  VALUES ('aus_00000000010000000000000000', 'per_00000000010000000000000000', 'hash', 'web',
  'password', 0, 0, 4102444800000);
 INSERT INTO campaigns (campaign_id, studio_id, name, audience_json, letters_json, state, send_at,
  origin, author_id, approved_by, created_at, version)
  VALUES ('cmp_00000000010000000000000000', 'stu_00000000010000000000000000', 'Spring',
  '{}', '{}', 'scheduled', 4102444800000, 'https://old.example.com',
  'per_00000000010000000000000000', 'per_00000000010000000000000000', 0, 1);
 INSERT INTO auto_emails (studio_id, occasion, is_on, number, letters_json, origin, approved_by,
  version)
  VALUES ('stu_00000000010000000000000000', 'birthday', 1, 1, '{}', 'https://old.example.com',
  'per_00000000010000000000000000', 1);
 INSERT INTO webhook_targets (webhook_target_id, url, kinds_json, secret_number, sent_seq,
  created_by)
  VALUES ('whk_00000000010000000000000000', 'https://example.com/news', '[]', 1, 0,
  'per_00000000010000000000000000');
 INSERT INTO events (seq, kind, subject_kind, subject_id, actor_kind, event_json, at)
  VALUES (5, 'CompanyFounded', 'company', 'com_00000000010000000000000000', 'person', '{}', 0);
 INSERT INTO variables (name, place, value_sealed, changed_by, changed_at)
  VALUES ('EMAIL_FROM', 'live', 'old-sealed', 'per_00000000010000000000000000', 0);
 INSERT INTO test_key VALUES (1, 'old-key', 0);
 INSERT INTO backups (backup_id, schema_version, state, size_bytes, manifest_json, started_at)
  VALUES ('bak_00000000090000000000000000', 79, 'checked', 1, '{}', 0);
 INSERT INTO jobs (job, next_at) VALUES ('back_up', 0), ('make_sessions', 0);
 INSERT INTO jobs (job, next_at, running_until, faults_in_a_row)
  VALUES ('try_backup', 50, 50, 1);
 INSERT INTO moves (only_one, side, state, facts_json, changed_at)
  VALUES (1, 'old', 'stopped', '{}', 0);";

const EFFECTS: &str = "INSERT INTO effects (effect_id, kind, effect_json, class, once_key,
  repeat, lane, state, run_after, give_up_at, created_at)
  VALUES
  ('eff_00000000010000000000000000', 'SendReceipt',
   '{\"kind\":\"SendReceipt\",\"about\":{\"order\":\"ord_00000000010000000000000000\",\"refund\":null}}',
   'background', 'receipt:1', 'safe', 'receipt', 'waiting', 0, 4102444800000, 0),
  ('eff_00000000020000000000000000', 'FollowPayment',
   '{\"kind\":\"FollowPayment\",\"about\":{\"payment\":\"pay_00000000010000000000000000\",\"asked\":null}}',
   'background', 'payment:1', 'safe', 'payment', 'uncertain', 0, 4102444800000, 0),
  ('eff_00000000030000000000000000', 'SetUpCardAccount',
   '{\"kind\":\"SetUpCardAccount\",\"about\":{\"connection\":\"con_00000000010000000000000000\",\"address\":\"https://old.example.com/hooks/con_00000000010000000000000000\"}}',
   'background', 'cards:1', 'safe', 'cards', 'waiting', 0, 4102444800000, 0),
  ('eff_00000000050000000000000000', 'RemindOfCard',
   '{\"kind\":\"RemindOfCard\",\"about\":{\"person\":\"per_00000000020000000000000000\",\"merchant\":\"mer_00000000010000000000000000\",\"page\":\"https://old.example.com/pay/card/stu_00000000010000000000000000\"}}',
   'background', 'cards:2', 'safe', 'cards-remind', 'waiting', 0, 4102444800000, 0);";

fn old_scene() -> SqlStore<Sqlite> {
    let store = migrated();
    store.0.transact(|tx| tx.script(COMPANY)).unwrap();
    store.0.transact(|tx| tx.script(EFFECTS)).unwrap();
    store
}

fn copy_lines(store: &SqlStore<Sqlite>) -> Vec<(bool, String)> {
    let mut lines = Vec::new();
    store
        .copy_out(&mut |line| {
            lines.push(match line {
                Line::Table(name) => (true, name.to_owned()),
                Line::Row(row) => (false, row.to_owned()),
            });
            Ok(())
        })
        .unwrap();
    lines
}

fn manifest() -> Manifest {
    Manifest {
        backup_id: Id::<Backup>::example(1),
        schema_version: u32::try_from(ALL.len()).unwrap(),
        parts: 1,
        tables: Vec::new(),
    }
}

fn feed_lines(
    lines: &[(bool, String)],
    each: &mut dyn FnMut(Line<'_>) -> Result<(), DbFault>,
) -> Result<(), DbFault> {
    for (is_table, text) in lines {
        if *is_table {
            each(Line::Table(text))?;
        } else {
            each(Line::Row(text))?;
        }
    }
    Ok(())
}

fn replace_at(
    store: &SqlStore<Sqlite>,
    lines: &[(bool, String)],
    how: How,
    at: jiff::Timestamp,
) -> Result<(), DbFault> {
    store
        .replace(
            &manifest(),
            100,
            at,
            Replacement {
                how,
                feed: &mut |each| feed_lines(lines, each),
            },
        )
        .map(|_| ())
}

fn replace_with(
    store: &SqlStore<Sqlite>,
    lines: &[(bool, String)],
    how: How,
) -> Result<(), DbFault> {
    replace_at(store, lines, how, now())
}

fn restore_after(
    lines: &[(bool, String)],
) -> (SqlStore<Sqlite>, openmind_ports::backups::Replaced) {
    let store = migrated();
    let done = store
        .replace(
            &manifest(),
            100,
            now(),
            Replacement {
                how: How::AfterAccident,
                feed: &mut |each| feed_lines(lines, each),
            },
        )
        .unwrap();
    (store, done)
}

fn restore_moved(lines: &[(bool, String)]) -> SqlStore<Sqlite> {
    let store = migrated();
    with_new_side(&store, NewState::Ready);
    replace_with(&store, lines, moved_here()).unwrap();
    store
}

fn moved_here() -> How {
    let side = NewSide::begin(
        OLD.to_owned(),
        NEW.to_owned(),
        "sealed-claim".to_owned(),
        now(),
    );
    How::Move(Box::new(MovedHere {
        old_address: OLD.to_owned(),
        email_from: Some("new-sealed".to_owned()),
        new_side: side,
    }))
}

fn id_maker(first: u8) -> impl FnMut() -> Result<Id<EffectRow>, DbFault> {
    let mut number = first;
    move || {
        let id = Id::example(number);
        number = number.saturating_add(1);
        Ok(id)
    }
}

fn with_new_side(store: &SqlStore<Sqlite>, state: NewState) {
    store
        .0
        .transact(|tx| {
            tx.run(
                "INSERT INTO moves (only_one, side, state, facts_json, changed_at)
                 VALUES (1, 'new', ?, '{}', 0)
                 ON CONFLICT (only_one) DO UPDATE SET side = 'new', state = excluded.state,
                   facts_json = '{}'",
                &[word_of(state)],
            )
        })
        .unwrap();
}

fn word_of(state: NewState) -> SqlValue {
    let quoted = serde_json::to_string(&state).unwrap();
    SqlValue::Text(quoted.trim_matches('"').to_owned())
}

fn text(store: &SqlStore<Sqlite>, sql: &'static str) -> Option<String> {
    store
        .0
        .look(|tx| {
            let found = tx.rows(sql, &[], |row| row.maybe_text("v"))?;
            Ok::<Option<String>, DbFault>(found.into_iter().next().flatten())
        })
        .unwrap()
}

fn int(store: &SqlStore<Sqlite>, sql: &'static str) -> i64 {
    store
        .0
        .look(|tx| {
            let found = tx.rows(sql, &[], |row| row.maybe_int("v"))?;
            Ok::<i64, DbFault>(found.into_iter().next().flatten().unwrap_or_default())
        })
        .unwrap()
}

fn compared(
    after: &SqlStore<Sqlite>,
    moved: &SqlStore<Sqlite>,
    sql: &'static str,
    held: Option<&str>,
    going: Option<&str>,
) {
    assert_eq!(text(after, sql).as_deref(), held, "{sql} after an accident");
    assert_eq!(text(moved, sql).as_deref(), going, "{sql} after a move");
}

fn compared_int(
    after: &SqlStore<Sqlite>,
    moved: &SqlStore<Sqlite>,
    sql: &'static str,
    held: i64,
    going: i64,
) {
    assert_eq!(int(after, sql), held, "{sql} after an accident");
    assert_eq!(int(moved, sql), going, "{sql} after a move");
}

#[test]
fn a_move_holds_no_messages_bills_or_servers_that_an_accident_holds() {
    let old = old_scene();
    let lines = copy_lines(&old);
    let (after, done) = restore_after(&lines);
    let moved = restore_moved(&lines);
    assert_eq!(done.memberships_held, 1);
    let waiting =
        "SELECT state AS v FROM effects WHERE effect_id = 'eff_00000000010000000000000000'";
    let uncertain =
        "SELECT state AS v FROM effects WHERE effect_id = 'eff_00000000020000000000000000'";
    compared(
        &after,
        &moved,
        waiting,
        Some("needs_person"),
        Some("waiting"),
    );
    compared(
        &after,
        &moved,
        uncertain,
        Some("needs_person"),
        Some("uncertain"),
    );
    let billing = "SELECT billing_hold AS v FROM memberships";
    compared(&after, &moved, billing, Some("staff"), None);
    let session =
        "SELECT CASE WHEN revoked_at IS NULL THEN 'no' ELSE 'yes' END AS v FROM auth_sessions";
    let target =
        "SELECT CASE WHEN paused_at IS NULL THEN 'no' ELSE 'yes' END AS v FROM webhook_targets";
    compared(&after, &moved, session, Some("yes"), Some("yes"));
    compared(&after, &moved, target, Some("yes"), Some("no"));
}

#[test]
fn a_move_writes_its_own_address_and_leaves_the_rest_in_place() {
    let old = old_scene();
    let lines = copy_lines(&old);
    let (after, _) = restore_after(&lines);
    let moved = restore_moved(&lines);
    let campaign = "SELECT origin AS v FROM campaigns";
    let auto = "SELECT origin AS v FROM auto_emails";
    compared(&after, &moved, campaign, Some(OLD), Some(NEW));
    compared(&after, &moved, auto, Some(OLD), Some(NEW));
    let card = "SELECT json_extract(effect_json, '$.about.address') AS v FROM effects
                WHERE effect_id = 'eff_00000000030000000000000000'";
    compared(
        &after,
        &moved,
        card,
        Some("https://old.example.com/hooks/con_00000000010000000000000000"),
        Some("https://new.example.com/hooks/con_00000000010000000000000000"),
    );
    let card_state =
        "SELECT state AS v FROM effects WHERE effect_id = 'eff_00000000030000000000000000'";
    compared(
        &after,
        &moved,
        card_state,
        Some("needs_person"),
        Some("waiting"),
    );
    let remind = "SELECT json_extract(effect_json, '$.about.page') AS v FROM effects
                  WHERE effect_id = 'eff_00000000050000000000000000'";
    compared(
        &after,
        &moved,
        remind,
        Some("https://old.example.com/pay/card/stu_00000000010000000000000000"),
        Some("https://new.example.com/pay/card/stu_00000000010000000000000000"),
    );
}

#[test]
fn a_move_ends_the_old_jobs_and_backups_after_an_accident_holds_them() {
    let old = old_scene();
    let lines = copy_lines(&old);
    let (after, _) = restore_after(&lines);
    let moved = restore_moved(&lines);
    compared_int(&after, &moved, "SELECT count(*) AS v FROM backups", 2, 1);
    compared_int(&after, &moved, "SELECT count(*) AS v FROM test_key", 0, 0);
    let mail = "SELECT value_sealed AS v FROM variables WHERE name = 'EMAIL_FROM'";
    compared(&after, &moved, mail, Some("old-sealed"), Some("new-sealed"));
    compared(
        &after,
        &moved,
        "SELECT side || ':' || state AS v FROM moves",
        None,
        Some("new:arrived"),
    );
    let jobs = "SELECT next_at AS v FROM jobs WHERE job = 'make_sessions'";
    assert_eq!(int(&after, jobs), crate::repos::STANDS_STILL);
    assert_eq!(int(&moved, jobs), 0);
    assert_eq!(
        int(
            &moved,
            "SELECT next_at AS v FROM jobs WHERE job = 'back_up'"
        ),
        0
    );
    let add = "INSERT INTO events (kind, subject_kind, subject_id, actor_kind, event_json, at)
               VALUES ('PersonChanged', 'person', 'per_00000000020000000000000000', 'job', '{}', 0)";
    after.0.transact(|tx| tx.run(add, &[])).unwrap();
    moved.0.transact(|tx| tx.run(add, &[])).unwrap();
    let last = "SELECT max(seq) AS v FROM events";
    compared_int(&after, &moved, last, 1_000_000_006, 6);
    let from = "SELECT from_address AS v FROM
                (SELECT json_extract(facts_json, '$.from') AS from_address FROM moves)";
    assert_eq!(text(&moved, from).as_deref(), Some(OLD));
}

#[test]
fn a_copy_of_a_stopped_instance_is_not_shut_after_an_accident() {
    let old = old_scene();
    let lines = copy_lines(&old);
    let after = migrated();
    replace_with(&after, &lines, How::AfterAccident).unwrap();
    assert_eq!(int(&after, "SELECT count(*) AS v FROM moves"), 0);
    // A new waiting effect can be claimed, because the move row is gone.
    after
        .0
        .transact(|tx| {
            tx.run(
                "INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane,
                   state, run_after, give_up_at, created_at)
                 VALUES ('eff_00000000040000000000000000', 'SendReceipt',
                   '{\"kind\":\"SendReceipt\",\"about\":{\"order\":\"ord_00000000010000000000000000\",\"refund\":null}}',
                   'background', 'new:key', 'safe', 'new-lane', 'waiting', 0, 4102444800000, 0)",
                &[],
            )
        })
        .unwrap();
    let mut claimed = Vec::new();
    after
        .change(&mut |repos| {
            claimed = repos
                .effects()
                .claim_due(now(), now(), 4, Lanes::AllOthers)?;
            Ok(Ending::Keep)
        })
        .unwrap();
    assert_eq!(claimed.len(), 1);
}

const STATES: &[(&str, &str, bool)] = &[
    ("old", "open", false),
    ("old", "taken", false),
    ("old", "stopping", true),
    ("old", "stopped", true),
    ("old", "moved", true),
    ("new", "ready", true),
    ("new", "rehearsing", true),
    ("new", "rehearsed", true),
    ("new", "going", true),
    ("new", "copying", true),
    ("new", "arrived", true),
];

#[test]
fn nothing_is_claimed_while_the_move_is_shut() {
    let store = migrated();
    store.0.transact(|tx| tx.script(EFFECTS)).unwrap();
    for (side, state, is_shut) in STATES {
        store
            .0
            .transact(|tx| {
                tx.run(
                    "INSERT INTO moves (only_one, side, state, facts_json, changed_at)
                     VALUES (1, ?, ?, '{}', 0)
                     ON CONFLICT (only_one) DO UPDATE SET side = excluded.side,
                       state = excluded.state, facts_json = '{}'",
                    &[(*side).into(), (*state).into()],
                )?;
                tx.run(
                    "UPDATE effects SET state = 'waiting', lease_until = NULL",
                    &[],
                )
            })
            .unwrap();
        let mut claimed = Vec::new();
        store
            .change(&mut |repos| {
                claimed = repos
                    .effects()
                    .claim_due(now(), now(), 4, Lanes::AllOthers)?;
                Ok(Ending::Keep)
            })
            .unwrap();
        assert_eq!(!claimed.is_empty(), !*is_shut, "{side} {state}");
    }
}

#[test]
fn throw_away_leaves_an_empty_database_that_a_move_accepts() {
    let old = old_scene();
    let lines = copy_lines(&old);
    let fresh = migrated();
    fresh.0.transact(|tx| tx.script(COMPANY)).unwrap();
    with_new_side(&fresh, NewState::Rehearsing);
    fresh
        .0
        .transact(|tx| {
            tx.run(
                "INSERT INTO moved_from (address, at, is_told) VALUES ('https://before.example.com', 0, 0)",
                &[],
            )?;
            tx.run(
                "INSERT INTO kept_noes (kind, about, request_json, at)
                 VALUES ('email', 'per_1', '{}', 0)",
                &[],
            )
        })
        .unwrap();
    fresh.throw_away(now()).unwrap();
    assert_eq!(int(&fresh, "SELECT count(*) AS v FROM company"), 0);
    assert_eq!(int(&fresh, "SELECT count(*) AS v FROM moved_from"), 0);
    assert_eq!(int(&fresh, "SELECT count(*) AS v FROM kept_noes"), 0);
    assert_eq!(
        int(&fresh, "SELECT count(*) AS v FROM schema_steps"),
        i64::try_from(ALL.len()).unwrap()
    );
    assert_eq!(
        text(&fresh, "SELECT side || ':' || state AS v FROM moves").as_deref(),
        Some("new:rehearsing")
    );
    replace_with(&fresh, &lines, moved_here()).unwrap();
    assert_eq!(
        text(&fresh, "SELECT side || ':' || state AS v FROM moves").as_deref(),
        Some("new:arrived")
    );
    assert_eq!(int(&fresh, "SELECT count(*) AS v FROM company"), 1);
}

const CONNECTIONS: &str = "INSERT INTO connections (connection_id, service, via, state,
  switches_json, created_at)
  VALUES ('con_00000000010000000000000001', 'stripe', 'key', 'working', '{}', 0),
   ('con_00000000010000000000000002', 'stripe', 'key', 'connecting', '{}', 0);";

fn arrived_store() -> SqlStore<Sqlite> {
    let store = migrated();
    let mut side = NewSide::begin(
        OLD.to_owned(),
        NEW.to_owned(),
        "sealed-claim".to_owned(),
        now(),
    );
    side.state = NewState::Arrived;
    store
        .change(&mut |repos| {
            repos.moves().set_new(&side, now())?;
            Ok(Ending::Keep)
        })
        .unwrap();
    store.0.transact(|tx| tx.script(CONNECTIONS)).unwrap();
    store
}

#[test]
fn start_ends_the_move_and_keeps_the_noes() {
    let store = arrived_store();
    let no = KeptNo {
        kind: NoKind::Email,
        about: "per_00000000020000000000000000".to_owned(),
        request_json: "{\"why\":\"stop\"}".to_owned(),
        at: now(),
    };
    store.start(now(), &[no], &mut id_maker(1)).unwrap();
    assert_eq!(text(&store, "SELECT side AS v FROM moves"), None);
    assert_eq!(
        text(&store, "SELECT address AS v FROM moved_from").as_deref(),
        Some(OLD)
    );
    assert_eq!(int(&store, "SELECT is_told AS v FROM moved_from"), 0);
    assert_eq!(
        text(&store, "SELECT about AS v FROM kept_noes").as_deref(),
        Some("per_00000000020000000000000000")
    );
    assert_eq!(
        int(
            &store,
            "SELECT next_at AS v FROM jobs WHERE job = 'back_up'"
        ),
        now().as_millisecond()
    );
}

#[test]
fn start_plans_card_accounts_after_a_move() {
    let store = arrived_store();
    store.start(now(), &[], &mut id_maker(1)).unwrap();
    let cards = "SELECT count(*) AS v FROM effects WHERE kind = 'SetUpCardAccount'";
    assert_eq!(int(&store, cards), 2);
    let later = now()
        .checked_add(jiff::SignedDuration::from_hours(96))
        .unwrap();
    let working = "SELECT run_after AS v FROM effects
                   WHERE kind = 'SetUpCardAccount' AND lane = 'card-account:con_00000000010000000000000001'";
    assert_eq!(int(&store, working), later.as_millisecond());
    let connecting = "SELECT run_after AS v FROM effects
                      WHERE kind = 'SetUpCardAccount' AND lane = 'card-account:con_00000000010000000000000002'";
    assert_eq!(int(&store, connecting), now().as_millisecond());
    let flag = "SELECT json_extract(effect_json, '$.about.also_with_secret') AS v FROM effects
                WHERE lane = 'card-account:con_00000000010000000000000001'";
    assert_eq!(int(&store, flag), 1);
    let address = "SELECT json_extract(effect_json, '$.about.address') AS v FROM effects
                   WHERE lane = 'card-account:con_00000000010000000000000001'";
    assert_eq!(
        text(&store, address).as_deref(),
        Some("https://new.example.com/hooks/con_00000000010000000000000001")
    );
}

#[test]
fn start_refuses_a_side_that_did_not_arrive() {
    let waiting = migrated();
    with_new_side(&waiting, NewState::Rehearsing);
    assert!(waiting.start(now(), &[], &mut id_maker(1)).is_err());
}

#[test]
fn a_side_of_the_wrong_kind_is_corrupt() {
    let store = migrated();
    let old = openmind_core::moving::OldSide::make(
        None,
        "take".to_owned(),
        "sealed".to_owned(),
        Id::example(1),
        now(),
    )
    .unwrap();
    store
        .change(&mut |repos| {
            repos.moves().set_old(Some(&old), now())?;
            Ok(Ending::Keep)
        })
        .unwrap();
    let mut wrong = None;
    store
        .look(&mut |repos| {
            wrong = repos.moves().new_side().err();
            Ok(())
        })
        .unwrap();
    assert_eq!(wrong, Some(DbFault::Corrupt { column: "side" }));
    let fresh = NewSide::begin(OLD.to_owned(), NEW.to_owned(), "claim".to_owned(), now());
    let mut refused = None;
    store
        .change(&mut |repos| {
            refused = repos.moves().set_new(&fresh, now()).err();
            Ok(Ending::Keep)
        })
        .unwrap();
    assert_eq!(refused, Some(DbFault::Corrupt { column: "side" }));
    let mut got_old = None;
    store
        .look(&mut |repos| {
            got_old = repos.moves().old()?;
            Ok(())
        })
        .unwrap();
    assert_eq!(got_old, Some(old));
    store
        .change(&mut |repos| {
            repos.moves().set_old(None, now())?;
            repos.moves().set_new(&fresh, now())?;
            Ok(Ending::Keep)
        })
        .unwrap();
    let mut got_new = None;
    store
        .look(&mut |repos| {
            got_new = repos.moves().new_side()?;
            Ok(())
        })
        .unwrap();
    assert_eq!(got_new, Some(fresh));
}

#[test]
fn the_noes_have_a_limit_and_came_from_can_be_told() {
    let noes = migrated();
    let mut kept = 0_u32;
    let mut last = true;
    noes.change(&mut |repos| {
        for number in 0..=5_000_u32 {
            let no = KeptNo {
                kind: NoKind::Email,
                about: format!("person-{number}"),
                request_json: "{}".to_owned(),
                at: now(),
            };
            last = repos.moves().keep_no(&no)?;
            kept = kept.saturating_add(u32::from(last));
        }
        Ok(Ending::Keep)
    })
    .unwrap();
    assert_eq!(kept, 5_000);
    assert!(!last);
    let same = KeptNo {
        kind: NoKind::Email,
        about: "person-0".to_owned(),
        request_json: "{\"again\":true}".to_owned(),
        at: now(),
    };
    let mut kept_same = false;
    noes.change(&mut |repos| {
        kept_same = repos.moves().keep_no(&same)?;
        Ok(Ending::Keep)
    })
    .unwrap();
    assert!(kept_same);
    noes.change(&mut |repos| {
        repos.moves().forget_no(NoKind::Email, "person-0")?;
        repos.moves().add_came_from(OLD, now())?;
        repos.moves().tell_came_from(OLD)?;
        Ok(Ending::Keep)
    })
    .unwrap();
    assert_eq!(int(&noes, "SELECT count(*) AS v FROM kept_noes"), 4_999);
    let mut came = Vec::new();
    noes.look(&mut |repos| {
        came = repos.moves().came_from()?;
        Ok(())
    })
    .unwrap();
    assert_eq!(came.len(), 1);
    assert!(came[0].is_told);
}

#[test]
fn a_move_refuses_a_company_without_a_new_side() {
    let old = old_scene();
    let lines = copy_lines(&old);
    let store = migrated();
    store.0.transact(|tx| tx.script(COMPANY)).unwrap();
    store
        .0
        .transact(|tx| tx.run("DELETE FROM moves", &[]))
        .unwrap();
    assert_eq!(
        replace_with(&store, &lines, moved_here()).err(),
        Some(DbFault::Corrupt { column: "moves" })
    );
}

#[test]
fn a_lease_that_is_over_does_not_count_as_running() {
    let store = migrated();
    store.0.transact(|tx| tx.script(EFFECTS)).unwrap();
    store
        .0
        .transact(|tx| {
            tx.run(
                "UPDATE effects SET state = 'running', lease_until = ?
                 WHERE effect_id IN ('eff_00000000010000000000000000', 'eff_00000000020000000000000000')",
                &[(now().as_millisecond().checked_add(60_000).unwrap()).into()],
            )?;
            tx.run(
                "UPDATE effects SET lease_until = ? WHERE effect_id = 'eff_00000000020000000000000000'",
                &[now().as_millisecond().into()],
            )
        })
        .unwrap();
    let mut many = 0;
    store
        .look(&mut |repos| {
            many = repos.effects().how_many_run(now())?;
            Ok(())
        })
        .unwrap();
    assert_eq!(many, 1);
}

#[test]
fn a_move_clears_a_running_job_without_counting_a_fault() {
    let old = old_scene();
    let lines = copy_lines(&old);
    let (after, _) = restore_after(&lines);
    let moved = restore_moved(&lines);
    let running = "SELECT CASE WHEN running_until IS NULL THEN 'null' ELSE 'set' END AS v
                   FROM jobs WHERE job = 'try_backup'";
    let faults = "SELECT faults_in_a_row AS v FROM jobs WHERE job = 'try_backup'";
    assert_eq!(text(&moved, running).as_deref(), Some("null"));
    assert_eq!(int(&moved, faults), 0);
    assert_eq!(int(&after, faults), 1);
}

#[test]
fn a_second_move_still_plans_its_card_accounts() {
    let old = old_scene();
    old.0.transact(|tx| tx.script(CONNECTIONS)).unwrap();
    let lines = copy_lines(&old);
    let first = migrated();
    with_new_side(&first, NewState::Ready);
    replace_with(&first, &lines, moved_here()).unwrap();
    first.start(now(), &[], &mut id_maker(10)).unwrap();
    let again = copy_lines(&first);
    let later = now()
        .checked_add(jiff::SignedDuration::from_mins(10))
        .unwrap();
    let side = NewSide::begin(
        NEW.to_owned(),
        "https://third.example.com".to_owned(),
        "sealed-claim".to_owned(),
        later,
    );
    let how = How::Move(Box::new(MovedHere {
        old_address: NEW.to_owned(),
        email_from: None,
        new_side: side,
    }));
    let second = migrated();
    with_new_side(&second, NewState::Ready);
    replace_at(&second, &again, how, later).unwrap();
    second.start(later, &[], &mut id_maker(20)).unwrap();
    let cards = "SELECT count(*) AS v FROM effects WHERE kind = 'SetUpCardAccount'
                 AND once_key LIKE 'set-up-cards-after-move:%'";
    assert_eq!(int(&second, cards), 4);
    let once = "SELECT count(DISTINCT once_key) AS v FROM effects
                WHERE kind = 'SetUpCardAccount'";
    let ids = "SELECT count(DISTINCT effect_id) AS v FROM effects
               WHERE kind = 'SetUpCardAccount'";
    assert_eq!(int(&second, once), 5);
    assert_eq!(int(&second, ids), 5);
    let third = "SELECT count(*) AS v FROM effects WHERE kind = 'SetUpCardAccount'
                 AND json_extract(effect_json, '$.about.address')
                   LIKE 'https://third.example.com/%'";
    assert_eq!(int(&second, third), 5);
}
