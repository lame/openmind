//! What today's database knows, and an old copy must not bring back or do once more.

use openmind_ports::database::{DbFault, Row, Sql, SqlValue};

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
    fn put(&self, tx: &impl Sql, rows: &Rows) -> Result<(), DbFault> {
        for row in rows {
            for write in self.write {
                tx.run(write, row)?;
            }
        }
        Ok(())
    }
}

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

/// Who is not in the copy has nothing there that could be sent.
const REFUSALS: Carry = Carry {
    read: "SELECT * FROM consents WHERE state = 'refused'",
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

const RETURNED: Carry = Carry {
    read: "SELECT * FROM returned_mail",
    columns: &[Text("address"), Int("since")],
    write: &["INSERT INTO returned_mail (address, since) VALUES (?1, ?2) ON CONFLICT DO NOTHING"],
};

/// How each person signs in is as today: a key of a stolen phone stays away. This comes first and
/// clears it, and the next ones write it.
const PEOPLE: Carry = Carry {
    read: "SELECT person_id FROM people",
    columns: &[Text("person_id")],
    write: &[
        "DELETE FROM passwords WHERE person_id = ?1",
        "DELETE FROM passkeys WHERE person_id = ?1",
        "DELETE FROM authenticators WHERE person_id = ?1",
        "DELETE FROM recovery_codes WHERE person_id = ?1",
        "DELETE FROM outside_identities WHERE person_id = ?1",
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

const NUMBERS: Carry = Carry {
    read: "SELECT person_id, sent_until FROM report_emails",
    columns: &[Text("person_id"), Text("sent_until")],
    write: &["UPDATE report_emails SET sent_until = max(sent_until, ?2) WHERE person_id = ?1"],
};

/// Messages that went out, or that nobody wanted any more. Those that a job would plan again are
/// known by their key. A campaign is not among them, because the copy may be in the middle of one.
const MESSAGES: Carry = Carry {
    read: "SELECT * FROM effects
         WHERE state IN ('done', 'dropped', 'failed') AND created_at >= ?1
           AND (kind GLOB 'Send*' OR kind GLOB 'Tell*' OR kind GLOB 'Remind*')
           AND kind <> 'SendCampaign'",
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
           WHERE state IN ('waiting', 'running', 'uncertain')",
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
const CARRIES: [&Carry; 16] = [
    &BACKUPS,
    &REFUSALS,
    &RETURNED,
    &PEOPLE,
    &PASSWORDS,
    &PASSKEYS,
    &AUTHENTICATORS,
    &RECOVERY_CODES,
    &OUTSIDE_IDENTITIES,
    &ROLES,
    &SITE_KEYS,
    &TEST_KEY,
    &NUMBERS,
    &MESSAGES,
    &MEMBERSHIPS,
    &PERIODS,
];

type Rows = Vec<Vec<SqlValue>>;

pub(super) struct Today {
    company: String,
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

impl Today {
    /// `None` when this instance was not set up, so it knows nothing.
    pub(super) fn read(tx: &impl Sql, copy_made_at: i64) -> Result<Option<Self>, DbFault> {
        let Some(company) = company(tx)? else {
            return Ok(None);
        };
        let since: SqlValue = copy_made_at.saturating_sub(LOOKS_BACK_MS).into();
        let mut rows = Vec::new();
        for carry in CARRIES {
            let bound = std::slice::from_ref(&since);
            let bound = if carry.read.contains("?1") {
                bound
            } else {
                &[]
            };
            rows.push(tx.rows(carry.read, bound, |row| {
                carry.columns.iter().map(|one| value(row, one)).collect()
            })?);
        }
        Ok(Some(Self { company, rows }))
    }

    /// `false` when the copy is of another company, so that nothing of today is about it.
    pub(super) fn put_into(&self, tx: &impl Sql) -> Result<bool, DbFault> {
        if company(tx)?.as_ref() != Some(&self.company) {
            return Ok(false);
        }
        tx.run("DELETE FROM backups", &[])?;
        for (carry, rows) in CARRIES.iter().zip(&self.rows) {
            carry.put(tx, rows)?;
        }
        Ok(true)
    }
}
