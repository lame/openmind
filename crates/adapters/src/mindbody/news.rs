//! Signed notices that Mindbody sends of bookings and cancels.
//!
//! The created notice was seen at a test studio. The cancelled notice and the status notice are
//! only from Mindbody's documentation, not yet seen.

use std::collections::BTreeSet;

use jiff::Timestamp;
use openmind_core::import::notice::{Notice, NoticeKind};
use openmind_core::secret::Secret;
use openmind_core::signed::signed_by_text_in_base64;
use openmind_ports::old_system::{NotGenuine, OldNews, ToldNotice};
use serde_json::{Map, Value};

use super::said::Id;

pub(super) const SIGNATURE_HEADER: &str = "X-Mindbody-Signature";
const SIGNATURE_PREFIX: &str = "sha256=";
const LONGEST_MESSAGE: usize = 100;
const LONGEST_FIELD: usize = 60;
const MOST_FIELDS: usize = 60;

#[derive(Clone, Copy)]
enum Kind {
    Booked,
    Cancelled(Option<bool>),
}

/// Reads a notice after its signature was checked.
pub(super) fn read_news(key: &Secret, signature: &str, body: &[u8]) -> Result<OldNews, NotGenuine> {
    check_signature(key, signature, body)?;
    Ok(read(body))
}

fn check_signature(key: &Secret, signature: &str, body: &[u8]) -> Result<(), NotGenuine> {
    let given = signature.strip_prefix(SIGNATURE_PREFIX).ok_or(NotGenuine)?;
    if signed_by_text_in_base64(key, body, given) {
        Ok(())
    } else {
        Err(NotGenuine)
    }
}

fn read(body: &[u8]) -> OldNews {
    let Ok(root) = serde_json::from_slice::<Value>(body) else {
        return OldNews::Other;
    };
    let Some(root) = root.as_object() else {
        return OldNews::Other;
    };
    let Some(event) = root.get("eventId").and_then(Value::as_str) else {
        return OldNews::Other;
    };
    let Some(kind) = kind_of(event, root) else {
        return OldNews::Other;
    };
    let Some(message) = message_of(root) else {
        return OldNews::Other;
    };
    let Some(site) = site_of(root) else {
        return OldNews::Other;
    };
    told(root, (message, &site), kind)
}

fn kind_of(event: &str, root: &Map<String, Value>) -> Option<Kind> {
    match event {
        "classRosterBooking.created" => Some(Kind::Booked),
        "classRosterBooking.cancelled" => Some(Kind::Cancelled(None)),
        "classRosterBookingStatus.updated" => status_kind(root),
        _ => None,
    }
}

fn status_kind(root: &Map<String, Value>) -> Option<Kind> {
    let data = root.get("eventData").and_then(Value::as_object);
    let status = data
        .and_then(|data| data.get("signedInStatus"))
        .and_then(Value::as_str);
    match status {
        Some("LateCancelled") => Some(Kind::Cancelled(Some(true))),
        Some("EarlyCancelled") => Some(Kind::Cancelled(Some(false))),
        _ => None,
    }
}

fn message_of(root: &Map<String, Value>) -> Option<&str> {
    let message = root.get("messageId")?.as_str()?;
    let fits = !message.is_empty() && message.len() <= LONGEST_MESSAGE;
    fits.then_some(message)
}

fn site_of(root: &Map<String, Value>) -> Option<String> {
    let data = root.get("eventData")?.as_object()?;
    data.get("siteId").and_then(id_text)
}

fn told(root: &Map<String, Value>, (message, site): (&str, &str), kind: Kind) -> OldNews {
    let data = root.get("eventData").and_then(Value::as_object);
    let Some((at, class, person)) = needed(root, data) else {
        let fields = field_names(root);
        let message = message.to_owned();
        let site = site.to_owned();
        return OldNews::Unknown {
            message,
            site,
            fields,
        };
    };
    let booking = optional_id(data, "classRosterBookingId");
    let places = optional_number(data, "maxCapacity");
    let taken = optional_number(data, "totalBooked");
    let (kind, late) = match kind {
        Kind::Booked => (NoticeKind::Booked, None),
        Kind::Cancelled(late) => (NoticeKind::Cancelled, late),
    };
    let notice = Notice {
        kind,
        class: Some(class),
        person: Some(person),
        booking,
        at,
        late,
        places,
        taken,
    };
    OldNews::Notice(ToldNotice {
        message: message.to_owned(),
        site: site.to_owned(),
        notice,
    })
}

fn needed(
    root: &Map<String, Value>,
    data: Option<&Map<String, Value>>,
) -> Option<(Timestamp, String, String)> {
    let at = root
        .get("eventInstanceOriginationDateTime")
        .and_then(instant)?;
    let class = optional_id(data, "classId")?;
    let person = optional_id(data, "clientId")?;
    Some((at, class, person))
}

fn instant(value: &Value) -> Option<Timestamp> {
    value.as_str()?.parse::<Timestamp>().ok()
}

fn id_text(value: &Value) -> Option<String> {
    let id: Id = serde_json::from_value(value.clone()).ok()?;
    let text = id.text();
    (!text.is_empty()).then_some(text)
}

fn optional_id(data: Option<&Map<String, Value>>, name: &str) -> Option<String> {
    data.and_then(|data| data.get(name)).and_then(id_text)
}

fn optional_number(data: Option<&Map<String, Value>>, name: &str) -> Option<u32> {
    let number = data
        .and_then(|data| data.get(name))
        .and_then(Value::as_u64)?;
    u32::try_from(number).ok()
}

fn field_names(root: &Map<String, Value>) -> Vec<String> {
    let plain = root.keys().filter_map(|name| field_name(name, false));
    let data = root.get("eventData").and_then(Value::as_object);
    let nested = data
        .into_iter()
        .flat_map(|data| data.keys())
        .filter_map(|name| field_name(name, true));
    let names: BTreeSet<String> = plain.chain(nested).collect();
    names.into_iter().take(MOST_FIELDS).collect()
}

fn field_name(name: &str, prefix: bool) -> Option<String> {
    let plain = !name.is_empty() && name.chars().all(|letter| letter.is_ascii_alphanumeric());
    let full = if prefix {
        format!("eventData.{name}")
    } else {
        name.to_owned()
    };
    (plain && full.len() <= LONGEST_FIELD).then_some(full)
}
