//! What a studio takes with it when it leaves: all that is its own. What only opens doors stays
//! here, because it is of no use elsewhere and does the most harm in a lost file.

use jiff::{SignedDuration, Timestamp};

use crate::keys::Purpose;

/// How long someone has to read the files, after they said that they want them.
pub const OPEN_FOR: SignedDuration = SignedDuration::from_hours(24);

/// Whether an export that began then can still be read.
pub fn is_open(began: Timestamp, now: Timestamp) -> bool {
    now.duration_since(began) < OPEN_FOR
}

/// Ways to sign in, and the machine's own notes.
const LEFT_OUT: &[&str] = &[
    "api_tokens",
    "auth_challenges",
    "auth_codes",
    "auth_sessions",
    "authenticators",
    "box_payments",
    "card_declines",
    "clip_upload_parts",
    "clip_uploads",
    "command_receipts",
    "desk_computers",
    "desk_pins",
    "desk_turns",
    "devices",
    "effects",
    "event_readers",
    "import_files",
    "import_rows",
    "jobs",
    "kept_noes",
    "moved_from",
    "moves",
    "openid_codes",
    "passkeys",
    "passwords",
    "recovery_codes",
    "schema_steps",
    "service_troubles",
    "site_challenges",
    "site_sessions",
    "started_forms",
    "webhook_receipts",
];

pub fn has_table(name: &str) -> bool {
    !LEFT_OUT.contains(&name)
}

/// What becomes of a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Shown,
    /// It is the studio's own, but locked with the instance's key, so it is opened first. It was
    /// locked for this, and for the row whose name is in the column `of`.
    Opened {
        purpose: Purpose,
        of: &'static str,
    },
    LeftOut,
}

/// Whether a column says what may be about someone's health. All answers to forms count.
pub fn is_sensitive(column: Column) -> bool {
    matches!(
        column,
        Column::Opened {
            purpose: Purpose::FormAnswers,
            ..
        }
    )
}

/// The column of a table that says, with 1, that all of a row is sensitive.
pub const SENSITIVE_MARK: &str = "sensitive";

/// How the names of columns end that hold a secret, or something that nobody can read.
const CLOSED: &[&str] = &["_sealed", "_hash", "_token", "_secret", "sha256"];

/// Decided by the name, so a new secret stays here even if nobody thinks of it.
pub fn column(table: &str, name: &str) -> Column {
    let opened = |purpose, of| Column::Opened { purpose, of };
    match (table, name) {
        ("gift_cards", "code_sealed") => opened(Purpose::GiftCard, "gift_card_id"),
        ("form_answers", "answers_sealed") => opened(Purpose::FormAnswers, "form_answer_id"),
        ("client_places", "address_sealed") => opened(Purpose::HomeAddress, "client_place_id"),
        _ if CLOSED.iter().any(|end| name.ends_with(end)) => Column::LeftOut,
        _ => Column::Shown,
    }
}
