//! Who may come in, and act for whom. It is as today, because an old copy knows nothing of what was
//! taken away since.

use openmind_ports::two_texts;

use super::Column::{Int, Text};
use super::{Carry, joined, whose};

/// Beside what `PEOPLE` clears. An address opens the account of whoever has it today. After two
/// records were joined, that may be a record that the copy does not have yet. Many come at once, as
/// there.
const CONTACTS: Carry = Carry {
    read: two_texts!(
        sqlite: concat!(
            "SELECT json_group_array(json_array(contact_point_id, person_id, ",
            "(SELECT json_group_array(person_id) FROM people WHERE merged_into = c.person_id)",
            ", sign_in, is_primary, verified_at, added_later, kind, value)) AS contacts
             FROM contact_points AS c GROUP BY substr(contact_point_id, 29, 2)"
        ),
        postgres: "SELECT json_agg(json_build_array(contact_point_id, person_id,
              (SELECT json_agg(person_id) FROM people WHERE merged_into = c.person_id),
              sign_in, is_primary, verified_at, added_later, kind, value)) AS contacts
            FROM contact_points AS c GROUP BY substr(contact_point_id, 29, 2)",
    ),
    columns: &[Text("contacts")],
    write: &[
        two_texts!(
            sqlite: "UPDATE contact_points SET sign_in = 0 FROM json_each(?1) AS today
                     WHERE today.value ->> 3 = 1 AND sign_in = 1
                       AND contact_points.kind = today.value ->> 7
                       AND contact_points.value = today.value ->> 8",
            postgres: "UPDATE contact_points SET sign_in = 0
                       FROM json_array_elements(?1::json) AS today (one)
                       WHERE today.one ->> 3 = '1' AND sign_in = 1
                         AND contact_points.kind = today.one ->> 7
                         AND contact_points.value = today.one ->> 8",
        ),
        two_texts!(
            sqlite: concat!(
                "INSERT INTO contact_points (contact_point_id, person_id, sign_in, is_primary,
                   verified_at, added_later, kind, value)
                 SELECT one ->> 0, who, one ->> 3, one ->> 4, one ->> 5, one ->> 6, one ->> 7,
                   one ->> 8
                 FROM (SELECT today.value AS one, ",
                whose!("today.value ->> 1", "today.value ->> 2"),
                " AS who FROM json_each(?1) AS today)
                 WHERE who IS NOT NULL ON CONFLICT DO NOTHING"
            ),
            postgres: "INSERT INTO contact_points (contact_point_id, person_id, sign_in, is_primary,
                  verified_at, added_later, kind, value)
                SELECT one ->> 0, who, (one ->> 3)::bigint, (one ->> 4)::bigint,
                  (one ->> 5)::bigint, (one ->> 6)::bigint, one ->> 7, one ->> 8
                FROM (SELECT one, coalesce(
                    (SELECT person_id FROM people WHERE person_id = one ->> 1),
                    (SELECT min(person_id) FROM people WHERE person_id IN (
                      SELECT json_array_elements_text((one ->> 2)::json)))) AS who
                  FROM json_array_elements(?1::json) AS today (one)) AS found
                WHERE who IS NOT NULL ON CONFLICT DO NOTHING",
        ),
    ],
};

/// A link that began with a role ends with it, so it does not come along without one.
const GUARDIANS: Carry = Carry {
    read: concat!(
        "SELECT *, ",
        joined!("g.guardian_id", "guardians"),
        ", ",
        joined!("g.dependent_id", "dependents"),
        " FROM guardianships AS g"
    ),
    columns: &[
        Int("can_book"),
        Int("can_pay"),
        Text("guardian_id"),
        Text("dependent_id"),
        Int("with_role"),
        Text("guardians"),
        Text("dependents"),
    ],
    write: &[concat!(
        "INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay, with_role)
         SELECT guardian, dependent, ?1, ?2, ?5 FROM (SELECT ",
        whose!("?3", "?6"),
        " AS guardian, ",
        whose!("?4", "?7"),
        " AS dependent) WHERE guardian <> dependent AND (?5 = 0 OR EXISTS (
           SELECT 1 FROM role_grants WHERE person_id = guardian AND revoked_at IS NULL))
         ON CONFLICT DO NOTHING"
    )],
};

/// One that was forgotten since is not there again for whoever has the account today, and the one
/// that pays for memberships is that of today. It comes last, because there is only one at a time.
const CARDS: Carry = Carry {
    read: "SELECT payment_method_id, state, is_default FROM payment_methods ORDER BY is_default",
    columns: &[Text("state"), Int("is_default"), Text("payment_method_id")],
    write: &[
        "UPDATE payment_methods SET state = ?1, is_default = ?2 WHERE payment_method_id = ?3
           AND (state <> ?1 OR is_default <> ?2)",
    ],
};

/// Whom Stripe knows, and since when we know which cards they have. A card that was saved since is
/// not in the copy. Then nobody knows it, and that keeps an account closed to a new address.
pub(super) const PAYERS: Carry = Carry {
    read: "SELECT person_id, (SELECT json_group_array(json_array(merchant_id, provider_customer, read_at,
           (SELECT json_group_array(payment_method_id) FROM payment_methods AS m
            WHERE m.person_id = c.person_id AND m.merchant_id = c.merchant_id
              AND m.state = 'usable')))
         FROM payment_customers AS c WHERE c.person_id = people.person_id) AS known FROM people
         WHERE person_id NOT IN (SELECT person_id FROM erasures)",
    columns: &[Text("person_id"), Text("known")],
    write: &[
        "DELETE FROM payment_customers WHERE person_id = ?1
           AND provider_customer NOT IN (SELECT value ->> 1 FROM json_each(?2))",
        "UPDATE payment_customers AS c SET read_at = iif(EXISTS (
             SELECT 1 FROM json_each(k.value ->> 3) AS today WHERE NOT EXISTS (
               SELECT 1 FROM payment_methods WHERE payment_method_id = today.value)),
           NULL, k.value ->> 2)
         FROM json_each(?2) AS k
         WHERE c.person_id = ?1 AND c.merchant_id = k.value ->> 0",
        "INSERT INTO payment_customers (person_id, merchant_id, provider_customer)
         SELECT p.person_id, m.merchant_id, k.value ->> 1 FROM json_each(?2) AS k
           JOIN people AS p ON p.person_id = ?1 JOIN merchants AS m ON m.merchant_id = k.value ->> 0
         WHERE json_array_length(k.value ->> 3) > 0 ON CONFLICT DO NOTHING",
    ],
};

pub(super) const ARCHIVED: Carry = Carry {
    // Whoever was joined into someone who is archived is archived too.
    read: "SELECT person_id, state FROM people WHERE state IN ('active', 'archived')
         UNION ALL SELECT p.person_id, k.state FROM people AS p
         JOIN people AS k ON k.person_id = p.merged_into WHERE k.state = 'archived'",
    columns: &[Text("state"), Text("person_id")],
    write: &["UPDATE people SET state = ?1, version = version + 1
         WHERE person_id = ?2 AND state <> ?1 AND state IN ('active', 'archived')"],
};

/// With the addresses it may ask from, and what it may do.
const SITES: Carry = Carry {
    read: "SELECT * FROM sites",
    columns: &[
        Text("origins_json"),
        Text("returns_json"),
        Text("allows_json"),
        Int("removed_at"),
        Int("version"),
        Text("site_id"),
    ],
    write: &[
        "UPDATE sites SET origins_json = ?1, returns_json = ?2, allows_json = ?3, removed_at = ?4,
           version = max(version, ?5) + 1
         WHERE site_id = ?6",
    ],
};

/// A right that was taken from a role since stays away. One that was put away and has its name again
/// in another role of the copy stays as it is there.
const OWN_ROLES: Carry = Carry {
    read: "SELECT custom_role_id, permissions_json, archived_at FROM custom_roles",
    columns: &[
        Text("permissions_json"),
        Int("archived_at"),
        Text("custom_role_id"),
    ],
    write: &[
        "UPDATE OR IGNORE custom_roles SET permissions_json = ?1, archived_at = ?2,
           version = version + 1
         WHERE custom_role_id = ?3 AND (permissions_json <> ?1 OR archived_at IS NOT ?2)",
    ],
};

pub(super) const CARRIES: &[&Carry] = &[
    &CONTACTS, &GUARDIANS, &CARDS, &PAYERS, &ARCHIVED, &SITES, &OWN_ROLES,
];
