//! News that Stripe sends us. It is only a hint to look, so repeats and a wrong order do no harm.

use jiff::Timestamp;
use openmind_core::secret::Secret;
use openmind_core::signed::signed_by;
use openmind_ports::payments::PaymentNotice;
use openmind_ports::service::NotGenuine;
use serde::Deserialize;

/// Seconds between Stripe's clock and ours. Stripe's own library allows as much.
const TOLERANCE: u64 = 300;

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    object: About,
}

#[derive(Deserialize)]
struct About {
    id: Option<String>,
    payment_intent: Option<String>,
}

/// The header is `t=<seconds>,v1=<signature>`, with more signatures while a secret is changed.
fn is_genuine(secret: &Secret, header: &str, body: &[u8], now: Timestamp) -> bool {
    let parts = || header.split(',').filter_map(|part| part.split_once('='));
    let Some((_, sent)) = parts().find(|(name, _)| *name == "t") else {
        return false;
    };
    let recent = sent
        .parse::<i64>()
        .is_ok_and(|sent| sent.abs_diff(now.as_second()) <= TOLERANCE);
    let message = [sent.as_bytes(), b".", body];
    let signatures = parts().filter(|(name, _)| *name == "v1");
    recent && signed_by(secret, &message, signatures.map(|(_, signature)| signature))
}

pub fn read(
    secret: &Secret,
    header: &str,
    body: &[u8],
    now: Timestamp,
) -> Result<PaymentNotice, NotGenuine> {
    // An empty secret would let anyone sign.
    if secret.reveal().is_empty() || !is_genuine(secret, header, body, now) {
        return Err(NotGenuine);
    }
    // It is Stripe's, so what we cannot read is a kind of news we do not follow.
    let Ok(event) = serde_json::from_slice::<Event>(body) else {
        return Ok(PaymentNotice::Other);
    };
    let About { id, payment_intent } = event.data.object;
    let of = |id: Option<String>| id.and_then(|id| id.parse().ok());
    let found = match event.kind.split('.').next() {
        Some("charge") if event.kind.starts_with("charge.dispute.") => {
            of(payment_intent).map(PaymentNotice::Dispute)
        }
        Some("payment_intent") => of(id).map(PaymentNotice::Payment),
        Some("charge" | "refund") => of(payment_intent).map(PaymentNotice::Reversal),
        Some(_) | None => None,
    };
    Ok(found.unwrap_or(PaymentNotice::Other))
}
