//! Who may come in, and act for whom. It is as today, because an old copy knows nothing of what was
//! taken away since.

use super::Column::{Int, Text};
use super::{Carry, joined, whose};

/// Beside what `PEOPLE` clears. An address opens the account of whoever has it today. After two
/// records were joined, that may be a record that the copy does not have yet.
const CONTACTS: Carry = Carry {
    read: concat!(
        "SELECT *, ",
        joined!("c.person_id"),
        " FROM contact_points AS c"
    ),
    columns: &[
        Text("contact_point_id"),
        Text("person_id"),
        Text("joined"),
        Int("sign_in"),
        Int("is_primary"),
        Int("verified_at"),
        Text("kind"),
        Text("value"),
    ],
    write: &[
        "UPDATE contact_points SET sign_in = 0
         WHERE ?4 = 1 AND sign_in = 1 AND kind = ?7 AND value = ?8",
        concat!(
            "INSERT INTO contact_points (contact_point_id, person_id, sign_in, is_primary,
               verified_at, kind, value)
             SELECT ?1, who, ?4, ?5, ?6, ?7, ?8 FROM (SELECT ",
            whose!("?2", "?3"),
            " AS who) WHERE who IS NOT NULL ON CONFLICT DO NOTHING"
        ),
    ],
};

const GUARDIANS: Carry = Carry {
    read: "SELECT * FROM guardianships",
    columns: &[
        Int("can_book"),
        Int("can_pay"),
        Text("guardian_id"),
        Text("dependent_id"),
    ],
    write: &[
        "INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay)
         SELECT ?3, ?4, ?1, ?2 WHERE EXISTS (SELECT 1 FROM people WHERE person_id = ?3)
           AND EXISTS (SELECT 1 FROM people WHERE person_id = ?4)
         ON CONFLICT DO NOTHING",
    ],
};

const ARCHIVED: Carry = Carry {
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

pub(super) const CARRIES: &[&Carry] = &[&CONTACTS, &GUARDIANS, &ARCHIVED, &SITES, &OWN_ROLES];
