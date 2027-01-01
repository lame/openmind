//! An old backup in the place of today's data: what comes back, what stays, and what is held.

use futures_util::FutureExt;
use openmind_contract::upkeep::{KeptBackup, KeptState, MakeBackup, RestoreAnswer, RestoreRefusal};
use openmind_core::access::OwnWork;
use openmind_core::backup::{Line, MANIFEST, Manifest, Seal};
use openmind_core::id::{Backup, id_text};
use openmind_ports::ambient::Clock;
use openmind_ports::backups::{
    Archive, Copier, Found, Held, HeldGoes, How, Replacer, TrialRestore,
};
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::moves::MoveStood;
use openmind_ports::repos::{Ending, Store};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use openmind_testkit::archive::Shelf;

use super::backups::{NoBreath, Room};
use super::office::{ANA, Office};
use super::*;
use crate::backups::{Tools, run_due};
use crate::restore::{RestoreFault, Restoring, kept, preview, restore};

mod access;

/// All that a studio had at a moment, to put it back later as a restore does.
pub struct Copy {
    at: Timestamp,
    lines: Vec<String>,
}

impl Studio {
    pub fn copy(&self, at: Timestamp) -> Copy {
        let mut lines = Vec::new();
        let copied = self.store.copy_out(&mut |line| {
            lines.push(line.text().unwrap().into_owned());
            Ok(())
        });
        copied.unwrap();
        Copy { at, lines }
    }

    pub fn put_back(&self, copy: &Copy, now: Timestamp) {
        let made = u64::try_from(copy.at.as_millisecond()).unwrap();
        let manifest = Manifest {
            form: openmind_core::backup::FORM,
            backup_id: id_text("bak", made, [7; 10]).parse().unwrap(),
            schema_version: self.store.knows_steps(),
            parts: 1,
            tables: Vec::new(),
            until: None,
            is_rebuilt: false,
            company: None,
        };
        let mut staging = self.store.begin_staging().unwrap();
        let gathered = staging.take(&mut |each| {
            let mut lines = copy.lines.iter();
            lines.try_for_each(|line| Line::read(line, &mut *each).unwrap())
        });
        gathered.unwrap();
        let how = How::AfterAccident(MoveStood::Works);
        let shape = self.store.0.look(openmind_store::exchange::shape).unwrap();
        drop(staging);
        let mut building = self.store.begin_building(&shape).unwrap();
        while building.go_on().unwrap() {}
        let done = self.store.replace((&manifest, 1, &shape), now, (how, &[]));
        assert!(done.unwrap().knows_today);
    }
}

impl Office {
    /// Both halves of all that came over are there, so the restore made up for nothing.
    pub fn restored_whole(&self) {
        let made_up = "SELECT count(*) AS n FROM journal_entries WHERE source_kind = 'restore'";
        assert_eq!(self.studio.count(made_up), 0);
        self.books_agree();
    }
}

struct At(Timestamp);

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

struct Past {
    office: Office,
    shelf: Shelf,
    forgets: bool,
}

impl Past {
    /// With people, a member, and work that waits.
    fn new() -> Self {
        let office = Office::open();
        office.studio.script(
            "INSERT INTO consents VALUES
               ('per_00000000020000000000000000', 'email', 'marketing', 'granted', 'settings', 0),
               ('per_00000000030000000000000000', 'email', 'marketing', 'granted', 'settings', 0);
             INSERT INTO auth_sessions (auth_session_id, person_id, token_hash, client, strength,
               created_at, last_seen_at, expires_at)
             VALUES ('s', 'per_00000000020000000000000000', 'h', 'web', 'password', 0, 0, 1);
             INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane,
               state, run_after, give_up_at, created_at)
             VALUES ('e1', 'SendReceipt', '{}', 'background', 'k1', 'safe', 'l1', 'waiting',
                 1799157600000, 1799157600001, 0),
               ('e2', 'SendReceipt', '{}', 'background', 'k2', 'safe', 'l2', 'uncertain', 0, 1, 0),
               ('e3', 'SendCampaign', '{}', 'background', 'k3', 'safe', 'l3', 'waiting',
                 4102444800000, 4102444800001, 0),
               ('e4', 'SendReceipt', '{}', 'background', 'k4', 'safe', 'l4', 'needs_person', 0, 1, 0),
               ('e5', 'FollowRefund', '{}', 'background', 'k5', 'safe', 'l5', 'running', 0, 1, 0);",
        );
        Self {
            office,
            shelf: Shelf::default(),
            forgets: false,
        }
    }

    fn go_to(&mut self, now: &str) {
        self.office.now = now.parse().unwrap();
    }

    fn with<T>(&self, work: impl FnOnce(Tools<'_>, &Ask<'_>) -> T) -> T {
        let studio = &self.office.studio;
        let ask = Ask {
            now: self.office.now,
            ..studio.ask(&Actor::Job(OwnWork::TimedJobs))
        };
        let room = Room {
            shelf: &self.shelf,
            forgets: self.forgets,
        };
        let tools = Tools {
            store: &studio.store,
            copier: &studio.store,
            archive: &self.shelf,
            trial: &room,
            breath: &NoBreath,
        };
        work(tools, &ask)
    }

    fn back_up(&self) -> Id<Backup> {
        assert!(self.office.act(ANA, &MakeBackup {}).is_ok());
        let done = self.with(|tools, ask| run_due(tools, ask).now_or_never());
        done.unwrap().unwrap();
        self.kept()[0].backup_id.clone()
    }

    fn kept(&self) -> Vec<KeptBackup> {
        let knows = self.office.studio.store.knows_steps();
        let found =
            self.with(|_, ask| kept(&self.shelf, Some(&ask.secrets.root), knows).now_or_never());
        found.unwrap().unwrap()
    }

    fn try_to(&self, id: &Id<Backup>, needs_fresh: bool) -> Result<RestoreAnswer, RestoreFault> {
        let store = &self.office.studio.store;
        self.with(|tools, ask| {
            let clock: &dyn Clock = &At(ask.now);
            restore(
                (tools, store),
                (&ask.secrets.root, clock),
                id,
                Restoring {
                    needs_fresh,
                    after_move: None,
                    origin: "https://studio.example".to_owned(),
                },
            )
            .now_or_never()
        })
        .unwrap()
    }

    fn people_in(&self, id: &Id<Backup>) -> (u64, Option<u64>) {
        let store = &self.office.studio.store;
        let shown = self.with(|_, ask| {
            let archive: &dyn Archive = &self.shelf;
            let from: (_, Option<&dyn Store>) = (archive, Some(store));
            preview(from, &ask.secrets.root, id, store.knows_steps()).now_or_never()
        });
        let shown = shown.unwrap().unwrap();
        assert_eq!(shown.backup.can, KeptState::Restore);
        let mut tables = shown.tables.into_iter();
        let people = tables.find(|table| table.table == "people").unwrap();
        (people.rows_then, people.rows_now)
    }

    fn refusal(&self, id: &Id<Backup>, needs_fresh: bool) -> Option<RestoreRefusal> {
        match self.try_to(id, needs_fresh).unwrap() {
            RestoreAnswer::Refused { why } => Some(why),
            RestoreAnswer::Restored { .. } => None,
        }
    }

    fn count(&self, sql: &'static str) -> i64 {
        self.office.studio.count(sql)
    }

    fn held(&self) -> Held {
        self.office.studio.store.held().unwrap()
    }
}

const PEOPLE: &str = "SELECT count(*) AS n FROM people";
const REFUSED: &str = "SELECT count(*) AS n FROM consents WHERE state = 'refused'";
const SIGNED_IN: &str = "SELECT count(*) AS n FROM auth_sessions WHERE revoked_at IS NULL";

/// Whoever can still come in at a desk, where a PIN or a computer may have been taken away since.
#[test]
fn nobody_comes_in_at_a_desk_after_a_restore() {
    let mut past = Past::new();
    past.office.studio.script(
        "INSERT INTO desk_computers (desk_computer_id, studio_id, name, secret_hash, lock_minutes,
           added_by, added_at, used_at)
         SELECT 'c', studio_id, 'Front desk', 'h', 15, 'per_00000000020000000000000000', 0, 0
         FROM studios LIMIT 1;
         INSERT INTO desk_pins (person_id, pin_hash, set_at)
         VALUES ('per_00000000020000000000000000', 'p', 0);
         INSERT INTO desk_turns VALUES
           ('t', 'c', 'per_00000000020000000000000000', 'h', 1, 'desk_pin', 0, 0, 0, 0, 9, NULL);",
    );
    let open = "SELECT (SELECT count(*) FROM desk_computers WHERE ended_at IS NULL)
                  + (SELECT count(*) FROM desk_pins)
                  + (SELECT count(*) FROM desk_turns WHERE ended_at IS NULL) AS n";
    assert_eq!(past.count(open), 3);
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    assert_eq!(past.refusal(&old, false), None);
    assert_eq!(past.count(open), 0);
}

#[test]
fn an_old_backup_comes_back_and_what_was_refused_since_stays_refused() {
    let mut past = Past::new();
    let old = past.back_up();
    let people = past.count(PEOPLE);
    past.go_to("2027-01-08T14:00:00Z");
    past.office.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000090000000000000000', 'New', 'One', 'active', 0, 0);
         UPDATE consents SET state = 'refused', at = 9
         WHERE person_id = 'per_00000000020000000000000000';
         INSERT INTO consents VALUES
           ('per_00000000090000000000000000', 'email', 'marketing', 'refused', 'settings', 9);
         INSERT INTO returned_mail VALUES ('cy@example.com', 9);",
    );
    past.back_up();
    let (then, now) = past.people_in(&old);
    assert_eq!(
        (then, now),
        (people.cast_unsigned(), Some(people.cast_unsigned() + 1))
    );
    let done = past.try_to(&old, true).unwrap();
    let wanted = RestoreAnswer::Restored {
        memberships_held: 0,
        knows_today: true,
    };
    assert_eq!(done, wanted);
    assert_eq!(past.count(PEOPLE), people);
    assert_eq!((past.count(REFUSED), past.count(SIGNED_IN)), (1, 0));
    assert_eq!(past.count("SELECT count(*) AS n FROM returned_mail"), 1);
}

/// It may be a new installation, and emails lead to where it is now.
#[test]
fn a_restore_notes_the_address_where_it_was_done() {
    const ADDRESS: &str = "SELECT count(*) AS n FROM own_address
         WHERE origin = 'https://studio.example'";
    let mut past = Past::new();
    assert!(past.office.act(ANA, &MakeBackup {}).is_ok());
    assert_eq!(past.count(ADDRESS), 1);
    past.office
        .studio
        .script("UPDATE own_address SET origin = 'https://old.example'");
    let done = past.with(|tools, ask| run_due(tools, ask).now_or_never());
    done.unwrap().unwrap();
    let old = past.kept()[0].backup_id.clone();
    past.go_to("2027-01-08T14:00:00Z");
    assert_eq!(past.count(ADDRESS), 0);
    assert_eq!(past.refusal(&old, false), None);
    assert_eq!(past.count(ADDRESS), 1);
}

/// They joined two records and let emails send themselves after the copy was made.
#[test]
fn a_no_counts_for_both_records_again_and_no_automatic_email_goes_twice() {
    let mut past = Past::new();
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    past.office.studio.script(
        "DELETE FROM consents WHERE person_id = 'per_00000000030000000000000000';
         UPDATE consents SET state = 'refused', at = 9;
         UPDATE people SET state = 'merged', merged_into = 'per_00000000020000000000000000'
           WHERE person_id = 'per_00000000030000000000000000';
         INSERT INTO message_wishes VALUES ('per_00000000020000000000000000', 'no_we_miss_you', NULL,
           'per_00000000020000000000000000', 9);
         INSERT INTO auto_email_people (auto_email_id, studio_id, person_id, occasion, once_key,
           state, on_day, created_at)
         VALUES ('a1', 'stu_00000000010000000000000000', 'per_00000000020000000000000000',
             'birthday', 'k1', 'sent', '2027-01-07', 9),
           ('a2', 'stu_00000000010000000000000000', 'per_00000000020000000000000000',
             'birthday', 'k2', 'queued', '2027-01-08', 9);",
    );
    assert_eq!(past.refusal(&old, false), None);
    assert_eq!(past.count(REFUSED), 2);
    assert_eq!(past.count("SELECT count(*) AS n FROM message_wishes"), 2);
    let sent =
        "SELECT count(*) AS n FROM auto_email_people WHERE once_key = 'k1' AND state = 'sent'";
    let all = "SELECT count(*) AS n FROM auto_email_people";
    assert_eq!((past.count(sent), past.count(all)), (1, 1));
}

/// Cy's record went into Bo's, whom a colleague keeps out who came after the copy was made.
#[test]
fn whoever_is_kept_out_since_stays_out_with_both_records() {
    let mut past = Past::new();
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    past.office.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000090000000000000000', 'New', 'One', 'active', 0, 0);
         UPDATE people SET state = 'merged', merged_into = 'per_00000000020000000000000000'
           WHERE person_id = 'per_00000000030000000000000000';
         INSERT INTO sign_in_blocks (person_id, reason, blocked_by, blocked_at)
         VALUES ('per_00000000020000000000000000', 'Asked for it',
           'per_00000000090000000000000000', 9);",
    );
    assert_eq!(past.refusal(&old, false), None);
    let kept_out = "SELECT count(*) AS n FROM sign_in_blocks WHERE blocked_by IS NULL";
    assert_eq!(past.count(kept_out), 2);
}

/// It may have been removed since, or its secret replaced.
#[test]
fn a_server_of_the_studios_waits_until_someone_turns_it_on() {
    let mut past = Past::new();
    past.office.studio.script(
        "INSERT INTO webhook_targets (webhook_target_id, url, kinds_json, secret_number, sent_seq,
           created_by)
         VALUES ('whk_00000000010000000000000000', 'https://example.com/news', '[]', 1, 0,
           'per_00000000010000000000000000');",
    );
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    past.office.studio.script(
        "DELETE FROM webhook_targets;
         INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
           run_after, give_up_at, created_at)
         VALUES ('e9', 'TellServer', '{}', 'background', 'tell:1', 'safe', 'l9', 'done', 0, 1,
           1799157600000);",
    );
    assert_eq!(past.refusal(&old, false), None);
    let waits = "SELECT count(*) AS n FROM webhook_targets WHERE paused_at IS NOT NULL";
    assert_eq!(past.count(waits), 1);
    let told = "SELECT count(*) AS n FROM effects WHERE kind = 'TellServer'";
    assert_eq!(past.count(told), 0);
}

/// Servers of the studio's know each event by its number, and pass over one that they had.
#[test]
fn no_event_gets_a_number_that_was_given_out_since() {
    const LAST: &str = "SELECT max(seq) AS n FROM events";
    const ONE_MORE: &str = "INSERT INTO events (kind, subject_kind, subject_id, actor_kind,
         event_json, at)
       VALUES ('PersonChanged', 'person', 'per_00000000050000000000000000', 'job', '{}', 9)";
    let mut past = Past::new();
    past.office.studio.script(ONE_MORE);
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    past.office.studio.script(ONE_MORE);
    past.office.studio.script(ONE_MORE);
    let today = past.count(LAST);
    assert_eq!(past.refusal(&old, false), None);
    assert!(past.count(LAST) < today);
    past.office.studio.script(ONE_MORE);
    assert_eq!(past.count(LAST), today + 1);
    // Where nobody knows how many there were, it goes on far above.
    past.office
        .studio
        .script("UPDATE company SET company_id = 'com_00000000090000000000000000'");
    assert_eq!(past.refusal(&old, false), None);
    past.office.studio.script(ONE_MORE);
    assert!(past.count(LAST) > today + 1_000_000);
}

/// They turned an automatic email off and disconnected another company.
#[test]
fn what_was_turned_off_since_stays_off() {
    let mut past = Past::new();
    past.office.studio.script(
        "INSERT INTO auto_emails (studio_id, occasion, is_on, number, letters_json, origin,
           approved_by, version)
         VALUES ('stu_00000000010000000000000000', 'birthday', 1, 1, '{}', 'https://example.com',
             'per_00000000010000000000000000', 1),
           ('stu_00000000010000000000000000', 'review', 1, 1, '{}', 'https://example.com',
             'per_00000000010000000000000000', 1);
         INSERT INTO connections (connection_id, service, credentials_sealed, via, state,
           switches_json, created_at)
         VALUES ('c1', 'mailchimp', 'sealed', 'own_app', 'working', '{}', 0),
           ('c2', 'zoom', 'sealed', 'own_app', 'working', '{}', 0);
         INSERT INTO auto_email_people (auto_email_id, studio_id, person_id, occasion, once_key,
           state, on_day, created_at)
         VALUES ('a1', 'stu_00000000010000000000000000', 'per_00000000020000000000000000',
           'birthday', 'k1', 'queued', '2027-01-07', 9);
         INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
           run_after, give_up_at, created_at)
         VALUES ('e9', 'SendAutoEmail', '{\"about\":\"a1\"}', 'background', 'auto:1', 'safe',
           'l9', 'waiting', 0, 1, 1799157600000);",
    );
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    past.office.studio.script(
        "UPDATE auto_emails SET is_on = 0 WHERE occasion = 'birthday';
         INSERT INTO older_browsers (one, clients) VALUES (1, 'refuse');
         UPDATE connections SET state = 'removed', credentials_sealed = NULL WHERE connection_id = 'c1';
         UPDATE effects SET state = 'dropped' WHERE effect_id = 'e9';
         DELETE FROM auto_email_people;
         INSERT INTO auto_email_people (auto_email_id, studio_id, person_id, occasion, once_key,
           state, on_day, created_at)
         VALUES ('a2', 'stu_00000000010000000000000000', 'per_00000000020000000000000000',
           'review', 'k2', 'sent', '2027-01-08', 9);
         INSERT INTO auto_email_promises (auto_email_id, more_days, taken_at) VALUES ('a2', 7, 9);",
    );
    assert_eq!(past.refusal(&old, false), None);
    let on = "SELECT count(*) AS n FROM auto_emails WHERE is_on = 1";
    assert_eq!(past.count(on), 1);
    let shut_out = "SELECT count(*) AS n FROM older_browsers WHERE clients = 'refuse'";
    assert_eq!(past.count(shut_out), 1);
    let working = "SELECT count(*) AS n FROM connections WHERE state = 'working'
         AND credentials_sealed IS NOT NULL";
    let gone = "SELECT count(*) AS n FROM connections WHERE state = 'removed'
         AND credentials_sealed IS NULL";
    assert_eq!((past.count(working), past.count(gone)), (1, 1));
    let queued = "SELECT count(*) AS n FROM auto_email_people WHERE state = 'queued'";
    assert_eq!(past.count(queued), 0);
    // What it gave is not in the copy, so it can be taken once more.
    let promised = "SELECT count(*) AS n FROM auto_email_promises WHERE taken_at IS NULL";
    assert_eq!(past.count(promised), 1);
    // Nobody can tell what was turned off in the time of another company.
    past.office
        .studio
        .script("UPDATE company SET company_id = 'com_00000000090000000000000000'");
    assert_eq!(past.refusal(&old, false), None);
    assert_eq!(past.count(on), 0);
}

/// A guest said that they can't come, one webinar was called off, and the guests of an old one were
/// forgotten.
#[test]
fn what_changed_since_for_webinars_and_videos_still_holds() {
    let mut past = Past::new();
    past.office.studio.script(
        "INSERT INTO live_events (live_event_id, studio_id, kind, copy_json, language, starts_at,
           ends_at, at_once, seats, origin, made_by, created_at, version)
         SELECT id, 'stu_00000000010000000000000000', 'webinar', '{}', 'en', 8, 9, 0, 5,
           'https://example.com', 'per_00000000010000000000000000', 0, 2
         FROM (SELECT 'v1' AS id UNION ALL SELECT 'v2' UNION ALL SELECT 'v3');
         INSERT INTO live_guests (live_guest_id, live_event_id, given_name, family_name, email,
           language, signed_up_at, link_sent_at, links_sent)
         VALUES ('g1', 'v1', 'A', 'B', 'a@example.com', 'en', 0, 0, 1),
           ('g2', 'v1', 'C', 'D', 'c@example.com', 'en', 0, 0, 1),
           ('g3', 'v3', 'E', 'F', 'e@example.com', 'en', 0, 0, 1);
         UPDATE live_guests SET claim = 'asked', claimed_at = 1 WHERE live_guest_id = 'g2';",
    );
    past.office.studio.script(
        "INSERT INTO videos (video_id, provider_ref, copy_json, state, percent, access, created_at,
           version)
         VALUES ('f1', 'h1', '{}', 'ready', 100, 'everyone', 0, 1),
           ('f2', 'h2', '{}', 'processing', 40, 'everyone', 0, 1);
         INSERT INTO video_people (video_id, person_id)
         VALUES ('f2', 'per_00000000020000000000000000');",
    );
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    past.office.studio.script(
        "UPDATE live_guests SET stopped_at = 5 WHERE live_guest_id = 'g1';
         UPDATE live_events SET stopped_at = 6 WHERE live_event_id = 'v2';
         DELETE FROM live_guests WHERE live_event_id = 'v3';
         UPDATE live_events SET forgotten_at = 7, totals_json = '{}' WHERE live_event_id = 'v3';
         UPDATE live_guests SET claim = 'given' WHERE live_guest_id = 'g2';
         UPDATE live_events SET starts_at = 80, ends_at = 90, version = 4,
           elsewhere = 'https://example.com/room' WHERE live_event_id = 'v1';
         INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
           run_after, give_up_at, created_at)
         VALUES ('w1', 'TendLiveRoom', '{}', 'background', 'close:v1', 'safe', 'l1', 'waiting',
           1999157600000, 1999157700000, 1799157600000);
         UPDATE videos SET state = 'archived' WHERE video_id = 'f1';
         UPDATE videos SET access = 'chosen', state = 'ready', percent = 100
           WHERE video_id = 'f2';",
    );
    assert_eq!(past.refusal(&old, false), None);
    let comes = "SELECT count(*) AS n FROM live_guests WHERE stopped_at IS NULL";
    let known = "SELECT count(*) AS n FROM live_guests";
    assert_eq!((past.count(comes), past.count(known)), (1, 2));
    let off = "SELECT count(*) AS n FROM live_events WHERE stopped_at = 6";
    let forgotten = "SELECT count(*) AS n FROM live_events
         WHERE forgotten_at = 7 AND totals_json IS NOT NULL";
    assert_eq!((past.count(off), past.count(forgotten)), (1, 1));
    // The new time holds, with what was planned for it.
    let moved = "SELECT count(*) AS n FROM live_events WHERE starts_at = 80 AND ends_at = 90
         AND version = 5 AND elsewhere IS NOT NULL";
    let planned = "SELECT count(*) AS n FROM effects WHERE once_key = 'close:v1'
         AND state = 'waiting'";
    assert_eq!((past.count(moved), past.count(planned)), (1, 1));
    // How far it got since is known, and who may watch it.
    let watched = "SELECT count(*) AS n FROM videos WHERE state = 'ready' AND access = 'chosen'";
    let chosen = "SELECT count(*) AS n FROM video_people";
    assert_eq!((past.count(watched), past.count(chosen)), (1, 1));
    // The answer is not in the copy, so they can ask once more.
    let asks = "SELECT count(*) AS n FROM live_guests WHERE claim IS NOT NULL";
    assert_eq!(past.count(asks), 0);
}

#[test]
fn today_can_be_brought_back_after_a_restore() {
    let mut past = Past::new();
    let old = past.back_up();
    let people = past.count(PEOPLE);
    past.go_to("2027-01-08T14:00:00Z");
    past.office.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000090000000000000000', 'New', 'One', 'active', 0, 0);",
    );
    let fresh = past.back_up();
    assert_eq!(past.refusal(&old, true), None);
    // Both are still known, and the next night removes neither.
    let good = "SELECT count(*) AS n FROM backups WHERE state = 'checked'";
    assert_eq!(past.count(good), 2);
    past.go_to("2027-01-09T14:00:00Z");
    past.back_up();
    assert_eq!(past.kept().len(), 3);
    assert_eq!(past.refusal(&fresh, false), None);
    assert_eq!(past.count(PEOPLE), people + 1);
}

#[test]
fn what_may_have_gone_out_waits_for_a_person() {
    let mut past = Past::new();
    let old = past.back_up();
    assert_eq!(past.held(), Held::default());
    past.go_to("2027-01-08T14:00:00Z");
    assert_eq!(past.refusal(&old, false), None);
    let held = Held {
        messages: vec![
            ("FollowRefund".to_owned(), 1),
            ("SendCampaign".to_owned(), 1),
            ("SendReceipt".to_owned(), 2),
        ],
        jobs_stand_still: true,
    };
    assert_eq!(past.held(), held);
    // Only the backups and the watch go on by themselves.
    let due = |past: &Past| {
        let mut due = Vec::new();
        let store = &past.office.studio.store;
        store
            .look(&mut |repos| {
                due = repos.jobs().due(&JobName::ALL, past.office.now)?;
                Ok(())
            })
            .unwrap();
        due.len()
    };
    assert!(due(&past) <= JobName::GO_ON.len());

    let store = &past.office.studio.store;
    store.let_go(HeldGoes::Out, past.office.now).unwrap();
    assert_eq!(past.held(), Held::default());
    assert!(due(&past) >= JobName::ALL.len() - JobName::GO_ON.len());
    let waits =
        "SELECT count(*) AS n FROM effects WHERE state = 'waiting' AND give_up_at > run_after";
    assert_eq!(past.count(waits), 4);
    // A campaign keeps its time.
    let later = "SELECT count(*) AS n FROM effects WHERE run_after = 4102444800000";
    assert_eq!(past.count(later), 1);
}

#[test]
fn messages_can_be_dropped_and_refunds_cannot() {
    let mut past = Past::new();
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    assert_eq!(past.refusal(&old, false), None);
    let store = &past.office.studio.store;
    store.let_go(HeldGoes::Away, past.office.now).unwrap();
    let state = |state: &str| {
        let sql = format!("SELECT count(*) AS n FROM effects WHERE state = '{state}'");
        past.count(Box::leak(sql.into_boxed_str()))
    };
    // The one that waited for a person before the backup still does, and a refund is never dropped.
    assert_eq!(
        (state("dropped"), state("waiting"), state("needs_person")),
        (3, 1, 1)
    );
}

#[test]
fn nobody_wakes_a_job_that_stands_still() {
    let mut past = Past::new();
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    assert_eq!(past.refusal(&old, false), None);
    let (store, now) = (&past.office.studio.store, past.office.now);
    store
        .change(&mut |repos| {
            for job in JobName::ALL {
                repos.jobs().wake(job, now)?;
                repos.jobs().hurry(job, now)?;
                repos.jobs().went_well(job, now, now)?;
                repos.jobs().failed(job, &"late", now)?;
            }
            Ok(Ending::Keep)
        })
        .unwrap();
    let still = "SELECT count(*) AS n FROM jobs WHERE next_at > 4102444800000";
    let others = JobName::ALL.len() - JobName::GO_ON.len();
    assert_eq!(past.count(still), i64::try_from(others).unwrap());
}

/// What happened between the backup and the restore.
const SINCE: &str = "
    UPDATE effects SET state = 'done' WHERE effect_id = 'e2';
    INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
      run_after, give_up_at, created_at)
    VALUES ('new', 'RemindOfVisit', '{}', 'background', 'remind', 'safe', 'l', 'done', 5, 6, 5);
    UPDATE report_emails SET sent_until = '2027-01-04';
    UPDATE passwords SET hash = 'new';
    DELETE FROM passkeys;
    UPDATE role_grants SET revoked_at = 7 WHERE role_grant_id = 'gone';
    UPDATE test_key SET key_hash = 'new';
    UPDATE old_answer_keys SET key_hash = 'new' WHERE key_hash = 'replaced';
    DELETE FROM old_answer_keys WHERE key_hash = 'ended';
    INSERT INTO kept_noes (kind, about, request_json, at)
    VALUES ('text', '+12025550103', '{}', 7);
    UPDATE memberships SET state = 'ended' WHERE membership_id = 'later';
    UPDATE billing_periods SET state = 'paid' WHERE membership_id = 'retried';
    INSERT INTO billing_periods (membership_id, period_from_on, period_until_on, number,
      amount_cents, state)
    VALUES ('due', '2027-01-07', '2027-02-07', 2, 9900, 'paid');
    UPDATE memberships SET next_bill_on = '2027-02-07' WHERE membership_id = 'due';";

const BEFORE: &str = "
    INSERT INTO report_emails VALUES
      ('per_00000000020000000000000000', 'week', NULL, '2026-12-28');
    INSERT INTO passwords VALUES ('per_00000000020000000000000000', 'old', 0)
      ON CONFLICT DO UPDATE SET hash = 'old';
    INSERT INTO passkeys VALUES ('stolen', 'per_00000000020000000000000000', '', 0, '', 0, NULL);
    INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
    VALUES ('gone', 'per_00000000020000000000000000', 'bookkeeper', 0);
    INSERT INTO test_key VALUES (1, 'old', 0);
    INSERT INTO imports (import_id, merchant_id, studio_id, source, future_uses, state, round,
      started_by, started_at)
    SELECT value, 'mer_00000000010000000000000000', 'stu_00000000010000000000000000', 'mindbody',
      'already_taken', iif(value = 'one', 'applied', 'undone'), 1,
      'per_00000000010000000000000000', 0
    FROM json_each('[\"one\", \"two\"]');
    INSERT INTO old_answer_keys (import_id, key_hash, made_at, made_by)
    VALUES ('one', 'replaced', 0, 'per_00000000010000000000000000'),
      ('two', 'ended', 0, 'per_00000000010000000000000000');";

fn with_a_past() -> (Past, Id<Backup>) {
    let mut past = Past::new();
    past.office.studio.script(MEMBERS);
    past.office.studio.script(BEFORE);
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    past.office.studio.script(SINCE);
    (past, old)
}

const STOLEN: &str = "SELECT count(*) AS n FROM passkeys WHERE credential_id = 'stolen'";
const STILL_IN: &str =
    "SELECT count(*) AS n FROM role_grants WHERE role_grant_id = 'gone' AND revoked_at IS NULL";
const OLD_KEYS: &str = "SELECT (SELECT count(*) FROM passwords WHERE hash = 'old')
    + (SELECT count(*) FROM test_key WHERE key_hash = 'old') AS n";

#[test]
fn what_was_sent_and_taken_away_since_stays_so() {
    let (past, old) = with_a_past();
    assert_eq!(past.refusal(&old, false), None);
    let gone = [STOLEN, STILL_IN, OLD_KEYS].map(|sql| past.count(sql));
    assert_eq!(gone, [0, 0, 0]);
    let sent = "SELECT count(*) AS n FROM effects WHERE state = 'done'
                AND effect_id IN ('e2', 'new')";
    assert_eq!(past.count(sent), 2);
    let numbers = "SELECT count(*) AS n FROM report_emails WHERE sent_until = '2027-01-04'";
    assert_eq!(past.count(numbers), 1);
    let keys = "SELECT count(*) AS n FROM old_answer_keys";
    assert_eq!(past.count(keys), 1);
    let new = "SELECT count(*) AS n FROM old_answer_keys WHERE key_hash = 'new'";
    assert_eq!(past.count(new), 1);
    // Whoever said it was told that it is done.
    assert_eq!(past.count("SELECT count(*) AS n FROM kept_noes"), 1);
}

/// Four bills are owed when the copy is made. For the last, a card is asked just then.
const BILLS: &str = "
    INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, channel, state, currency,
      subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents, created_at, version)
    SELECT 'bill' || value, 100 + value, 'mer_00000000010000000000000000',
      'stu_00000000010000000000000000', 'per_00000000020000000000000000', 'billing',
      'awaiting_payment', 'USD', 100, 0, 0, 0, 100, 0, 1
    FROM json_each('[1, 2, 3, 4]');
    INSERT INTO payments (payment_id, order_id, merchant_id, tender, amount_cents,
      platform_fee_base_cents, state, attempt, idempotency_key, created_at)
    VALUES ('asked', 'bill4', 'mer_00000000010000000000000000', 'card', 100, 0, 'processing', 1,
      'asked', 0);
    INSERT INTO sites (site_id, name, origins_json, returns_json, allows_json, created_at, version)
    VALUES ('site', 'Ours', '[]', '[]', '[]', 0, 1);
    INSERT INTO box_orders (order_id, credit_cents) VALUES ('bill1', 0);
    INSERT INTO box_bills (order_id, site_id, origin, ends_at, tries_before)
    VALUES ('bill1', 'site', 'https://example.com', 1, 0);";

#[test]
fn a_bill_that_was_paid_since_is_not_owed_again() {
    let mut past = Past::new();
    past.office.studio.script(BILLS);
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    past.office.studio.script(
        "UPDATE payments SET state = 'succeeded';
         UPDATE orders SET state = 'paid', paid_at = 1799416800000 WHERE order_id IN ('bill1', 'bill4');
         UPDATE orders SET state = 'void' WHERE order_id = 'bill2';",
    );
    assert_eq!(past.refusal(&old, false), None);
    let states = |state| past.office.studio.count(state);
    let gone =
        "SELECT count(*) AS n FROM orders WHERE state = 'void' AND order_id IN ('bill1', 'bill2')";
    assert_eq!(states(gone), 2);
    // The third is still owed. Stripe says of the fourth that it is paid.
    let owed = "SELECT count(*) AS n FROM orders WHERE state = 'awaiting_payment' AND order_id IN ('bill3', 'bill4')";
    assert_eq!(states(owed), 2);
    let boxes = "SELECT count(*) AS n FROM box_bills";
    assert_eq!(past.office.studio.count(boxes), 0);
}

#[test]
fn a_month_that_was_paid_since_is_not_charged_again() {
    let (past, old) = with_a_past();
    let done = past.try_to(&old, false).unwrap();
    let wanted = RestoreAnswer::Restored {
        memberships_held: 2,
        knows_today: true,
    };
    // The one that was billed since, and the one that has ended.
    assert_eq!(done, wanted);
    let next = "SELECT count(*) AS n FROM memberships
                WHERE membership_id = 'due' AND next_bill_on = '2027-02-07'";
    assert_eq!(past.count(next), 1);
    let paid = "SELECT count(*) AS n FROM billing_periods WHERE state = 'paid'";
    assert_eq!(past.count(paid), 3);
}

#[test]
fn when_today_cannot_be_read_every_membership_waits() {
    let (past, old) = with_a_past();
    past.office
        .studio
        .script("ALTER TABLE report_emails RENAME COLUMN sent_until TO other;");
    let done = past.try_to(&old, false).unwrap();
    let wanted = RestoreAnswer::Restored {
        memberships_held: 3,
        knows_today: false,
    };
    assert_eq!(done, wanted);
    let numbers = "SELECT count(*) AS n FROM report_emails WHERE sent_until = '2027-01-08'";
    assert_eq!(past.count(numbers), 1);
    assert_eq!(past.count("SELECT count(*) AS n FROM test_key"), 0);
}

#[test]
fn news_of_a_booking_is_told_with_the_email_that_is_held() {
    let mut past = Past::new();
    past.office.studio.script(
        r"INSERT INTO services VALUES
           ('svc', 'class', 'flow', '{}', 60, 10, 'in_person', NULL, NULL, 1);
         INSERT INTO sessions (session_id, studio_id, service_id, starts_at, ends_at, local_on,
           local_time, capacity, state, place, version)
         VALUES ('ses', 'stu_00000000010000000000000000', 'svc', 0, 1, '2027-01-12', '10:00', 10,
           'open', 'studio', 1);
         INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode, state, source,
           created_at, version)
         VALUES ('b2', 'ses', 'per_00000000020000000000000000', 'in_person', 'booked', 'client', 0, 1),
           ('b3', 'ses', 'per_00000000030000000000000000', 'in_person', 'booked', 'client', 0, 1);
         INSERT INTO booking_news (person_id, booking_id, audience, news, at)
         VALUES ('per_00000000020000000000000000', 'b2', 'client', 'booked', 4),
           ('per_00000000030000000000000000', 'b3', 'client', 'booked', 4);
         INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat, lane, state,
           run_after, give_up_at, created_at)
         SELECT 'n' || n, 'TellOfBookings',
           json_object('kind', 'TellOfBookings', 'about', 'per_000000000' || n || '0000000000000000'),
           'background', 'n' || n, 'safe', 'l' || n, 'waiting', 5, 6, 5
         FROM (SELECT 2 AS n UNION SELECT 3);",
    );
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    past.office
        .studio
        .script("UPDATE effects SET state = 'done' WHERE effect_id = 'n3';");
    assert_eq!(past.refusal(&old, false), None);
    // One email still has to go. The other went out, and its news with it.
    let told = "SELECT count(*) AS n FROM booking_news WHERE effect_id = 'n2'";
    let all = "SELECT count(*) AS n FROM booking_news";
    assert_eq!((past.count(told), past.count(all)), (1, 1));
}

#[test]
fn only_bills_that_may_have_been_charged_wait_for_a_person() {
    let mut past = Past::new();
    past.office.studio.script(MEMBERS);
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    let done = past.try_to(&old, false).unwrap();
    let wanted = RestoreAnswer::Restored {
        memberships_held: 2,
        knows_today: true,
    };
    assert_eq!(done, wanted);
    let held = "SELECT count(*) AS n FROM memberships WHERE billing_hold = 'staff'
                AND membership_id IN ('due', 'retried')";
    assert_eq!(past.count(held), 2);
    let tried = "SELECT count(*) AS n FROM billing_periods WHERE next_try_at IS NOT NULL";
    assert_eq!(past.count(tried), 0);
}

/// One is billed in the days between, one is tried again, one is billed later, and one has left.
const MEMBERS: &str = "
    INSERT INTO products VALUES ('p', 'mer_00000000010000000000000000', 'membership', '{}', '{}',
      'none', NULL, NULL, 1, 1, NULL);
    INSERT INTO memberships (membership_id, person_id, payer_id, product_id, merchant_id, studio_id,
      state, terms_json, anchor_day, started_on, next_bill_on, created_at, version)
    SELECT name, 'per_00000000020000000000000000', 'per_00000000020000000000000000', 'p',
      'mer_00000000010000000000000000', 'stu_00000000010000000000000000', state, '{}', 1,
      '2026-12-01', next, 0, 1
    FROM (SELECT 'due' AS name, 'active' AS state, '2027-01-07' AS next
      UNION ALL SELECT 'retried', 'active', '2027-02-01'
      UNION ALL SELECT 'later', 'active', '2027-02-01'
      UNION ALL SELECT 'left', 'ended', '2027-01-07');
    INSERT INTO billing_periods (membership_id, period_from_on, period_until_on, number,
      amount_cents, state, next_try_at)
    VALUES ('retried', '2027-01-01', '2027-02-01', 2, 9900, 'retrying', 1),
      ('later', '2027-01-01', '2027-02-01', 2, 9900, 'paid', NULL);";

#[test]
fn nothing_changes_when_a_backup_cannot_be_restored() {
    let mut past = Past::new();
    let old = past.back_up();
    past.go_to("2027-01-08T14:00:00Z");
    let before = past.count(PEOPLE);
    let missing = past.refusal(&id(7), false);
    assert_eq!(missing, Some(RestoreRefusal::NotThere));
    let stale = past.refusal(&old, true);
    assert_eq!(stale, Some(RestoreRefusal::NoFreshBackup));

    let forgetful = Past {
        forgets: true,
        ..past
    };
    assert_eq!(
        forgetful.refusal(&old, false),
        Some(RestoreRefusal::Different)
    );
    let past = Past {
        forgets: false,
        ..forgetful
    };
    past.shelf.fails_after.set(Some(3));
    let failed = past.try_to(&old, false);
    assert!(
        matches!(failed, Err(RestoreFault::Service(_))),
        "{failed:?}"
    );
    past.shelf.fails_after.set(None);
    assert_eq!(past.count(PEOPLE), before);
    assert_eq!(past.held(), Held::default());
}

/// The weekly trial is in the only empty database.
struct Busy;

#[async_trait::async_trait(?Send)]
impl TrialRestore for Busy {
    async fn run(&self, _: &Manifest) -> Result<Option<Found>, ServiceFault> {
        Err(ServiceFault {
            service: Service::TrialRestore,
            step: Step("trial_restore.run"),
            kind: FaultKind::RateLimited,
            status: Some(503),
            code: None,
            retry_after: None,
        })
    }
}

#[test]
fn it_says_so_when_a_trial_is_running() {
    let past = Past::new();
    let old = past.back_up();
    let store = &past.office.studio.store;
    let done = past.with(|tools, ask| {
        let tools = Tools {
            trial: &Busy,
            ..tools
        };
        let clock: &dyn Clock = &At(ask.now);
        let how = Restoring {
            needs_fresh: false,
            after_move: None,
            origin: "https://studio.example".to_owned(),
        };
        restore((tools, store), (&ask.secrets.root, clock), &old, how).now_or_never()
    });
    let why = RestoreRefusal::Running;
    assert_eq!(done.unwrap().unwrap(), RestoreAnswer::Refused { why });
}

#[test]
fn one_that_is_not_whole_or_not_ours_is_named_and_left_alone() {
    let past = Past::new();
    let old = past.back_up();

    let name = |part: &str| format!("backups/{old}/{part}");
    let manifest = past.shelf.kept.borrow_mut().remove(&name(MANIFEST));
    assert_eq!(past.refusal(&old, false), Some(RestoreRefusal::NotFinished));
    let can = || past.kept()[0].can;
    assert_eq!(can(), KeptState::NotFinished);
    let mut broken = manifest.unwrap();
    broken.pop();
    past.shelf.kept.borrow_mut().insert(name(MANIFEST), broken);
    assert_eq!(past.refusal(&old, false), Some(RestoreRefusal::NotOpen));
    assert_eq!(can(), KeptState::NotOpen);

    let newer = Manifest {
        form: openmind_core::backup::FORM,
        backup_id: old.clone(),
        schema_version: 9_999,
        parts: 1,
        tables: Vec::new(),
        until: None,
        is_rebuilt: false,
        company: None,
    };
    let root = secrets().root;
    let seal = Seal {
        root: &root,
        backup: &old,
    };
    let text = serde_json::to_vec(&newer).unwrap();
    let sealed = seal.close(MANIFEST, &text, [1; 24]).unwrap();
    past.shelf.kept.borrow_mut().insert(name(MANIFEST), sealed);
    assert_eq!(
        past.refusal(&old, false),
        Some(RestoreRefusal::NeedsNewerRelease)
    );
    assert_eq!(can(), KeptState::NeedsNewerRelease);
}

#[test]
fn the_bucket_alone_says_which_backups_there_are() {
    let mut past = Past::new();
    let old = past.back_up();
    past.go_to("2027-01-06T14:00:00Z");
    let newer = past.back_up();
    let ids: Vec<_> = past.kept().into_iter().map(|one| one.backup_id).collect();
    assert_eq!(ids, [newer, old]);
    // In these tests the ids count from the start of time.
    assert!(past.kept()[0].made_at > past.kept()[1].made_at);

    let put: Result<(), ServiceFault> = past
        .shelf
        .put("backups/something else/x", Vec::new())
        .now_or_never()
        .unwrap();
    put.unwrap();
    assert_eq!(past.kept().len(), 2);
    let blind = kept(&past.shelf, None, 1).now_or_never().unwrap().unwrap();
    assert!(blind.iter().all(|one| one.can == KeptState::NotOpen));
}

/// Its large tables are built beside the live ones and change hands by name.
#[test]
fn a_large_studio_comes_back_with_all_its_rows_and_rules() {
    let studio = super::holding::studio(1_000);
    let now = super::holding::now();
    let tables = [
        "people",
        "sessions",
        "bookings",
        "entitlement_uses",
        "journal_entries",
        "journal_lines",
        "payments",
        "past_visits",
    ];
    let held = |studio: &Studio| {
        let count = |table: &str| {
            let sql: &'static str = format!("SELECT count(*) AS n FROM {table}").leak();
            studio.count(sql)
        };
        tables.map(count)
    };
    let before = held(&studio);
    let copy = studio.copy(now);
    studio.script("DELETE FROM past_visits; UPDATE people SET given_name = 'Lost';");
    studio.put_back(&copy, now);
    assert_eq!(held(&studio), before);
    assert_eq!(
        studio.count("SELECT count(*) AS n FROM people WHERE given_name = 'Lost'"),
        0
    );
    while studio.store.clear_one().unwrap() {}
    for sql in [
        "SELECT count(*) AS n FROM pragma_foreign_key_check",
        "SELECT count(*) AS n FROM sqlite_master WHERE name GLOB '_next_*' OR name GLOB '_old_*'",
    ] {
        assert_eq!(studio.count(sql), 0, "{sql}");
    }
}
