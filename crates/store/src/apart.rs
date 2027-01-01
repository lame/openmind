//! Both ends of the copy for reports: the live database as its source, and the copy itself
//! (`docs/design/32-slow-work.md`).

mod copy;
mod source;

pub use copy::{CopyStore, form};
pub use source::{Source, Wanted};

/// What of the live database is in the copy. In the order in which it is filled. `rowid` is the number of
/// a row, in tables that are kept by it. A test holds this against `schema.sql` and the live schema.
///
/// Never here: sign-ins, sessions of a browser, keys, secrets, health answers, notes, the text of
/// messages, addresses, birthdays.
pub const TABLES: &[(&str, &[&str])] = &[
    ("company", &["one", "default_locale"]),
    ("studios", &["rowid", "studio_id", "merchant_id"]),
    ("services", &["rowid", "service_id", "copy_json"]),
    (
        "products",
        &[
            "rowid",
            "product_id",
            "merchant_id",
            "kind",
            "copy_json",
            "terms_json",
        ],
    ),
    (
        "people",
        &[
            "rowid",
            "person_id",
            "given_name",
            "family_name",
            "home_studio_id",
        ],
    ),
    (
        "sessions",
        &[
            "rowid",
            "session_id",
            "service_id",
            "studio_id",
            "starts_at",
            "ends_at",
            "local_on",
            "local_time",
            "capacity",
            "online_capacity",
            "state",
            "appointment_option_id",
        ],
    ),
    ("session_staff", &["session_id", "person_id", "duty"]),
    (
        "bookings",
        &["rowid", "booking_id", "session_id", "person_id", "state"],
    ),
    ("booking_orders", &["booking_id", "order_id", "part"]),
    (
        "memberships",
        &[
            "rowid",
            "membership_id",
            "person_id",
            "merchant_id",
            "studio_id",
            "state",
            "started_on",
            "end_on",
        ],
    ),
    (
        "billing_periods",
        &[
            "membership_id",
            "period_from_on",
            "amount_cents",
            "earned_cents",
        ],
    ),
    (
        "entitlements",
        &[
            "rowid",
            "entitlement_id",
            "person_id",
            "product_id",
            "merchant_id",
            "source",
            "source_id",
            "uses_granted",
            "value_cents",
            "starts_on",
            "expires_on",
            "state",
        ],
    ),
    (
        "entitlement_uses",
        &[
            "rowid",
            "use_id",
            "entitlement_id",
            "booking_id",
            "uses",
            "reason",
            "value_cents",
            "at",
        ],
    ),
    ("earned_uses", &["rowid", "use_id"]),
    (
        "orders",
        &[
            "rowid",
            "order_id",
            "number",
            "merchant_id",
            "studio_id",
            "buyer_id",
            "channel",
            "state",
            "tax_cents",
            "tip_cents",
            "total_cents",
            "paid_at",
        ],
    ),
    (
        "order_lines",
        &[
            "rowid",
            "order_line_id",
            "order_id",
            "product_id",
            "quantity",
            "discount_cents",
            "tax_cents",
            "total_cents",
        ],
    ),
    (
        "refunds",
        &["rowid", "refund_id", "amount_cents", "state", "created_at"],
    ),
    (
        "refund_parts",
        &[
            "rowid",
            "refund_id",
            "order_line_id",
            "unearned_cents",
            "earned_cents",
        ],
    ),
    (
        "gift_cards",
        &[
            "rowid",
            "gift_card_id",
            "merchant_id",
            "order_line_id",
            "amount_cents",
            "state",
        ],
    ),
    (
        "credit_moves",
        &["rowid", "move_id", "merchant_id", "amount_cents"],
    ),
    (
        "pay_statements",
        &[
            "rowid",
            "statement_id",
            "studio_id",
            "total_cents",
            "to_pay_cents",
            "paid_on",
        ],
    ),
    ("journal_entries", &["rowid", "entry_id", "merchant_id"]),
    (
        "journal_lines",
        &["entry_id", "line", "account", "amount_cents"],
    ),
    ("imports", &["rowid", "import_id", "studio_id", "state"]),
    (
        "import_rows",
        &[
            "import_id",
            "part",
            "outside_id",
            "our_id",
            "made",
            "ours_since",
        ],
    ),
    (
        "past_visits",
        &["import_id", "outside_id", "person_id", "on_day", "outcome"],
    ),
];

#[cfg(test)]
mod tests;
