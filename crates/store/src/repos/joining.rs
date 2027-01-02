//! Two records of one person become one.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::joining::{Alike, Obstacle};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::joining::{DoubleRow, Holdings, JoiningRepo};

use super::SqlRepos;
use super::saved_cards::may_have_card;
use crate::columns::{at, first, marked, number, parsed, time};

/// Whether `$who` can come in by themselves. A password alone does not count: it goes with an email.
macro_rules! signs_in {
    ($who:literal) => {
        concat!(
            "(EXISTS (SELECT 1 FROM contact_points WHERE sign_in = 1 AND person_id = ",
            $who,
            ") OR EXISTS (SELECT 1 FROM passkeys WHERE person_id = ",
            $who,
            ") OR EXISTS (SELECT 1 FROM outside_identities WHERE person_id = ",
            $who,
            "))"
        )
    };
}

/// Whether one of these waits for a payment, a refund or a card.
macro_rules! under_way {
    ($who:literal) => {
        concat!(
            "(EXISTS (SELECT 1 FROM orders JOIN payments AS p USING (order_id)
       WHERE orders.buyer_id IN (",
            $who,
            ") AND (
         p.state IN ('starting', 'needs_client', 'processing', 'cancelling', 'uncertain')
         OR EXISTS (SELECT 1 FROM refunds AS r WHERE r.payment_id = p.payment_id
           AND r.state IN ('starting', 'processing', 'uncertain'))))
       OR EXISTS (SELECT 1 FROM merchants AS m CROSS JOIN people AS p
         CROSS JOIN effects AS e INDEXED BY effects_lane
           ON e.lane = 'cards:' || m.merchant_id || ':' || p.person_id
         WHERE p.person_id IN (",
            $who,
            ") AND e.state IN ('waiting', 'running')))"
        )
    };
}

const HOLDINGS: &str = concat!(
    "SELECT p.created_at, ",
    signs_in!("?1"),
    " AS signs_in,
       (SELECT count(*) FROM bookings AS b JOIN sessions AS s USING (session_id)
        WHERE b.person_id = ?1 AND s.ends_at > ?2
          AND b.state IN ('held', 'waitlisted', 'offered', 'booked')) AS coming,
       (SELECT count(*) FROM bookings WHERE person_id = ?1 AND state = 'attended')
         + (SELECT count(*) FROM past_visits WHERE person_id = ?1 AND outcome = 'attended') AS visits,
       (SELECT count(*) FROM entitlements
        WHERE person_id = ?1 AND state IN ('active', 'paused')) AS passes,
       (SELECT count(*) FROM memberships WHERE person_id = ?1 AND state <> 'ended') AS memberships,
       EXISTS (SELECT 1 FROM credit_moves WHERE person_id = ?1
         GROUP BY merchant_id HAVING sum(amount_cents) > 0) AS has_credit, ",
    may_have_card!("?1"),
    " AS has_card,
       EXISTS (SELECT 1 FROM form_answers WHERE person_id = ?1 OR signed_by = ?1) AS has_answers,
       EXISTS (SELECT 1 FROM guardianships WHERE guardian_id = ?1) AS looks_after
     FROM people AS p WHERE p.person_id = ?1"
);

const OBSTACLES: [(&str, Obstacle); 9] = [
    ("works_here", Obstacle::WorksHere),
    ("family", Obstacle::Family),
    ("both_sign_in", Obstacle::BothSignIn),
    ("same_membership", Obstacle::SameMembership),
    ("payment_under_way", Obstacle::PaymentUnderWay),
    ("same_session", Obstacle::SameSession),
    ("same_course", Obstacle::SameCourse),
    ("same_request", Obstacle::SameRequest),
    ("kept_out", Obstacle::KeptOut),
];

/// One column for each, because Cloudflare joins at most five selects in one statement.
const COMPARED: &str = concat!(
    "SELECT (EXISTS (SELECT 1 FROM role_grants WHERE person_id = ?2)
       OR EXISTS (SELECT 1 FROM staff_profiles WHERE person_id = ?2)
       OR EXISTS (SELECT 1 FROM session_staff WHERE person_id = ?2)
       OR EXISTS (SELECT 1 FROM appointment_staff WHERE person_id = ?2)
       OR EXISTS (SELECT 1 FROM service_teachers WHERE person_id = ?2)
       OR EXISTS (SELECT 1 FROM pay_agreements WHERE person_id = ?2)
       OR EXISTS (SELECT 1 FROM pay_extras WHERE person_id = ?2)) AS works_here,
       (EXISTS (SELECT 1 FROM guardianships
       WHERE (guardian_id = ?1 AND dependent_id = ?2) OR (guardian_id = ?2 AND dependent_id = ?1))) AS family,
       (",
    signs_in!("?1"),
    " AND ",
    signs_in!("?2"),
    ") AS both_sign_in,
       (EXISTS (SELECT 1 FROM memberships AS mine
       JOIN memberships AS theirs USING (product_id)
       WHERE mine.person_id = ?1 AND mine.state <> 'ended'
         AND theirs.person_id = ?2 AND theirs.state <> 'ended')) AS same_membership,
       ",
    under_way!("?1, ?2"),
    " AS payment_under_way,
       (EXISTS (SELECT 1 FROM bookings AS mine
       JOIN bookings AS theirs USING (session_id)
       WHERE mine.person_id = ?1 AND mine.state NOT IN ('cancelled', 'late_cancelled')
         AND theirs.person_id = ?2 AND theirs.state NOT IN ('cancelled', 'late_cancelled'))) AS same_session,
       (EXISTS (SELECT 1 FROM course_enrolments AS mine
       JOIN course_enrolments AS theirs USING (course_run_id)
       WHERE mine.person_id = ?1 AND mine.state <> 'cancelled'
         AND theirs.person_id = ?2 AND theirs.state <> 'cancelled')) AS same_course,
       (EXISTS (SELECT 1 FROM appointment_requests AS mine
       JOIN appointment_requests AS theirs USING (appointment_option_id, studio_id)
       WHERE mine.person_id = ?1 AND mine.state IN ('new', 'offered')
         AND theirs.person_id = ?2 AND theirs.state IN ('new', 'offered'))) AS same_request,
       (EXISTS (SELECT 1 FROM sign_in_blocks WHERE person_id IN (?1, ?2))
       AND EXISTS (SELECT 1 FROM role_grants WHERE person_id = ?1 AND revoked_at IS NULL)) AS kept_out"
);

/// What moves, in this order: ?1 stays, ?2 goes into it. Where only one of the two can stand, it
/// says which. Whatever a table keeps of `?2` as staff is no part of it, because nobody who works
/// here goes into another.
pub(super) const MOVES: &[&str] = &[
    "DELETE FROM desk_pins WHERE person_id = ?2 AND ?1 <> ?2",
    // Only one of them signs in, and with all that they have for it. What the other had left of an
    // earlier way in goes.
    concat!(
        "DELETE FROM passwords WHERE person_id = ?1 AND ",
        signs_in!("?2")
    ),
    concat!(
        "DELETE FROM authenticators WHERE person_id = ?1 AND ",
        signs_in!("?2")
    ),
    concat!(
        "DELETE FROM recovery_codes WHERE person_id = ?1 AND ",
        signs_in!("?2")
    ),
    concat!(
        "UPDATE passwords SET person_id = ?1 WHERE person_id = ?2 AND ",
        signs_in!("?2")
    ),
    concat!(
        "UPDATE authenticators SET person_id = ?1 WHERE person_id = ?2 AND ",
        signs_in!("?2")
    ),
    concat!(
        "UPDATE recovery_codes SET person_id = ?1 WHERE person_id = ?2 AND ",
        signs_in!("?2")
    ),
    "DELETE FROM passwords WHERE person_id = ?2",
    "DELETE FROM authenticators WHERE person_id = ?2",
    "DELETE FROM recovery_codes WHERE person_id = ?2",
    "UPDATE passkeys SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE outside_identities SET person_id = ?1 WHERE person_id = ?2",
    "DELETE FROM site_challenges WHERE person_id = ?2",
    "INSERT INTO video_people (video_id, person_id)
     SELECT video_id, ?1 FROM video_people WHERE person_id = ?2 ON CONFLICT DO NOTHING",
    "DELETE FROM video_people WHERE person_id = ?2",
    "UPDATE live_guests SET person_id = ?1 WHERE person_id = ?2",
    "INSERT INTO live_gifts (person_id, mailbox_hash, given_at)
     SELECT ?1, mailbox_hash, given_at FROM live_gifts WHERE person_id = ?2 ON CONFLICT DO NOTHING",
    "DELETE FROM live_gifts WHERE person_id = ?2",
    "DELETE FROM openid_codes WHERE person_id = ?2",
    // Whoever is kept out stays out, whichever record they had it on.
    "UPDATE OR IGNORE sign_in_blocks SET person_id = ?1 WHERE person_id = ?2",
    "DELETE FROM sign_in_blocks WHERE person_id = ?2",
    // An address that both have stands once: the row that signs in, or else the one that stays. The
    // main address stays the main one.
    "DELETE FROM contact_points AS theirs WHERE person_id = ?2 AND sign_in = 0 AND EXISTS (
       SELECT 1 FROM contact_points AS mine WHERE mine.person_id = ?1
         AND mine.kind = theirs.kind AND mine.value = theirs.value)",
    "UPDATE contact_points AS theirs SET is_primary = 0 WHERE person_id = ?2 AND EXISTS (
       SELECT 1 FROM contact_points AS mine WHERE mine.person_id = ?1
         AND mine.kind = theirs.kind AND mine.is_primary = 1)",
    "UPDATE contact_points AS theirs SET is_primary = 1 WHERE person_id = ?2 AND EXISTS (
       SELECT 1 FROM contact_points AS mine WHERE mine.person_id = ?1
         AND mine.kind = theirs.kind AND mine.value = theirs.value AND mine.is_primary = 1)",
    "DELETE FROM contact_points AS mine WHERE person_id = ?1 AND EXISTS (
       SELECT 1 FROM contact_points AS theirs WHERE theirs.person_id = ?2
         AND mine.kind = theirs.kind AND mine.value = theirs.value)",
    "UPDATE contact_points SET person_id = ?1, added_later = 1 WHERE person_id = ?2",
    // Any no stays a no, and one that they gave themselves stays theirs to take back.
    "INSERT INTO consents (person_id, channel, purpose, state, evidence, at)
     SELECT ?1, channel, purpose, state, evidence, at FROM consents WHERE person_id = ?2
     ON CONFLICT (person_id, channel, purpose) DO UPDATE SET
       state = excluded.state, evidence = excluded.evidence, at = excluded.at
     WHERE consents.state = 'unknown'
       OR (excluded.state = 'refused' AND (consents.state <> 'refused'
         OR consents.evidence IN ('staff', 'import')))",
    "DELETE FROM consents WHERE person_id = ?2",
    "UPDATE OR IGNORE guardianships SET guardian_id = ?1 WHERE guardian_id = ?2",
    "UPDATE OR IGNORE guardianships SET dependent_id = ?1 WHERE dependent_id = ?2",
    "DELETE FROM guardianships WHERE ?2 IN (guardian_id, dependent_id)",
    "UPDATE OR IGNORE person_tags SET person_id = ?1 WHERE person_id = ?2",
    "DELETE FROM person_tags WHERE person_id = ?2",
    "UPDATE OR IGNORE person_levels SET person_id = ?1 WHERE person_id = ?2",
    "DELETE FROM person_levels WHERE person_id = ?2",
    "UPDATE OR IGNORE reminder_wishes SET person_id = ?1 WHERE person_id = ?2",
    "DELETE FROM reminder_wishes WHERE person_id = ?2",
    "UPDATE OR IGNORE message_wishes SET person_id = ?1 WHERE person_id = ?2",
    "DELETE FROM message_wishes WHERE person_id = ?2",
    "INSERT INTO favorites (person_id, keys_json, changed_at)
     SELECT ?1, keys_json, changed_at FROM favorites WHERE person_id = ?2 ON CONFLICT DO NOTHING",
    "DELETE FROM favorites WHERE person_id = ?2 AND person_id <> ?1",
    "UPDATE message_wishes SET set_by = ?1 WHERE set_by = ?2",
    "UPDATE auto_email_people SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE OR IGNORE plan_arrivals SET person_id = ?1 WHERE person_id = ?2",
    "DELETE FROM plan_arrivals WHERE person_id = ?2",
    "UPDATE OR IGNORE campaign_people SET person_id = ?1 WHERE person_id = ?2",
    "DELETE FROM campaign_people WHERE person_id = ?2",
    // Each has a code that friends may still hold. Looking one up follows the pointer.
    "UPDATE OR IGNORE referral_codes SET person_id = ?1 WHERE person_id = ?2",
    // Nobody is thanked for bringing themselves.
    "UPDATE referrals SET state = 'refused' WHERE state = 'waiting'
       AND ((referrer_id = ?1 AND friend_id = ?2) OR (referrer_id = ?2 AND friend_id = ?1))",
    "UPDATE referrals SET referrer_id = ?1 WHERE referrer_id = ?2",
    "UPDATE referrals SET friend_id = ?1 WHERE friend_id = ?2",
    "UPDATE client_places SET person_id = ?1 WHERE person_id = ?2",
    // Whoever joins them has removed this one, if the other has a photo too.
    "UPDATE person_photos SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE files SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE notes SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE form_answers SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE form_answers SET signed_by = ?1 WHERE signed_by = ?2",
    "UPDATE course_enrolments SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE bookings SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE bookings SET booked_by = ?1 WHERE booked_by = ?2",
    "UPDATE fee_agreements SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE practice SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE texts SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE booking_news SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE appointment_requests SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE standing_appointments SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE entitlements SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE memberships SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE memberships SET payer_id = ?1 WHERE payer_id = ?2",
    "UPDATE orders SET buyer_id = ?1 WHERE buyer_id = ?2",
    "UPDATE order_lines SET for_person_id = ?1 WHERE for_person_id = ?2",
    "UPDATE discount_uses SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE credit_moves SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE gift_cards SET used_by_person_id = ?1 WHERE used_by_person_id = ?2",
    "UPDATE card_declines SET person_id = ?1 WHERE person_id = ?2",
    // No card goes along, so none of these can be used any more. Payments name them.
    "DELETE FROM payment_customers WHERE person_id = ?2",
    "UPDATE payment_methods SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE past_visits SET person_id = ?1 WHERE person_id = ?2",
    "UPDATE past_sales SET person_id = ?1 WHERE person_id = ?2",
    // The next round of an import finds the one that stays. Undoing the import leaves them, because
    // a part of them may never have come from there.
    "UPDATE import_rows SET our_id = ?1, made = 0 WHERE our_id IN (?1, ?2) AND part = 'people'",
    "DELETE FROM person_words WHERE person_id = ?2",
    "DELETE FROM people_apart WHERE ?2 IN (one_id, two_id)",
    "UPDATE people SET merged_into = ?1 WHERE merged_into = ?2",
    // What the one that stays does not say.
    "UPDATE people AS mine SET
       pronouns = coalesce(mine.pronouns, theirs.pronouns),
       born_on = coalesce(mine.born_on, theirs.born_on),
       locale = coalesce(mine.locale, theirs.locale),
       home_studio_id = coalesce(mine.home_studio_id, theirs.home_studio_id),
       created_at = min(mine.created_at, theirs.created_at),
       version = mine.version + 1
     FROM people AS theirs WHERE mine.person_id = ?1 AND theirs.person_id = ?2",
    "UPDATE people SET state = 'merged', merged_into = ?1, version = version + 1
     WHERE person_id = ?2",
];

macro_rules! doubles {
    ($pairs:literal) => {
        concat!(
            "SELECT DISTINCT mine.person_id AS one_id, theirs.person_id AS two_id FROM ",
            $pairs,
            " AND mine.state = 'active' AND theirs.state = 'active'
              AND NOT EXISTS (SELECT 1 FROM people_apart
                WHERE one_id = mine.person_id AND two_id = theirs.person_id)
              AND NOT EXISTS (SELECT 1 FROM guardianships
                WHERE guardian_id IN (mine.person_id, theirs.person_id)
                  AND dependent_id IN (mine.person_id, theirs.person_id))
              LIMIT ?"
        )
    };
}

/// The outer loop goes over a table once, and the inner one looks each up in an index.
const SAME_ADDRESS: &str = doubles!(
    "contact_points AS a
     CROSS JOIN contact_points AS b INDEXED BY contact_value
       ON b.kind = a.kind AND b.value = a.value AND b.person_id > a.person_id
     CROSS JOIN people AS mine ON mine.person_id = a.person_id
     CROSS JOIN people AS theirs ON theirs.person_id = b.person_id
     WHERE mine.given_name = theirs.given_name COLLATE NOCASE"
);
const SAME_NAME: &str = doubles!(
    "people AS mine
     CROSS JOIN people AS theirs INDEXED BY people_name
       ON theirs.family_name = mine.family_name COLLATE NOCASE
         AND theirs.given_name = mine.given_name COLLATE NOCASE
         AND theirs.person_id > mine.person_id
     WHERE mine.family_name <> ''
       AND coalesce(mine.born_on, theirs.born_on, '') = coalesce(theirs.born_on, mine.born_on, '')"
);

fn holdings(row: &dyn Row) -> Result<Holdings, DbFault> {
    Ok(Holdings {
        since: time(row, "created_at")?,
        signs_in: row.int("signs_in")? == 1,
        coming: number(row, "coming")?,
        visits: number(row, "visits")?,
        passes: number(row, "passes")?,
        memberships: number(row, "memberships")?,
        has_credit: row.int("has_credit")? == 1,
        has_card: row.int("has_card")? == 1,
        has_answers: row.int("has_answers")? == 1,
        looks_after: row.int("looks_after")? == 1,
    })
}

impl<S: Sql> JoiningRepo for SqlRepos<'_, S> {
    fn holdings(&self, person: &Id<Person>, now: Timestamp) -> Result<Holdings, DbFault> {
        let found = self
            .0
            .rows(HOLDINGS, &[person.as_str().into(), at(now)], holdings)?;
        first(found).ok_or(DbFault::Corrupt {
            column: "person_id",
        })
    }

    fn obstacles(&self, keep: &Id<Person>, other: &Id<Person>) -> Result<Vec<Obstacle>, DbFault> {
        let pair = [keep.as_str().into(), other.as_str().into()];
        let found = self
            .0
            .rows(COMPARED, &pair, |row| marked(row, &OBSTACLES))?;
        Ok(found.into_iter().flatten().collect())
    }

    fn has_joined(&self, person: &Id<Person>) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM people WHERE merged_into = ? LIMIT 1",
            &[person.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    fn is_paying(&self, person: &Id<Person>) -> Result<bool, DbFault> {
        let sql = concat!("SELECT 1 AS n WHERE ", under_way!("?1"));
        let found = self
            .0
            .rows(sql, &[person.as_str().into()], |row| row.int("n"))?;
        Ok(!found.is_empty())
    }

    fn join(&self, keep: &Id<Person>, other: &Id<Person>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE auth_sessions SET revoked_at = ? WHERE person_id = ? AND revoked_at IS NULL",
            &[at(now), other.as_str().into()],
        )?;
        self.end_other_turns(other, None, now)?;
        for step in MOVES {
            let pair = [keep.as_str().into(), other.as_str().into()];
            self.0.run(step, &pair)?;
        }
        self.keep_words(keep)
    }

    fn now_of(&self, person: &Id<Person>) -> Result<Id<Person>, DbFault> {
        let found = self.0.rows(
            "SELECT merged_into FROM people WHERE person_id = ? AND merged_into IS NOT NULL",
            &[person.as_str().into()],
            |row| parsed(row, "merged_into"),
        )?;
        Ok(first(found).unwrap_or_else(|| person.clone()))
    }

    fn all_of(&self, person: &Id<Person>) -> Result<Vec<Id<Person>>, DbFault> {
        let mut all = vec![person.clone()];
        all.extend(self.0.rows(
            "SELECT person_id FROM people WHERE merged_into = ? ORDER BY person_id",
            &[person.as_str().into()],
            |row| parsed(row, "person_id"),
        )?);
        Ok(all)
    }

    fn doubles(&self, alike: Alike, most: u32) -> Result<Vec<DoubleRow>, DbFault> {
        let sql = match alike {
            Alike::Address => SAME_ADDRESS,
            Alike::Name => SAME_NAME,
        };
        let pairs: Vec<(Id<Person>, Id<Person>)> =
            self.0.rows(sql, &[i64::from(most).into()], |row| {
                Ok((parsed(row, "one_id")?, parsed(row, "two_id")?))
            })?;
        let mut doubles = Vec::with_capacity(pairs.len());
        for (one, two) in pairs {
            let both = self.line_of(&one)?.zip(self.line_of(&two)?);
            doubles.extend(both.map(|(one, two)| DoubleRow { one, two, alike }));
        }
        Ok(doubles)
    }

    fn keep_apart(
        &self,
        (one, two): (&Id<Person>, &Id<Person>),
        by: &Id<Person>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO people_apart (one_id, two_id, said_by, said_at)
             VALUES (min(?1, ?2), max(?1, ?2), ?3, ?4) ON CONFLICT DO NOTHING",
            &[
                one.as_str().into(),
                two.as_str().into(),
                by.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use openmind_ports::database::{Database as _, Sql as _};
    use openmind_testkit::sqlite::Sqlite;

    use super::MOVES;
    use crate::migrations::{ALL, migrate};

    /// Columns that stay as they are: who of the staff did something, or signs in or works. Nobody
    /// who works here goes into another record, and the sign-ins of the one that goes have ended.
    const STAY: &str = "
        api_clients.created_by api_grants.person_id appointment_requests.instructor_id
        appointment_requests.offered_instructor_id appointment_staff.person_id
        auth_sessions.person_id auto_emails.approved_by book_closings.closed_by booking_rules.person_id
        campaigns.approved_by campaigns.author_id cash_counts.counted_by change_sets.decided_by
        board_emails.person_id change_sets.person_id connections.person_id desk_computers.added_by desk_turns.person_id credit_moves.by_person_id
        entitlement_uses.actor_id expenses.added_by expenses.removed_by exports.by_person_id flag_plans.decided_by flag_plans.made_by
        flag_settings.changed_by flag_triggers.made_by flags.keeper_id form_answers.noted_by
        hour_limits.person_id live_events.host_id live_events.made_by ideas.author_id import_names.decided_by imports.started_by
        notes.author_id old_answer_keys.made_by orders.sold_by pay_agreements.agreed_by pay_agreements.person_id
        pay_extras.added_by pay_extras.person_id pay_extras.removed_by pay_holds.held_by
        pay_holds.person_id pay_statements.paid_by pay_statements.person_id
        pay_statements.released_by people_apart.said_by person_levels.given_by
        person_tags.added_by practice.noted_by projects.led_by refunds.by_person_id report_emails.person_id role_grants.granted_by
        role_grants.person_id series.instructor_id session_staff.person_id session_staff.replaces
        left_out_steps.person_id started_forms.person_id settled_disputes.by_person_id sign_in_blocks.blocked_by service_teachers.person_id site_sessions.person_id social_posts.approved_by social_posts.author_id
        staff_profiles.person_id standing_appointments.instructor_id
        substitution_noes.person_id substitution_requests.asked_by
        substitution_requests.instructor_id substitution_requests.taken_by task_log.person_id
        tasks.assigned_to time_lines.person_id time_lines.removed_by time_lines.written_by
        time_weeks.decided_by time_weeks.person_id variables.changed_by webhook_targets.created_by
        work_hours.person_id";

    /// Whether a step names the table and the column.
    fn moves(table: &str, column: &str) -> bool {
        MOVES.iter().any(|step| {
            let words: Vec<&str> = step
                .split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_')
                .collect();
            words.contains(&table) && words.contains(&column)
        })
    }

    /// A new table that has to do with a person says here what becomes of it.
    #[test]
    fn every_column_with_a_person_is_decided() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, jiff::Timestamp::UNIX_EPOCH).unwrap();
        let columns = database
            .look(|tx| {
                tx.rows(
                    "SELECT t.name AS tab, k.\"from\" AS col
                     FROM sqlite_master AS t, pragma_foreign_key_list(t.name) AS k
                     WHERE t.type = 'table' AND k.\"table\" = 'people' ORDER BY 1, 2",
                    &[],
                    |row| Ok((row.text("tab")?, row.text("col")?)),
                )
            })
            .unwrap();
        assert!(columns.len() > 50);
        let stays: Vec<&str> = STAY.split_whitespace().collect();
        let undecided: Vec<String> = columns
            .iter()
            .filter(|(table, column)| !moves(table, column))
            .map(|(table, column)| format!("{table}.{column}"))
            .filter(|name| !stays.contains(&name.as_str()))
            .collect();
        assert_eq!(undecided, Vec::<String>::new());
    }
}
