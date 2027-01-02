//! Money that went back to clients or was spent since the copy was made. An old copy must not give
//! it once more. What is about something that the copy does not have, such as an order from
//! yesterday, is left out, but for credit: that stays spent.
//!
//! The books get the entries of all that is carried over. Where one half of something stays behind,
//! an entry of the restore makes up for it (`level_books`), so they still agree with the rest.

use super::Column::{Int, Text};
use super::{Carry, MESSAGES, joined, whose};

/// Someone of the staff whom the copy may not know. Where a name has to stand, it is the owner's.
macro_rules! staff {
    ($id:literal) => {
        concat!(
            "coalesce((SELECT person_id FROM people WHERE person_id = ",
            $id,
            "), (SELECT person_id FROM role_grants WHERE role = 'owner'
                 ORDER BY granted_at, person_id LIMIT 1))"
        )
    };
}

/// What went back for a line of an order, in one of the two columns.
macro_rules! back_for {
    ($column:literal, $line:literal) => {
        concat!(
            "(SELECT coalesce(sum(t.",
            $column,
            "), 0) FROM refund_parts AS t JOIN refunds AS r USING (refund_id)
              WHERE t.order_line_id = ",
            $line,
            " AND r.state <> 'failed')"
        )
    };
}

/// The refunds that may differ from those in the copy.
macro_rules! lately {
    () => {
        "(created_at >= ?1 OR state IN ('starting', 'processing', 'uncertain'))"
    };
}

/// A payment that was still on its way in the copy is known to have come if it went back since.
const PAID_BACK: Carry = Carry {
    read: concat!(
        "SELECT p.*, o.state AS order_state, o.paid_at
         FROM payments AS p JOIN orders AS o USING (order_id)
         WHERE p.payment_id IN (SELECT payment_id FROM refunds WHERE ",
        lately!(),
        ")"
    ),
    columns: &[
        Text("state"),
        Text("failure"),
        Text("provider_ref"),
        Int("settled_at"),
        Text("order_id"),
        Text("order_state"),
        Int("paid_at"),
        Text("payment_id"),
    ],
    write: &[
        "UPDATE payments SET state = ?1, failure = ?2, provider_ref = coalesce(provider_ref, ?3),
           settled_at = coalesce(settled_at, ?4)
         WHERE payment_id = ?8 AND (state <> ?1 OR failure IS NOT ?2)",
        "UPDATE orders SET state = ?6, paid_at = coalesce(paid_at, ?7), version = version + 1
         WHERE order_id = ?5 AND state <> ?6
           AND EXISTS (SELECT 1 FROM payments WHERE payment_id = ?8)",
    ],
};

/// A period of a membership is worth less by what went back since. Of income that went back, the copy
/// can only take back what it has. The rest becomes income in the days to come, and then the two agree.
const PERIOD_WORTH: Carry = Carry {
    read: concat!(
        "SELECT order_line_id, ",
        back_for!("unearned_cents", "b.order_line_id"),
        " AS open, ",
        back_for!("earned_cents", "b.order_line_id"),
        " AS taken FROM billing_periods AS b
         WHERE order_line_id IN (SELECT order_line_id FROM refund_parts)"
    ),
    columns: &[Int("open"), Int("taken"), Text("order_line_id")],
    write: &[concat!(
        "UPDATE billing_periods
         SET amount_cents = amount_cents - new.open - min(new.taken, earned_cents),
           earned_cents = earned_cents - min(new.taken, earned_cents)
         FROM (SELECT ?1 - ",
        back_for!("unearned_cents", "?3"),
        " AS open, ?2 - ",
        back_for!("earned_cents", "?3"),
        " AS taken) AS new
         WHERE order_line_id = ?3 AND EXISTS (SELECT 1 FROM order_lines JOIN payments
           USING (order_id) WHERE order_lines.order_line_id = ?3)"
    )],
};

/// One that ended since has ended, and one that was paid back in part is worth less.
const PASSES: Carry = Carry {
    read: concat!(
        "SELECT entitlement_id, state, ",
        back_for!("unearned_cents", "e.source_id"),
        " AS back FROM entitlements AS e
         WHERE state = 'void' OR source_id IN (SELECT order_line_id FROM refund_parts)"
    ),
    columns: &[Text("state"), Int("back"), Text("entitlement_id")],
    write: &[concat!(
        "UPDATE entitlements SET state = iif(?1 = 'void', 'void', state),
           value_cents = value_cents - ?2 + ",
        back_for!("unearned_cents", "entitlements.source_id"),
        " WHERE entitlement_id = ?3"
    )],
};

/// After what counts how much went back before. All of a payment come together, because one that
/// failed makes room for the next.
const REFUNDS: Carry = Carry {
    read: concat!(
        "SELECT r.*, t.refund_id IS NOT NULL AS has_parts, t.order_line_id, t.tax_cents,
           t.unearned_cents, t.earned_cents
         FROM refunds AS r LEFT JOIN refund_parts AS t USING (refund_id)
         WHERE r.payment_id IN (SELECT payment_id FROM refunds WHERE ",
        lately!(),
        ") ORDER BY r.rowid"
    ),
    columns: &[
        Text("payment_id"),
        Int("amount_cents"),
        Text("destination"),
        Int("platform_fee_returned_cents"),
        Int("made_at_provider"),
        Text("state"),
        Text("reason"),
        Text("provider_ref"),
        Text("idempotency_key"),
        Text("by_person_id"),
        Int("created_at"),
        Int("has_parts"),
        Text("order_line_id"),
        Int("tax_cents"),
        Int("unearned_cents"),
        Int("earned_cents"),
        Text("refund_id"),
    ],
    write: &[
        "UPDATE refunds SET state = ?6, provider_ref = ?8, platform_fee_returned_cents = ?4
         WHERE refund_id = ?17",
        "INSERT INTO refunds (refund_id, payment_id, amount_cents, destination,
           platform_fee_returned_cents, made_at_provider, state, reason, provider_ref,
           idempotency_key, by_person_id, created_at)
         SELECT ?17, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
           (SELECT person_id FROM people WHERE person_id = ?10), ?11
         WHERE EXISTS (SELECT 1 FROM payments WHERE payment_id = ?1)
           AND NOT EXISTS (SELECT 1 FROM refunds WHERE refund_id = ?17)",
        "INSERT INTO refund_parts (refund_id, order_line_id, tax_cents, unearned_cents,
           earned_cents)
         SELECT ?17, (SELECT order_line_id FROM order_lines WHERE order_line_id = ?13), ?14, ?15, ?16
         WHERE ?12 = 1 AND EXISTS (SELECT 1 FROM refunds WHERE refund_id = ?17)
         ON CONFLICT DO NOTHING",
    ],
};

/// What sends a refund to a card, or asks what became of it. Without it one that was on its way
/// would stay so for ever. It can be done twice.
const REFUND_WORK: Carry = Carry {
    read: "SELECT * FROM effects WHERE kind = 'FollowRefund' AND created_at >= ?1",
    columns: MESSAGES.columns,
    write: MESSAGES.write,
};

const GIFT_CARDS: Carry = Carry {
    read: concat!(
        "SELECT *, ",
        joined!("g.used_by_person_id"),
        " FROM gift_cards AS g WHERE state = 'active' OR closed_at >= ?1"
    ),
    columns: &[
        Text("state"),
        Text("used_by_person_id"),
        Text("joined"),
        Int("closed_at"),
        Text("gift_card_id"),
    ],
    write: &[concat!(
        "UPDATE gift_cards SET state = ?1, closed_at = ?4, used_by_person_id = ",
        whose!("?2", "?3"),
        " WHERE gift_card_id = ?5 AND state <> ?1"
    )],
};

/// What a client has left of what they had, before a move.
macro_rules! left {
    () => {
        "(SELECT coalesce(sum(amount_cents), 0) FROM credit_moves
          WHERE person_id = who AND merchant_id = ?2)"
    };
}

/// All of it belongs to whoever has it today, so that nobody spends more than there is. The credit
/// of an import comes with the import, when that runs again.
const CREDIT: Carry = Carry {
    read: concat!(
        "SELECT m.*, ",
        joined!("m.person_id"),
        "
         FROM credit_moves AS m
         WHERE m.at >= ?1 OR EXISTS (SELECT 1 FROM people WHERE merged_into = m.person_id)
         ORDER BY m.rowid"
    ),
    columns: &[
        Text("person_id"),
        Text("merchant_id"),
        Text("joined"),
        Int("amount_cents"),
        Text("reason"),
        Text("payment_id"),
        Text("note"),
        Text("by_person_id"),
        Int("at"),
        Text("move_id"),
    ],
    write: &[
        concat!(
            "UPDATE credit_moves SET person_id = coalesce(",
            whose!("?1", "?3"),
            ", person_id) WHERE move_id = ?10"
        ),
        concat!(
            "INSERT INTO credit_moves (move_id, merchant_id, person_id, amount_cents, reason,
               payment_id, note, by_person_id, at)
             SELECT ?10, ?2, who, max(?4, -",
            left!(),
            "), ?5, (SELECT payment_id FROM payments WHERE payment_id = ?6), ?7,
               (SELECT person_id FROM people WHERE person_id = ?8), ?9
             FROM (SELECT ",
            whose!("?1", "?3"),
            " AS who)
             WHERE who IS NOT NULL AND ?5 <> 'import' AND (?4 > 0 OR ",
            left!(),
            " > 0) AND EXISTS (SELECT 1 FROM merchants WHERE merchant_id = ?2)
               AND NOT EXISTS (SELECT 1 FROM credit_moves WHERE move_id = ?10)"
        ),
    ],
};

/// Nobody is thanked twice for bringing the same friend.
const REFERRALS: Carry = Carry {
    read: "SELECT order_id, state, move_id FROM referrals WHERE state <> 'waiting'",
    columns: &[Text("state"), Text("move_id"), Text("order_id")],
    write: &[
        "UPDATE referrals SET move_id = (SELECT move_id FROM credit_moves WHERE move_id = ?2),
           state = iif(EXISTS (SELECT 1 FROM credit_moves WHERE move_id = ?2), ?1, 'refused')
         WHERE order_id = ?3 AND state = 'waiting'",
    ],
};

const ENROLMENTS: Carry = Carry {
    read: "SELECT course_enrolment_id FROM course_enrolments
         WHERE state = 'cancelled' AND order_line_id IN (SELECT order_line_id FROM refund_parts)",
    columns: &[Text("course_enrolment_id")],
    write: &[
        "UPDATE course_enrolments SET state = 'cancelled', hold_expires_at = NULL
         WHERE course_enrolment_id = ?1",
    ],
};

/// Visits that took place since are used, though the copy has no booking of them. A booking that is
/// still to come is gone, and its visit is not used. Where the copy has the booking and a visit for it,
/// it stays as there. Nobody would earn a visit without a booking later, so it is earned now.
const VISITS: Carry = Carry {
    read: "SELECT u.*, w.at AS earned_at
         FROM entitlement_uses AS u JOIN entitlements AS e USING (entitlement_id)
           LEFT JOIN earned_uses AS w USING (use_id) LEFT JOIN bookings AS b USING (booking_id)
         WHERE u.at >= ?2 AND u.assumed = 0 AND (u.booking_id IS NULL OR w.at IS NOT NULL
           OR e.state = 'void' OR b.state IN ('attended', 'no_show', 'late_cancelled'))
         ORDER BY u.at, u.use_id",
    columns: &[
        Text("entitlement_id"),
        Text("booking_id"),
        Int("uses"),
        Int("value_cents"),
        Text("actor_id"),
        Int("at"),
        Int("earned_at"),
        Text("use_id"),
    ],
    write: &[
        "INSERT INTO entitlement_uses (use_id, entitlement_id, uses, reason, value_cents, actor_id,
           at)
         SELECT ?8, ?1, ?3, 'adjustment', ?4, (SELECT person_id FROM people WHERE person_id = ?5), ?6
         WHERE EXISTS (SELECT 1 FROM entitlements WHERE entitlement_id = ?1)
           AND (SELECT coalesce(sum(uses), 0) FROM entitlement_uses WHERE booking_id = ?2) <= 0
         ON CONFLICT DO NOTHING",
        "INSERT INTO earned_uses (use_id, at)
         SELECT use_id, coalesce(?7, ?6) FROM entitlement_uses
         WHERE use_id = ?8 AND booking_id IS NULL AND (?7 IS NOT NULL OR ?2 IS NOT NULL)
         ON CONFLICT DO NOTHING",
    ],
};

/// Nobody keeps a place that they got their money back for.
const PLACES: Carry = Carry {
    read: "SELECT b.booking_id, b.state, b.cancelled_at, b.checked_in_at, b.hold_expires_at,
           u.use_id, u.entitlement_id, u.uses, u.reason, u.value_cents, u.actor_id, u.at
         FROM bookings AS b JOIN sessions AS s USING (session_id)
           LEFT JOIN entitlement_uses AS u ON u.booking_id = b.booking_id AND u.at >= ?2
         WHERE s.ends_at >= ?1 AND (EXISTS (
             SELECT 1 FROM entitlement_uses AS w JOIN entitlements AS e USING (entitlement_id)
             WHERE w.booking_id = b.booking_id AND e.state = 'void')
           OR EXISTS (SELECT 1 FROM booking_orders AS t JOIN orders AS o USING (order_id)
             WHERE t.booking_id = b.booking_id AND o.state IN ('part_refunded', 'refunded')))",
    columns: &[
        Text("state"),
        Int("cancelled_at"),
        Int("checked_in_at"),
        Int("hold_expires_at"),
        Text("use_id"),
        Text("entitlement_id"),
        Int("uses"),
        Text("reason"),
        Int("value_cents"),
        Text("actor_id"),
        Int("at"),
        Text("booking_id"),
    ],
    write: &[
        "UPDATE OR IGNORE bookings SET state = ?1, cancelled_at = ?2, checked_in_at = ?3,
           hold_expires_at = ?4, version = version + 1
         WHERE booking_id = ?12 AND state <> ?1",
        "INSERT INTO entitlement_uses (use_id, entitlement_id, booking_id, uses, reason,
           value_cents, actor_id, at)
         SELECT ?5, ?6, ?12, ?7, ?8, ?9, (SELECT person_id FROM people WHERE person_id = ?10), ?11
         WHERE EXISTS (SELECT 1 FROM entitlements WHERE entitlement_id = ?6)
           AND EXISTS (SELECT 1 FROM bookings WHERE booking_id = ?12)
         ON CONFLICT DO NOTHING",
    ],
};

/// Who checked in by themselves since. It says something only of a check-in that came over too.
const OWN_CHECK_INS: Carry = Carry {
    read: "SELECT c.booking_id, c.at FROM own_check_ins AS c JOIN bookings AS b USING (booking_id)
           JOIN sessions AS s USING (session_id)
         WHERE s.ends_at >= ?1 AND c.at >= ?2",
    columns: &[Text("booking_id"), Int("at")],
    write: &["INSERT INTO own_check_ins (booking_id, at)
         SELECT booking_id, checked_in_at FROM bookings WHERE booking_id = ?1 AND checked_in_at = ?2
         ON CONFLICT (booking_id) DO UPDATE SET at = excluded.at"],
};

/// Before the statements that paid them.
const PAY_EXTRAS: Carry = Carry {
    read: "SELECT * FROM pay_extras WHERE added_at >= ?1 OR removed_at >= ?1",
    columns: &[
        Text("person_id"),
        Text("studio_id"),
        Text("on_day"),
        Text("label"),
        Int("amount_cents"),
        Text("added_by"),
        Int("added_at"),
        Text("removed_by"),
        Int("removed_at"),
        Text("pay_extra_id"),
    ],
    write: &[
        concat!(
            "INSERT INTO pay_extras (pay_extra_id, person_id, studio_id, on_day, label,
               amount_cents, added_by, added_at)
             SELECT ?10, ?1, ?2, ?3, ?4, ?5, ",
            staff!("?6"),
            ", ?7 WHERE EXISTS (SELECT 1 FROM people WHERE person_id = ?1)
               AND EXISTS (SELECT 1 FROM studios WHERE studio_id = ?2)
             ON CONFLICT DO NOTHING"
        ),
        concat!(
            "UPDATE pay_extras SET removed_at = ?9, removed_by = ",
            staff!("?8"),
            " WHERE pay_extra_id = ?10 AND ?9 IS NOT NULL AND removed_at IS NULL"
        ),
    ],
};

/// Wages that were released since, and which of them were paid.
const STATEMENTS: Carry = Carry {
    read: "SELECT * FROM pay_statements
         WHERE released_at >= ?1 OR paid_on >= date(?1 / 1000, 'unixepoch')",
    columns: &[
        Text("person_id"),
        Text("studio_id"),
        Text("from_on"),
        Text("until_on"),
        Int("total_cents"),
        Int("carried_cents"),
        Int("to_pay_cents"),
        Text("released_by"),
        Int("released_at"),
        Text("paid_on"),
        Text("paid_how"),
        Text("paid_by"),
        Text("statement_id"),
    ],
    write: &[
        concat!(
            "INSERT INTO pay_statements (statement_id, person_id, studio_id, from_on, until_on,
               total_cents, carried_cents, to_pay_cents, released_by, released_at)
             SELECT ?13, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ",
            staff!("?8"),
            ", ?9 WHERE EXISTS (SELECT 1 FROM people WHERE person_id = ?1)
               AND EXISTS (SELECT 1 FROM studios WHERE studio_id = ?2)
             ON CONFLICT DO NOTHING"
        ),
        concat!(
            "UPDATE pay_statements SET paid_on = ?10, paid_how = ?11,
               paid_by = iif(?10 IS NULL, NULL, ",
            staff!("?12"),
            ") WHERE statement_id = ?13"
        ),
    ],
};

const PAY_LINES: Carry = Carry {
    read: "SELECT l.* FROM pay_lines AS l JOIN pay_statements AS s USING (statement_id)
         WHERE s.released_at >= ?2",
    columns: &[
        Int("line"),
        Text("about_kind"),
        Text("about_id"),
        Text("label"),
        Text("day"),
        Text("basis_json"),
        Int("worth_cents"),
        Int("paid_before_cents"),
        Int("amount_cents"),
        Text("statement_id"),
    ],
    write: &[
        "INSERT INTO pay_lines (statement_id, line, about_kind, about_id, label, day, basis_json,
           worth_cents, paid_before_cents, amount_cents)
         SELECT ?10, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9
         WHERE EXISTS (SELECT 1 FROM pay_statements WHERE statement_id = ?10)
         ON CONFLICT DO NOTHING",
    ],
};

/// Entries since about a kind of thing that is carried over. One that takes another back is about
/// the same as that one.
macro_rules! entries {
    () => {
        "journal_entries AS e LEFT JOIN journal_entries AS wrong ON wrong.entry_id = e.reverses
         WHERE e.created_at >= ?2 AND CASE coalesce(wrong.source_kind, e.source_kind)
           WHEN 'payment' THEN EXISTS (SELECT 1 FROM refunds
             WHERE payment_id = coalesce(wrong.source_id, e.source_id))
           WHEN 'order' THEN EXISTS (SELECT 1 FROM payments JOIN refunds USING (payment_id)
             WHERE order_id = coalesce(wrong.source_id, e.source_id))
           ELSE coalesce(wrong.source_kind, e.source_kind) IN ('refund', 'gift_card', 'credit_move',
             'pass', 'pass_use', 'hosted_use', 'pay_statement', 'paid_statement') END"
    };
}

/// Only where what it is about came over, and after all of that. Not where it names a merchant that the
/// copy does not have.
const JOURNAL: Carry = Carry {
    read: concat!(
        "SELECT e.*, coalesce(wrong.source_kind, e.source_kind) AS about_kind,
           coalesce(wrong.source_id, e.source_id) AS about_id,
           (SELECT json_group_array(other_merchant_id) FROM journal_lines AS l
             WHERE l.entry_id = e.entry_id AND other_merchant_id IS NOT NULL) AS others FROM ",
        entries!(),
        " ORDER BY e.rowid"
    ),
    columns: &[
        Text("merchant_id"),
        Text("studio_id"),
        Text("on_day"),
        Text("kind"),
        Text("source_kind"),
        Text("source_id"),
        Int("revision"),
        Text("reverses"),
        Int("created_at"),
        Text("about_kind"),
        Text("about_id"),
        Text("others"),
        Text("entry_id"),
    ],
    write: &[
        "INSERT INTO journal_entries (entry_id, merchant_id, studio_id, on_day, kind, source_kind,
           source_id, revision, reverses, created_at)
         SELECT ?13, ?1, (SELECT studio_id FROM studios WHERE studio_id = ?2), ?3, ?4, ?5, ?6, ?7,
           ?8, ?9
         WHERE CASE ?10
             WHEN 'refund' THEN EXISTS (SELECT 1 FROM refunds WHERE refund_id = ?11)
             WHEN 'payment' THEN EXISTS (SELECT 1 FROM refunds WHERE payment_id = ?11)
             WHEN 'order' THEN EXISTS (SELECT 1 FROM payments JOIN refunds USING (payment_id)
               WHERE order_id = ?11)
             WHEN 'gift_card' THEN EXISTS (SELECT 1 FROM gift_cards WHERE gift_card_id = ?11)
             WHEN 'credit_move' THEN EXISTS (SELECT 1 FROM credit_moves WHERE move_id = ?11)
             WHEN 'pass' THEN EXISTS (SELECT 1 FROM entitlements
               WHERE entitlement_id = ?11 AND (state = 'void' OR (state = 'expired'
                 AND source_id IN (SELECT order_line_id FROM refund_parts))))
             WHEN 'pay_statement' THEN EXISTS (SELECT 1 FROM pay_statements
               WHERE statement_id = ?11)
             WHEN 'paid_statement' THEN EXISTS (SELECT 1 FROM pay_statements
               WHERE statement_id = ?11)
             ELSE EXISTS (SELECT 1 FROM entitlement_uses
               WHERE use_id = ?11 AND booking_id IS NULL) END
           AND EXISTS (SELECT 1 FROM merchants WHERE merchant_id = ?1)
           AND NOT EXISTS (SELECT 1 FROM json_each(?12) WHERE value NOT IN (
             SELECT merchant_id FROM merchants))
           AND (?8 IS NULL OR EXISTS (SELECT 1 FROM journal_entries WHERE entry_id = ?8))
           AND NOT EXISTS (SELECT 1 FROM journal_entries WHERE entry_id = ?13
             OR (kind = ?4 AND source_kind = ?5 AND source_id = ?6 AND revision = ?7))",
    ],
};

const JOURNAL_LINES: Carry = Carry {
    read: concat!(
        "SELECT l.* FROM journal_lines AS l JOIN (SELECT e.entry_id FROM ",
        entries!(),
        ") USING (entry_id)"
    ),
    columns: &[
        Int("line"),
        Text("account"),
        Int("amount_cents"),
        Text("other_merchant_id"),
        Text("entry_id"),
    ],
    write: &[
        "INSERT INTO journal_lines (entry_id, line, account, amount_cents, other_merchant_id)
         SELECT ?5, ?1, ?2, ?3, ?4
         WHERE EXISTS (SELECT 1 FROM journal_entries WHERE entry_id = ?5)
           AND NOT EXISTS (SELECT 1 FROM journal_lines WHERE entry_id = ?5 AND line = ?1)",
    ],
};

/// The order matters: what went back is compared with the copy before the refunds are in it, and the
/// books come last.
pub(super) const CARRIES: &[&Carry] = &[
    &PAID_BACK,
    &PERIOD_WORTH,
    &PASSES,
    &REFUNDS,
    &REFUND_WORK,
    &GIFT_CARDS,
    &CREDIT,
    &REFERRALS,
    &ENROLMENTS,
    &VISITS,
    &PLACES,
    &OWN_CHECK_INS,
    &PAY_EXTRAS,
    &STATEMENTS,
    &PAY_LINES,
    &JOURNAL,
    &JOURNAL_LINES,
];
