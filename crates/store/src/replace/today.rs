//! What today's database knows, and an old copy must not bring back or do once more.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::two_texts;

use crate::level::{Turn, compare_books, level_books};
use crate::repos::SqlRepos;

mod access;
mod money;

/// Effects and bills older than this, counted from the copy, are not looked at.
const LOOKS_BACK_MS: i64 = 90 * 24 * 3_600_000;

/// A column that is read. `Text` and `Int` are how it is kept.
enum Column {
    Text(&'static str),
    Int(&'static str),
}
use Column::{Int, Text};

/// Rows that are read today and written into the copy, by each of the statements in turn.
struct Carry {
    read: &'static str,
    columns: &'static [Column],
    write: &'static [&'static str],
}

impl Carry {
    fn rows(&self, tx: &impl Sql, bounds: &[SqlValue; 2]) -> Result<Rows, DbFault> {
        self.each(tx, bounds, |row| row)
    }

    /// `?1` is long before the copy, for what may have changed since. `?2` is the copy itself, for
    /// what is only ever added.
    fn each<T>(
        &self,
        tx: &impl Sql,
        bounds: &[SqlValue; 2],
        take: impl Fn(Vec<SqlValue>) -> T,
    ) -> Result<Vec<T>, DbFault> {
        let count = match self.read {
            read if read.contains("?2") => 2,
            read if read.contains("?1") => 1,
            _ => 0,
        };
        let bound = bounds.get(..count).unwrap_or_default();
        tx.rows(self.read, bound, |row| {
            let values: Result<_, _> = self.columns.iter().map(|one| value(row, one)).collect();
            values.map(&take)
        })
    }

    fn put<'a>(
        &self,
        tx: &impl Sql,
        rows: impl IntoIterator<Item = &'a Vec<SqlValue>>,
    ) -> Result<(), DbFault> {
        for row in rows {
            for write in self.write {
                tx.run(write, row)?;
            }
        }
        Ok(())
    }
}

/// Who was joined into this person since, and is a record of their own again in the copy.
macro_rules! joined {
    ($id:literal) => {
        joined!($id, "joined")
    };
    ($id:literal, $name:literal) => {
        concat!(
            "(SELECT json_group_array(person_id) FROM people WHERE merged_into = ",
            $id,
            ") AS ",
            $name
        )
    };
}

/// The person in the copy: the same one, or else one of those who were joined into them.
macro_rules! whose {
    ($id:literal, $joined:literal) => {
        concat!(
            "coalesce((SELECT person_id FROM people WHERE person_id = ",
            $id,
            "), (SELECT min(person_id) FROM people
                 WHERE person_id IN (SELECT value FROM json_each(",
            $joined,
            "))))"
        )
    };
}
use {joined, whose};

const BACKUPS: Carry = Carry {
    read: "SELECT * FROM backups",
    columns: &[
        Text("backup_id"),
        Int("schema_version"),
        Text("state"),
        Int("size_bytes"),
        Text("manifest_json"),
        Text("trial"),
        Int("tried_at"),
        Int("started_at"),
    ],
    write: &[
        "INSERT INTO backups (backup_id, schema_version, state, size_bytes, manifest_json, trial,
           tried_at, started_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    ],
};

/// What was forgotten by an earlier restore is still not known.
const RESTORES: Carry = Carry {
    read: "SELECT * FROM restores",
    columns: &[Int("at"), Text("backup_id"), Text("newest_id")],
    write: &["INSERT INTO restores (at, backup_id, newest_id) VALUES (?1, ?2, ?3)"],
};

/// Who is not in the copy has nothing there that could be sent. Two records that were joined since
/// are two again in the copy, and the no counts for both.
const REFUSALS: Carry = Carry {
    read: "SELECT * FROM consents WHERE state = 'refused'
         UNION ALL SELECT p.person_id, c.channel, c.purpose, c.state, c.evidence, c.at
         FROM people AS p JOIN consents AS c ON c.person_id = p.merged_into
         WHERE c.state = 'refused'",
    columns: &[
        Text("person_id"),
        Text("channel"),
        Text("purpose"),
        Text("evidence"),
        Int("at"),
    ],
    write: &[
        "INSERT INTO consents (person_id, channel, purpose, state, evidence, at)
         SELECT ?1, ?2, ?3, 'refused', ?4, ?5
         WHERE EXISTS (SELECT 1 FROM people WHERE person_id = ?1)
         ON CONFLICT DO UPDATE SET state = 'refused', evidence = ?4, at = ?5",
    ],
};

/// Such as "do not ask me to come back".
const WISHES: Carry = Carry {
    read: "SELECT person_id, what, staff_reason, set_by, at FROM message_wishes
         UNION ALL SELECT p.person_id, w.what, w.staff_reason, w.set_by, w.at
         FROM people AS p JOIN message_wishes AS w ON w.person_id = p.merged_into",
    columns: &[
        Text("person_id"),
        Text("what"),
        Text("staff_reason"),
        Text("set_by"),
        Int("at"),
    ],
    write: &[
        "INSERT INTO message_wishes (person_id, what, staff_reason, set_by, at)
         SELECT ?1, ?2, ?3, (SELECT person_id FROM people WHERE person_id = ?4), ?5
         WHERE EXISTS (SELECT 1 FROM people WHERE person_id = ?1)
         ON CONFLICT DO NOTHING",
    ],
};

/// The emails that send themselves are planned from who is owed one. These went out already.
const AUTO_EMAILS: Carry = Carry {
    read: "SELECT * FROM auto_email_people WHERE state <> 'queued'",
    columns: &[
        Text("auto_email_id"),
        Text("studio_id"),
        Text("person_id"),
        Text("occasion"),
        Text("entitlement_id"),
        Text("once_key"),
        Text("state"),
        Text("on_day"),
        Int("first_sent_at"),
        Int("created_at"),
        Int("settled_at"),
    ],
    write: &[
        "INSERT INTO auto_email_people (auto_email_id, studio_id, person_id, occasion,
           entitlement_id, once_key, state, on_day, first_sent_at, created_at, settled_at)
         SELECT ?1, ?2, ?3, ?4,
           (SELECT entitlement_id FROM entitlements WHERE entitlement_id = ?5),
           ?6, ?7, ?8, ?9, ?10, ?11
         WHERE EXISTS (SELECT 1 FROM people WHERE person_id = ?3)
           AND EXISTS (SELECT 1 FROM studios WHERE studio_id = ?2)
         ON CONFLICT DO UPDATE SET state = ?7, first_sent_at = ?9, settled_at = ?11",
    ],
};

/// What one of them offered can be taken once more, because what it gave is not in the copy.
const PROMISES: Carry = Carry {
    read: "SELECT * FROM auto_email_promises",
    columns: &[Text("auto_email_id"), Text("product_id"), Int("more_days")],
    write: &[
        "INSERT INTO auto_email_promises (auto_email_id, product_id, more_days)
         SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM auto_email_people WHERE auto_email_id = ?1)
           AND (?2 IS NULL OR EXISTS (SELECT 1 FROM products WHERE product_id = ?2))
         ON CONFLICT DO NOTHING",
    ],
};

/// One that was turned off since stays off.
const AUTO_EMAILS_OFF: Carry = Carry {
    read: "SELECT studio_id, occasion FROM auto_emails WHERE is_on = 0",
    columns: &[Text("studio_id"), Text("occasion")],
    write: &["UPDATE auto_emails SET is_on = 0, version = version + 1
         WHERE studio_id = ?1 AND occasion = ?2 AND is_on = 1"],
};

/// A studio that has since shut out clients with an old browser still does.
const OLDER_BROWSERS: Carry = Carry {
    read: "SELECT clients FROM older_browsers WHERE clients = 'refuse'",
    columns: &[Text("clients")],
    write: &["INSERT INTO older_browsers (one, clients) VALUES (1, ?1)
         ON CONFLICT DO UPDATE SET clients = excluded.clients"],
};

/// Another company that was disconnected since stays so. Its keys are kept only where they are still
/// needed to end it over there.
const DISCONNECTED: Carry = Carry {
    read: "SELECT connection_id, credentials_sealed IS NOT NULL AS has_keys FROM connections
         WHERE state = 'removed'",
    columns: &[Text("connection_id"), Int("has_keys")],
    write: &["UPDATE connections SET state = 'removed',
           credentials_sealed = iif(?2, credentials_sealed, NULL)
         WHERE connection_id = ?1"],
};

const RETURNED: Carry = Carry {
    read: "SELECT * FROM returned_mail",
    columns: &[Text("address"), Int("since")],
    write: &["INSERT INTO returned_mail (address, since) VALUES (?1, ?2) ON CONFLICT DO NOTHING"],
};

/// For many people at once.
macro_rules! clear_for {
    ($table:literal) => {
        clear_for!($table, "person_id")
    };
    ($table:literal, $person:literal) => {
        two_texts!(
            sqlite: concat!(
                "DELETE FROM ", $table, " WHERE ", $person, " IN (SELECT value FROM json_each(?1))"
            ),
            postgres: concat!(
                "DELETE FROM ", $table, " WHERE ", $person,
                " IN (SELECT json_array_elements_text(?1::json))"
            ),
        )
    };
}

/// How each person signs in is as today: a key of a stolen phone stays away. This comes first and
/// clears it, and the next ones write it.
/// Not of who was erased: what the copy has under their addresses is found by those at the end.
/// Everyone waits meanwhile, so about a thousandth of the people goes at once.
const PEOPLE: Carry = Carry {
    read: two_texts!(
        sqlite: "SELECT json_group_array(person_id) AS people FROM people
                 WHERE person_id NOT IN (SELECT person_id FROM erasures)
                 GROUP BY substr(person_id, 29, 2)",
        postgres: "SELECT json_agg(person_id) AS people FROM people
                   WHERE person_id NOT IN (SELECT person_id FROM erasures)
                   GROUP BY substr(person_id, 29, 2)",
    ),
    columns: &[Text("people")],
    write: &[
        clear_for!("passwords"),
        clear_for!("passkeys"),
        clear_for!("authenticators"),
        clear_for!("recovery_codes"),
        clear_for!("outside_identities"),
        clear_for!("sign_in_blocks"),
        clear_for!("contact_points"),
        clear_for!("guardianships", "guardian_id"),
    ],
};

/// Who is kept out today stays out, and who may come again stays let in.
const BLOCKS: Carry = Carry {
    // Whoever is kept out was perhaps joined since, and is two people again in the backup.
    read: "SELECT * FROM sign_in_blocks
         UNION ALL SELECT p.person_id, b.reason, b.blocked_by, b.blocked_at
         FROM people AS p JOIN sign_in_blocks AS b ON b.person_id = p.merged_into",
    columns: &[
        Text("person_id"),
        Text("reason"),
        Text("blocked_by"),
        Int("blocked_at"),
    ],
    write: &[
        "INSERT INTO sign_in_blocks (person_id, reason, blocked_by, blocked_at)
         SELECT ?1, ?2, (SELECT person_id FROM people WHERE person_id = ?3), ?4
         WHERE EXISTS (SELECT 1 FROM people WHERE person_id = ?1)
         ON CONFLICT DO UPDATE SET reason = ?2, blocked_by = excluded.blocked_by, blocked_at = ?4",
    ],
};

const PASSWORDS: Carry = Carry {
    read: "SELECT * FROM passwords",
    columns: &[Text("person_id"), Text("hash"), Int("changed_at")],
    write: &["INSERT INTO passwords (person_id, hash, changed_at)
         SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM people WHERE person_id = ?1)"],
};

const PASSKEYS: Carry = Carry {
    read: "SELECT * FROM passkeys",
    columns: &[
        Text("person_id"),
        Text("credential_id"),
        Text("public_key"),
        Int("sign_count"),
        Text("label"),
        Int("created_at"),
        Int("last_used_at"),
    ],
    write: &[
        "INSERT INTO passkeys (person_id, credential_id, public_key, sign_count, label, created_at,
           last_used_at)
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7
         WHERE EXISTS (SELECT 1 FROM people WHERE person_id = ?1)",
    ],
};

const AUTHENTICATORS: Carry = Carry {
    read: "SELECT * FROM authenticators",
    columns: &[
        Text("person_id"),
        Text("secret_sealed"),
        Int("last_step"),
        Int("confirmed_at"),
    ],
    write: &[
        "INSERT INTO authenticators (person_id, secret_sealed, last_step, confirmed_at)
         SELECT ?1, ?2, ?3, ?4 WHERE EXISTS (SELECT 1 FROM people WHERE person_id = ?1)",
    ],
};

const RECOVERY_CODES: Carry = Carry {
    read: "SELECT * FROM recovery_codes",
    columns: &[Text("person_id"), Text("code_hash"), Int("used_at")],
    write: &["INSERT INTO recovery_codes (person_id, code_hash, used_at)
         SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM people WHERE person_id = ?1)"],
};

const OUTSIDE_IDENTITIES: Carry = Carry {
    read: "SELECT * FROM outside_identities",
    columns: &[
        Text("person_id"),
        Text("provider"),
        Text("subject"),
        Int("added_at"),
    ],
    write: &[
        "INSERT INTO outside_identities (person_id, provider, subject, added_at)
         SELECT ?1, ?2, ?3, ?4 WHERE EXISTS (SELECT 1 FROM people WHERE person_id = ?1)",
    ],
};

/// Who has left the team does not come back.
const ROLES: Carry = Carry {
    read: "SELECT role_grant_id, revoked_at FROM role_grants WHERE revoked_at IS NOT NULL",
    columns: &[Text("role_grant_id"), Int("revoked_at")],
    write: &[
        "UPDATE role_grants SET revoked_at = ?2 WHERE role_grant_id = ?1 AND revoked_at IS NULL",
    ],
};

const SITE_KEYS: Carry = Carry {
    read: "SELECT site_key_id, ended_at FROM site_keys WHERE ended_at IS NOT NULL",
    columns: &[Text("site_key_id"), Int("ended_at")],
    write: &["UPDATE site_keys SET ended_at = ?2 WHERE site_key_id = ?1 AND ended_at IS NULL"],
};

const TEST_KEY: Carry = Carry {
    read: "SELECT key_hash, made_at FROM test_key",
    columns: &[Text("key_hash"), Int("made_at")],
    write: &["INSERT INTO test_key (only_one, key_hash, made_at) VALUES (1, ?1, ?2)"],
};

/// Who said no to an email since does not get it again.
const BOARD_EMAILS: Carry = Carry {
    read: "SELECT person_id, own, team FROM board_emails",
    columns: &[Text("person_id"), Int("own"), Int("team")],
    write: &["INSERT INTO board_emails (person_id, own, team)
         SELECT person_id, ?2, ?3 FROM people WHERE person_id = ?1
         ON CONFLICT (person_id) DO UPDATE SET own = excluded.own, team = excluded.team"],
};

/// Beside the keys of the copy that are taken away: one that was ended or replaced since stays so.
const ANSWER_KEYS: Carry = Carry {
    read: "SELECT * FROM old_answer_keys",
    columns: &[
        Text("import_id"),
        Text("key_hash"),
        Int("made_at"),
        Text("made_by"),
        Int("last_at"),
        Int("skipped"),
        Int("unknown"),
    ],
    write: &[
        "INSERT INTO old_answer_keys (import_id, key_hash, made_at, made_by, last_at, skipped,
           unknown)
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7
         WHERE EXISTS (SELECT 1 FROM imports WHERE import_id = ?1)
           AND EXISTS (SELECT 1 FROM people WHERE person_id = ?4)",
    ],
};

/// Who said no while this instance was shut was told that it is done. The next alarm does it.
const KEPT_NOES: Carry = Carry {
    read: "SELECT * FROM kept_noes",
    columns: &[Text("kind"), Text("about"), Text("request_json"), Int("at")],
    write: &[
        "INSERT INTO kept_noes (kind, about, request_json, at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT DO NOTHING",
    ],
};

const NUMBERS: Carry = Carry {
    read: "SELECT person_id, sent_until FROM report_emails",
    columns: &[Text("person_id"), Text("sent_until")],
    write: &["UPDATE report_emails SET sent_until = max(sent_until, ?2) WHERE person_id = ?1"],
};

/// Where each webinar stands. One that was moved, called off or held since is not planned once more,
/// and its room is still closed and forgotten in time.
const WEBINARS: Carry = Carry {
    read: "SELECT * FROM live_events",
    columns: &[
        Text("live_event_id"),
        Int("starts_at"),
        Int("ends_at"),
        Int("stopped_at"),
        Text("place_ref"),
        Text("room_ref"),
        Int("host_seen_at"),
        Int("closed_at"),
        Int("counted_at"),
        Text("totals_json"),
        Int("forgotten_at"),
        Int("guest_seen_at"),
        Text("language"),
        Text("elsewhere"),
        Int("version"),
    ],
    write: &[
        "UPDATE live_events SET starts_at = ?2, ends_at = ?3, stopped_at = ?4, place_ref = ?5,
           room_ref = ?6, host_seen_at = ?7, closed_at = ?8, counted_at = ?9, totals_json = ?10,
           forgotten_at = ?11, guest_seen_at = ?12, language = ?13, elsewhere = ?14,
           version = max(version, ?15) + 1
         WHERE live_event_id = ?1",
    ],
};

const FORGOTTEN_GUESTS: Carry = Carry {
    read: "SELECT live_event_id FROM live_events WHERE forgotten_at IS NOT NULL",
    columns: &[Text("live_event_id")],
    write: &["DELETE FROM live_guests WHERE live_event_id = ?1"],
};

/// Whoever said since that they can't come hears no more of it. What they got since is not in
/// the copy, so they can ask for it again.
const GUESTS: Carry = Carry {
    read: "SELECT live_guest_id, stopped_at, opened_at, minutes, links_sent,
           coalesce(claim, 'asked') <> 'asked' AS had_answer FROM live_guests",
    columns: &[
        Text("live_guest_id"),
        Int("stopped_at"),
        Int("opened_at"),
        Int("minutes"),
        Int("links_sent"),
        Int("had_answer"),
    ],
    write: &[
        "UPDATE live_guests SET stopped_at = ?2, opened_at = ?3, minutes = ?4,
           links_sent = ?5,
           claimed_at = iif(?6 AND claim = 'asked', NULL, claimed_at),
           claim = iif(?6 AND claim = 'asked', NULL, claim)
         WHERE live_guest_id = ?1",
    ],
};

/// How far each video has got. One that was deleted since stays so, and nobody watches one again whom
/// staff took off it.
const VIDEOS: Carry = Carry {
    read: "SELECT video_id, state, access, percent, seconds, player FROM videos",
    columns: &[
        Text("video_id"),
        Text("state"),
        Text("access"),
        Int("percent"),
        Int("seconds"),
        Text("player"),
    ],
    write: &[
        "UPDATE videos SET state = ?2, access = ?3, percent = ?4, seconds = ?5,
           player = ?6, version = version + 1
         WHERE video_id = ?1",
    ],
};

const NOBODY_WATCHES: Carry = Carry {
    read: "SELECT video_id FROM videos",
    columns: &[Text("video_id")],
    write: &[
        "DELETE FROM video_products WHERE video_id = ?1",
        "DELETE FROM video_people WHERE video_id = ?1",
    ],
};

const WATCH_WITH: Carry = Carry {
    read: "SELECT video_id, product_id FROM video_products",
    columns: &[Text("video_id"), Text("product_id")],
    write: &["INSERT INTO video_products (video_id, product_id)
         SELECT ?1, ?2 WHERE EXISTS (SELECT 1 FROM videos WHERE video_id = ?1)
           AND EXISTS (SELECT 1 FROM products WHERE product_id = ?2)"],
};

const WATCH_BY_NAME: Carry = Carry {
    read: "SELECT video_id, person_id FROM video_people",
    columns: &[Text("video_id"), Text("person_id")],
    write: &["INSERT INTO video_people (video_id, person_id)
         SELECT ?1, ?2 WHERE EXISTS (SELECT 1 FROM videos WHERE video_id = ?1)
           AND EXISTS (SELECT 1 FROM people WHERE person_id = ?2)"],
};

/// What is done, or still to do, for webinars and videos. Each looks again whether it is wanted.
const LIVE_WORK: Carry = Carry {
    read: "SELECT * FROM effects
         WHERE created_at >= ?1 AND (
           (kind IN ('TendLiveRoom', 'FollowVideo', 'RemoveVideo')
             AND state IN ('waiting', 'done', 'dropped', 'failed'))
           OR (kind = 'SendLive' AND state = 'waiting'))",
    columns: MESSAGES.columns,
    write: MESSAGES.write,
};

/// Messages that went out, or that nobody wanted any more. Those that a job would plan again are
/// known by their key. A campaign is not among them, because the copy may be in the middle of one, and
/// neither is what a server of the studio's was told.
const MESSAGES: Carry = Carry {
    read: "SELECT * FROM effects
         WHERE state IN ('done', 'dropped', 'failed') AND created_at >= ?1
           AND (kind GLOB 'Send*' OR kind GLOB 'Tell*' OR kind GLOB 'Remind*')
           AND kind NOT IN ('SendCampaign', 'TellServer')",
    columns: &[
        Text("effect_id"),
        Text("state"),
        Text("kind"),
        Text("effect_json"),
        Text("class"),
        Text("once_key"),
        Text("repeat"),
        Text("lane"),
        Int("run_after"),
        Int("give_up_at"),
        Int("created_at"),
    ],
    write: &[
        "INSERT INTO effects (effect_id, state, kind, effect_json, class, once_key, repeat, lane,
           run_after, give_up_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT DO UPDATE SET state = ?2, lease_until = NULL
           WHERE state IN ('waiting', 'running', 'uncertain', 'needs_person')",
    ],
};

/// A membership that is not as it was then waits for a person.
const MEMBERSHIPS: Carry = Carry {
    read: "SELECT * FROM memberships",
    columns: &[
        Text("membership_id"),
        Text("state"),
        Text("next_bill_on"),
        Text("end_on"),
        Text("billing_hold"),
    ],
    write: &[
        "UPDATE memberships SET billing_hold = 'staff', version = version + 1
         WHERE membership_id = ?1 AND state <> 'ended' AND billing_hold IS NOT 'staff'
           AND (state <> ?2 OR next_bill_on <> ?3 OR end_on IS NOT ?4 OR billing_hold IS NOT ?5)",
    ],
};

/// A period that was paid since is written down as paid, so that nobody is charged for it again.
/// Of the money the copy knows nothing, so the amount is 0.
const PERIODS: Carry = Carry {
    read: "SELECT * FROM billing_periods
         WHERE state IN ('paid', 'waived') AND period_until_on >= date(?1 / 1000, 'unixepoch')
         ORDER BY membership_id, period_from_on",
    columns: &[
        Text("membership_id"),
        Text("period_from_on"),
        Text("period_until_on"),
        Int("number"),
        Text("state"),
    ],
    write: &[
        "UPDATE billing_periods SET state = ?5, next_try_at = NULL
         WHERE membership_id = ?1 AND period_from_on = ?2 AND state IN ('due', 'retrying')",
        "INSERT INTO billing_periods (membership_id, period_from_on, period_until_on, number,
           amount_cents, state)
         SELECT ?1, ?2, ?3, ?4, 0, ?5 FROM memberships
         WHERE membership_id = ?1 AND next_bill_on = ?2
         ON CONFLICT DO NOTHING",
        "UPDATE memberships SET next_bill_on = ?3, version = version + 1
         WHERE membership_id = ?1 AND next_bill_on = ?2 AND ?4 IS NOT NULL AND ?5 IS NOT NULL",
    ],
};

/// The order matters: people before how they sign in, memberships before their periods.
const CARRIES: [&Carry; 39] = [
    &BACKUPS,
    &RESTORES,
    &REFUSALS,
    &WISHES,
    &RETURNED,
    &PEOPLE,
    &BLOCKS,
    &PASSWORDS,
    &PASSKEYS,
    &AUTHENTICATORS,
    &RECOVERY_CODES,
    &OUTSIDE_IDENTITIES,
    &ROLES,
    &SITE_KEYS,
    &TEST_KEY,
    &ANSWER_KEYS,
    &KEPT_NOES,
    &NUMBERS,
    &BOARD_EMAILS,
    &AUTO_EMAILS,
    &PROMISES,
    &AUTO_EMAILS_OFF,
    &OLDER_BROWSERS,
    &DISCONNECTED,
    &WEBINARS,
    &FORGOTTEN_GUESTS,
    &GUESTS,
    &VIDEOS,
    &NOBODY_WATCHES,
    &WATCH_WITH,
    &WATCH_BY_NAME,
    &LIVE_WORK,
    &MESSAGES,
    &MEMBERSHIPS,
    &PERIODS,
    &BILLS,
    &ERASURES,
    &ERASED_MARKS,
    &ERASURE_ERRANDS,
];

/// A bill that was paid or let go since is let go in the copy, so that nobody pays it again. One
/// with a payment under way in the copy waits for the answer of Stripe, which says that it is paid.
const BILLS: Carry = Carry {
    read: "SELECT order_id FROM orders
         WHERE channel = 'billing' AND state NOT IN ('open', 'awaiting_payment')
           AND coalesce(paid_at, ?1) >= ?1",
    columns: &[Text("order_id")],
    write: &["UPDATE orders SET state = 'void', version = version + 1
         WHERE order_id = ?1 AND state = 'awaiting_payment' AND NOT EXISTS (
           SELECT 1 FROM payments AS p WHERE p.order_id = orders.order_id AND p.state IN
             ('starting', 'needs_client', 'processing', 'cancelling', 'uncertain'))"],
};

/// Who was erased stays erased. Its note in the bucket is written once more.
const ERASURES: Carry = Carry {
    read: "SELECT person_id, called, erased_at FROM erasures",
    columns: &[Text("person_id"), Text("called"), Int("erased_at")],
    write: &[
        "INSERT INTO erasures (person_id, called, erased_at) VALUES (?1, ?2, ?3)
         ON CONFLICT DO NOTHING",
    ],
};

const ERASED_MARKS: Carry = Carry {
    read: "SELECT mark, person_id FROM erased_marks",
    columns: &[Text("mark"), Text("person_id")],
    write: &["INSERT INTO erased_marks (mark, person_id) VALUES (?1, ?2) ON CONFLICT DO NOTHING"],
};

/// What other companies still have of them, and the files that wait to go.
const ERASURE_ERRANDS: Carry = Carry {
    read: "SELECT person_id, service, place, reference, made_at FROM erasure_errands",
    columns: &[
        Text("person_id"),
        Text("service"),
        Text("place"),
        Text("reference"),
        Int("made_at"),
    ],
    write: &[
        "INSERT INTO erasure_errands (person_id, service, place, reference, made_at)
         VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING",
    ],
};

/// Of these there are many, and the copy has nearly all of them as they are. For such a row their
/// statements would change nothing, and each of them takes its time while everyone waits.
const MANY: [&str; 3] = [MESSAGES.read, access::PAYERS.read, access::ARCHIVED.read];

fn all() -> impl Iterator<Item = &'static Carry> {
    let more = access::CARRIES.iter().chain(money::CARRIES);
    CARRIES.iter().chain(more).copied()
}

type Rows = Vec<Vec<SqlValue>>;

pub(super) struct Today {
    company: String,
    bounds: [SqlValue; 2],
    rows: Vec<Rows>,
}

fn value(row: &dyn Row, column: &Column) -> Result<SqlValue, DbFault> {
    match *column {
        Text(name) => Ok(row.maybe_text(name)?.as_deref().into()),
        Int(name) => Ok(row.maybe_int(name)?.into()),
    }
}

fn company(tx: &impl Sql) -> Result<Option<String>, DbFault> {
    let found = tx.rows("SELECT company_id FROM company", &[], |row| {
        row.text("company_id")
    })?;
    Ok(found.into_iter().next())
}

/// The addresses of each person, in one text.
fn addresses(tx: &impl Sql) -> Result<BTreeMap<String, String>, DbFault> {
    let found = tx.rows(
        "SELECT person_id, group_concat(kind || ' ' || value, char(10) ORDER BY kind, value) AS all_of
         FROM contact_points GROUP BY person_id",
        &[],
        |row| Ok((row.text("person_id")?, row.text("all_of")?)),
    )?;
    Ok(found.into_iter().collect())
}

/// People are found by their addresses of today.
fn write_words(tx: &impl Sql, before: &BTreeMap<String, String>) -> Result<(), DbFault> {
    let after = addresses(tx)?;
    let repos = SqlRepos(tx);
    let ids: BTreeSet<_> = before.keys().chain(after.keys()).collect();
    let changed = ids
        .into_iter()
        .filter(|id| before.get(*id) != after.get(*id))
        // Someone who is hard to find is no reason to bring nothing back.
        .filter_map(|id| id.parse::<Id<Person>>().ok());
    for person in changed {
        match repos.keep_words(&person) {
            Err(DbFault::Corrupt { .. }) | Ok(()) => {}
            Err(other) => return Err(other),
        }
    }
    Ok(())
}

impl Today {
    /// `None` when this instance was not set up, so it knows nothing.
    pub(super) fn read(tx: &impl Sql, copy_made_at: i64) -> Result<Option<Self>, DbFault> {
        let Some(company) = company(tx)? else {
            return Ok(None);
        };
        let since = copy_made_at.saturating_sub(LOOKS_BACK_MS);
        let bounds: [SqlValue; 2] = [since.into(), copy_made_at.into()];
        let mut rows = Vec::new();
        for carry in all() {
            rows.push(carry.rows(tx, &bounds)?);
        }
        Ok(Some(Self {
            company,
            bounds,
            rows,
        }))
    }

    /// Those that the copy does not have. Its own are never all in memory.
    fn new_ones<'a>(
        &self,
        tx: &impl Sql,
        carry: &Carry,
        rows: &'a Rows,
    ) -> Result<Vec<&'a Vec<SqlValue>>, DbFault> {
        let places: BTreeMap<_, _> = rows.iter().zip(0_usize..).collect();
        let there = carry.each(tx, &self.bounds, |row| places.get(&row).copied())?;
        let there: BTreeSet<_> = there.into_iter().flatten().collect();
        let new = rows.iter().zip(0_usize..);
        let new = new.filter(|(_, place)| !there.contains(place));
        Ok(new.map(|(row, _)| row).collect())
    }

    /// `false` when the copy is of another company, so that nothing of today is about it.
    pub(super) fn put_into(&self, tx: &impl Sql, now: Timestamp) -> Result<bool, DbFault> {
        if company(tx)?.as_ref() != Some(&self.company) {
            return Ok(false);
        }
        let (people, books) = (addresses(tx)?, compare_books(tx)?);
        tx.run("DELETE FROM backups", &[])?;
        tx.run("DELETE FROM restores", &[])?;
        tx.run("DELETE FROM old_answer_keys", &[])?;
        for (carry, rows) in all().zip(&self.rows) {
            if MANY.contains(&carry.read) {
                carry.put(tx, self.new_ones(tx, carry, rows)?)?;
            } else {
                carry.put(tx, rows)?;
            }
        }
        write_words(tx, &people)?;
        level_books(tx, &books, (now, Turn::Carried))?;
        // It was no longer true when its time came. Its row would keep the next one away.
        tx.run(
            "DELETE FROM auto_email_people WHERE state = 'queued' AND auto_email_id IN (
               SELECT effect_json ->> '$.about' FROM effects
               WHERE kind = 'SendAutoEmail' AND state = 'dropped')",
            &[],
        )?;
        Ok(true)
    }
}
