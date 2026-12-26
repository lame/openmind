//! The first things we do with a new key.

use openmind_core::secret::Secret;
use openmind_ports::http::Method;
use openmind_ports::service::{FaultKind, IdempotencyKey, Resend, ServiceFault, Step, Written};
use serde::Deserialize;

use super::cards::take;
use super::wire::List;
use super::{Stripe, VERSION};

const TRY: Step = Step("stripe.try_key");
const WEBHOOK: Step = Step("stripe.add_webhook");

/// What a key must be able to read. Each one is a right of its own.
const NEEDED: [&str; 6] = [
    "payment_intents",
    "refunds",
    "customers",
    "payment_methods",
    "setup_intents",
    "balance_transactions",
];

/// It has no list to read, so we ask for one that is not there.
const TYPED: [&str; 2] = ["confirmation_tokens", "ctoken_none"];

/// The news that change what we know of a payment. [`super::notice`] reads them.
const NEWS: [&str; 10] = [
    "payment_intent.succeeded",
    "payment_intent.processing",
    "payment_intent.payment_failed",
    "payment_intent.canceled",
    "charge.refunded",
    "charge.dispute.created",
    "charge.dispute.funds_withdrawn",
    "charge.dispute.funds_reinstated",
    "refund.updated",
    "refund.failed",
];

/// Something is there, or nothing. What it is does not matter here.
#[derive(Deserialize)]
struct Anything {}

#[derive(Deserialize)]
struct Webhook {
    secret: Option<String>,
}

impl Stripe {
    pub(super) async fn read_a_little(&self) -> Result<(), ServiceFault> {
        for name in NEEDED {
            let url = self.address.clone().step(name).query("limit", "1");
            let request = self.request(Method::Get, url);
            let _: List<Anything> = self.client.read(TRY, request).await?;
        }
        let url = TYPED
            .iter()
            .fold(self.address.clone(), |url, step| url.step(step));
        let request = self.request(Method::Get, url);
        let read: Result<Anything, _> = self.client.read(TRY, request).await;
        match read {
            Err(fault) if fault.kind != FaultKind::NotFound => Err(fault),
            Ok(_) | Err(_) => Ok(()),
        }
    }

    pub(super) async fn add_webhook(&self, address: &str, once: &str) -> Written<Secret> {
        let url = self.address.clone().step("webhook_endpoints");
        let mut form = vec![("url", address), ("api_version", VERSION)];
        form.extend(NEWS.map(|news| ("enabled_events[]", news)));
        let request = self.request(Method::Post, url).form(&form);
        let key = IdempotencyKey(once.to_owned());
        let added = self
            .client
            .write(WEBHOOK, request, Resend::WithKey(key))
            .await;
        take(WEBHOOK, added, |added: Webhook| {
            added.secret.map(Secret::new)
        })
    }
}
