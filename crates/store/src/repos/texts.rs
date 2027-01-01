//! Text messages: the accounts, what was sent, and who wants them.

use jiff::Timestamp;
use openmind_core::consent::Consent;
use openmind_core::contact::Phone;
use openmind_core::id::{EffectRow, Id, Merchant, Person};
use openmind_core::texting::TextState;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::texts::{TextAccountRow, TextPurpose, TextRepo, TextRow};

use super::SqlRepos;
use crate::columns::{at, chosen, first, number, parsed, time, word};

fn account(row: &dyn Row) -> Result<TextAccountRow, DbFault> {
    Ok(TextAccountRow {
        id: parsed(row, "connection_id")?,
        merchant: parsed(row, "merchant_id")?,
        account: row.text("outside_account")?,
        sealed: row.maybe_text("credentials_sealed")?,
        state: chosen(row, "state")?,
        registration: chosen(row, "registration")?,
        hears: row.int("hears")? == 1,
        checked_at: time(row, "checked_at")?,
        monthly_parts: number(row, "monthly_parts")?,
    })
}

fn text(row: &dyn Row) -> Result<TextRow, DbFault> {
    Ok(TextRow {
        effect: parsed(row, "effect_id")?,
        person: parsed(row, "person_id")?,
        merchant: parsed(row, "merchant_id")?,
        kind: chosen(row, "kind")?,
        month: row.text("month")?,
        parts: number(row, "parts")?,
        state: chosen(row, "state")?,
        outside_id: row.maybe_text("outside_id")?,
        at: time(row, "at")?,
    })
}

fn consent(row: &dyn Row) -> Result<Consent, DbFault> {
    Ok(Consent {
        state: chosen(row, "state")?,
        evidence: chosen(row, "evidence")?,
        at: time(row, "at")?,
    })
}

impl<S: Sql> TextRepo for SqlRepos<'_, S> {
    fn text_accounts(&self) -> Result<Vec<TextAccountRow>, DbFault> {
        self.0.rows(
            "SELECT connection_id, merchant_id, outside_account, credentials_sealed, state,
               registration, hears, checked_at, monthly_parts
             FROM connections JOIN text_accounts USING (connection_id)
             WHERE service = 'twilio' AND state <> 'removed' ORDER BY connection_id",
            &[],
            account,
        )
    }

    fn keep_text_account(&self, row: &TextAccountRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO connections (connection_id, service, merchant_id, outside_account,
               credentials_sealed, via, state, switches_json, created_at)
             VALUES (?, 'twilio', ?, ?, ?, 'key', ?, '{}', ?)
             ON CONFLICT (connection_id) DO UPDATE SET
               outside_account = excluded.outside_account,
               credentials_sealed = excluded.credentials_sealed, state = excluded.state",
            &[
                row.id.as_str().into(),
                row.merchant.as_str().into(),
                row.account.as_str().into(),
                row.sealed.as_deref().into(),
                word(&row.state)?,
                at(now),
            ],
        )?;
        self.0.run(
            "INSERT INTO text_accounts (connection_id, registration, hears, checked_at,
               monthly_parts)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (connection_id) DO UPDATE SET registration = excluded.registration,
               hears = excluded.hears, checked_at = excluded.checked_at,
               monthly_parts = excluded.monthly_parts",
            &[
                row.id.as_str().into(),
                word(&row.registration)?,
                i64::from(row.hears).into(),
                at(row.checked_at),
                i64::from(row.monthly_parts).into(),
            ],
        )?;
        Ok(())
    }

    fn last_limit(&self, merchant: &Id<Merchant>) -> Result<Option<u32>, DbFault> {
        let found = self.0.rows(
            "SELECT monthly_parts FROM connections JOIN text_accounts USING (connection_id)
             WHERE merchant_id = ? ORDER BY created_at DESC, connection_id DESC LIMIT 1",
            &[merchant.as_str().into()],
            |row| number(row, "monthly_parts"),
        )?;
        Ok(first(found))
    }

    fn text(&self, effect: &Id<EffectRow>) -> Result<Option<TextRow>, DbFault> {
        let found = self.0.rows(
            "SELECT effect_id, person_id, merchant_id, kind, month, parts, state, outside_id, at
             FROM texts WHERE effect_id = ?",
            &[effect.as_str().into()],
            text,
        )?;
        Ok(first(found))
    }

    fn keep_text(&self, row: &TextRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO texts (effect_id, person_id, merchant_id, kind, month, parts, state,
               outside_id, at)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9
             WHERE NOT EXISTS (SELECT 1 FROM erasures WHERE person_id = ?2)
             ON CONFLICT (effect_id) DO UPDATE SET state = excluded.state,
               outside_id = excluded.outside_id",
            &[
                row.effect.as_str().into(),
                row.person.as_str().into(),
                row.merchant.as_str().into(),
                word(&row.kind)?,
                row.month.as_str().into(),
                i64::from(row.parts).into(),
                word(&row.state)?,
                row.outside_id.as_deref().into(),
                at(row.at),
            ],
        )?;
        self.0.run(
            "INSERT INTO erasure_errands (person_id, service, place, reference, made_at)
             SELECT ?1, 'twilio', ?2, ?3, ?4
             WHERE ?3 IS NOT NULL AND EXISTS (SELECT 1 FROM erasures WHERE person_id = ?1)
             ON CONFLICT DO NOTHING",
            &[
                row.person.as_str().into(),
                row.merchant.as_str().into(),
                row.outside_id.as_deref().into(),
                at(row.at),
            ],
        )?;
        Ok(())
    }

    fn forget_text(&self, effect: &Id<EffectRow>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM texts WHERE effect_id = ?",
            &[effect.as_str().into()],
        )?;
        Ok(())
    }

    fn parts_in(&self, merchant: &Id<Merchant>, month: &str) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT coalesce(sum(parts), 0) AS n FROM texts
             WHERE merchant_id = ? AND month = ? AND state <> ?",
            &[
                merchant.as_str().into(),
                month.into(),
                word(&TextState::Refused)?,
            ],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn welcomes_since(&self, person: &Id<Person>, since: Timestamp) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM texts WHERE person_id = ? AND at >= ? AND kind = 'welcome'",
            &[person.as_str().into(), at(since)],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn was_texted(&self, person: &Id<Person>, since: Timestamp) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM texts WHERE person_id = ? AND at >= ? AND state = ? LIMIT 1",
            &[person.as_str().into(), at(since), word(&TextState::Sent)?],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn phone(&self, person: &Id<Person>) -> Result<Option<Phone>, DbFault> {
        let found = self.0.rows(
            "SELECT value FROM contact_points WHERE person_id = ? AND kind = 'phone'
             ORDER BY is_primary DESC, contact_point_id LIMIT 1",
            &[person.as_str().into()],
            |row| parsed(row, "value"),
        )?;
        Ok(first(found))
    }

    fn at_phone(&self, phone: &Phone) -> Result<Vec<Id<Person>>, DbFault> {
        // Not where it is an old number: nothing goes there, and the new one said nothing.
        self.0.rows(
            "SELECT person_id FROM contact_points AS mine
             WHERE kind = 'phone' AND value = ? AND contact_point_id = (
               SELECT contact_point_id FROM contact_points AS all_of_them
               WHERE all_of_them.person_id = mine.person_id AND all_of_them.kind = 'phone'
               ORDER BY is_primary DESC, contact_point_id LIMIT 1)
             ORDER BY person_id",
            &[phone.as_str().into()],
            |row| parsed(row, "person_id"),
        )
    }

    fn text_consent(
        &self,
        person: &Id<Person>,
        purpose: TextPurpose,
    ) -> Result<Option<Consent>, DbFault> {
        let found = self.0.rows(
            "SELECT state, evidence, at FROM consents
             WHERE person_id = ? AND channel = 'sms' AND purpose = ?",
            &[person.as_str().into(), word(&purpose)?],
            consent,
        )?;
        Ok(first(found))
    }

    fn set_text_consent(
        &self,
        person: &Id<Person>,
        purpose: TextPurpose,
        consent: &Consent,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO consents (person_id, channel, purpose, state, evidence, at)
             VALUES (?, 'sms', ?, ?, ?, ?)
             ON CONFLICT (person_id, channel, purpose) DO UPDATE SET
               state = excluded.state, evidence = excluded.evidence, at = excluded.at",
            &[
                person.as_str().into(),
                word(&purpose)?,
                word(&consent.state)?,
                word(&consent.evidence)?,
                at(consent.at),
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use openmind_core::id::{EffectRow, Id, Merchant, Person};
    use openmind_core::texting::{TextKind, TextState};
    use openmind_ports::database::{Database as _, DbFault, Sql as _};
    use openmind_ports::repos::Repos;
    use openmind_ports::repos::texts::TextRow;
    use openmind_testkit::sqlite::Sqlite;

    use crate::migrations::{ALL, migrate};
    use crate::repos::SqlRepos;

    const STORED: &str = "
INSERT INTO merchants VALUES
  ('mer_00000000010000000000000000', 'Harbour', 'USD', 'UTC', 'none', 'setup', NULL, 0);
INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at) VALUES
  ('per_00000000050000000000000000', 'Eve', 'Hill', 'erased', 0, 0),
  ('per_00000000060000000000000000', 'Flo', 'Ives', 'active', 0, 0);
INSERT INTO erasures (person_id, called, erased_at) VALUES
  ('per_00000000050000000000000000', 'Erased client', 0);
";

    fn row(effect: &str, person: &str, outside_id: Option<&str>) -> TextRow {
        TextRow {
            effect: effect.parse::<Id<EffectRow>>().unwrap(),
            person: person.parse::<Id<Person>>().unwrap(),
            merchant: "mer_00000000010000000000000000"
                .parse::<Id<Merchant>>()
                .unwrap(),
            kind: TextKind::Welcome,
            month: "2027-01".to_owned(),
            parts: 1,
            state: TextState::Sent,
            outside_id: outside_id.map(str::to_owned),
            at: "2027-01-05T14:00:00Z".parse().unwrap(),
        }
    }

    fn texts(database: &Sqlite) -> Vec<String> {
        database
            .look(|tx| {
                tx.rows(
                    "SELECT effect_id FROM texts ORDER BY effect_id",
                    &[],
                    |row| row.text("effect_id"),
                )
            })
            .unwrap()
    }

    fn errands(database: &Sqlite) -> Vec<(String, String, String, i64)> {
        database
            .look(|tx| {
                tx.rows(
                    "SELECT service, place, reference, made_at FROM erasure_errands",
                    &[],
                    |row| {
                        Ok((
                            row.text("service")?,
                            row.text("place")?,
                            row.text("reference")?,
                            row.int("made_at")?,
                        ))
                    },
                )
            })
            .unwrap()
    }

    #[test]
    fn a_text_for_an_erased_person_leaves_an_errand_instead() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, jiff::Timestamp::UNIX_EPOCH).unwrap();
        database.transact(|tx| tx.script(STORED)).unwrap();
        let erased = row(
            "eff_00000000950000000000000000",
            "per_00000000050000000000000000",
            Some("SM1"),
        );
        let unset = row(
            "eff_00000000960000000000000000",
            "per_00000000050000000000000000",
            None,
        );
        let alive = row(
            "eff_00000000970000000000000000",
            "per_00000000060000000000000000",
            Some("SM2"),
        );
        database
            .transact(|tx| {
                let repos = SqlRepos(tx);
                repos.texts().keep_text(&erased)?;
                repos.texts().keep_text(&unset)?;
                repos.texts().keep_text(&alive)?;
                Ok::<(), DbFault>(())
            })
            .unwrap();
        assert_eq!(texts(&database), ["eff_00000000970000000000000000"]);
        assert_eq!(
            errands(&database),
            [(
                "twilio".to_owned(),
                "mer_00000000010000000000000000".to_owned(),
                "SM1".to_owned(),
                1_799_157_600_000_i64,
            )]
        );
    }
}
