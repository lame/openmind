//! What Stripe answers, as far as we read it. `None` from a `seen` means that it said something we
//! do not know, which is never taken for one of the things we do.

use std::str::FromStr;

use openmind_core::id::{Id, Kind, Payment, Refund};
use openmind_core::money::{Cents, Currency, Money};
use openmind_core::payment::{Closed, RefundState, Shown};
use openmind_core::secret::Secret;
use openmind_ports::payments::{Decline, DeclineReason, PaymentSeen, RefundSeen, WaitsFor};
use openmind_ports::service::SafeCode;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct List<T> {
    pub data: Vec<T>,
    pub has_more: bool,
}

/// People can edit it at Stripe, so it is read as text. A number that is not ours is no number.
#[derive(Default, Deserialize)]
pub struct Metadata {
    openmind_payment: Option<String>,
    openmind_refund: Option<String>,
}

impl Metadata {
    pub fn payment(&self) -> Option<Id<Payment>> {
        ours(self.openmind_payment.as_ref())
    }

    pub fn refund(&self) -> Option<Id<Refund>> {
        ours(self.openmind_refund.as_ref())
    }
}

fn ours<K: Kind>(number: Option<&String>) -> Option<Id<K>>
where
    Id<K>: FromStr,
{
    number.and_then(|number| number.parse().ok())
}

#[derive(Deserialize)]
pub struct Intent {
    pub id: String,
    amount: Cents,
    currency: String,
    status: String,
    client_secret: Option<String>,
    last_payment_error: Option<LastError>,
    #[serde(default)]
    metadata: Metadata,
}

#[derive(Deserialize)]
struct LastError {
    code: Option<String>,
    decline_code: Option<String>,
    advice_code: Option<String>,
}

/// The reasons that no other day will change.
const FINAL: &[&str] = &[
    "fraudulent",
    "lost_card",
    "pickup_card",
    "revocation_of_all_authorizations",
    "revocation_of_authorization",
    "stolen_card",
    "stop_payment_order",
];

impl LastError {
    fn decline(&self) -> Decline {
        let code = self.decline_code.as_deref().or(self.code.as_deref());
        let is = |given: &Option<String>, wanted: &str| given.as_deref() == Some(wanted);
        let wants_person = "authentication_required";
        let reason = if is(&self.code, wants_person) || is(&self.decline_code, wants_person) {
            DeclineReason::NeedsPerson
        } else if is(&self.advice_code, "do_not_try_again")
            || code.is_some_and(|code| FINAL.contains(&code))
        {
            DeclineReason::Final
        } else {
            DeclineReason::MayPass
        };
        Decline {
            code: code.and_then(SafeCode::read),
            reason,
        }
    }
}

impl Intent {
    pub fn is(&self, payment: &Id<Payment>) -> bool {
        self.metadata.openmind_payment.as_deref() == Some(payment.as_str())
    }

    fn shown(&self) -> Option<Shown> {
        match self.status.as_str() {
            "requires_payment_method" | "requires_confirmation" | "requires_action" => {
                Some(Shown::NeedsClient)
            }
            "processing" => Some(Shown::Processing),
            "succeeded" => Some(Shown::Succeeded),
            "canceled" if self.last_payment_error.is_some() => {
                Some(Shown::Closed(Closed::Declined))
            }
            "canceled" => Some(Shown::Closed(Closed::GivenUp)),
            // Among them `requires_capture`, which our payments never use.
            _ => None,
        }
    }

    fn waits_for(&self) -> Option<WaitsFor> {
        match self.status.as_str() {
            "requires_payment_method" => Some(WaitsFor::Card),
            "requires_action" => Some(WaitsFor::Bank),
            "requires_confirmation" => Some(WaitsFor::Us),
            _ => None,
        }
    }

    pub fn seen(&self) -> Option<PaymentSeen> {
        let shown = self.shown()?;
        let open = shown == Shown::NeedsClient;
        let secret = self.client_secret.clone().filter(|_| open);
        Some(PaymentSeen {
            payment: self.id.parse().ok()?,
            ours: self.metadata.payment(),
            money: Money {
                amount: self.amount,
                currency: currency(&self.currency)?,
            },
            shown,
            waits_for: self.waits_for(),
            decline: self
                .last_payment_error
                .as_ref()
                .filter(|_| shown != Shown::Succeeded)
                .map(LastError::decline),
            client_secret: secret.map(Secret::new),
        })
    }
}

/// What a person typed into the form, before it is used.
#[derive(Deserialize)]
pub struct Typed {
    payment_method_preview: Option<Preview>,
    setup_future_usage: Option<String>,
}

#[derive(Deserialize)]
struct Preview {
    customer: Option<String>,
}

impl Typed {
    /// A card that someone has just typed, to be kept only if our page said so. One that is kept
    /// already is used in another way, with a code.
    pub fn may_be_used(&self, keeps: bool) -> bool {
        let card = self.payment_method_preview.as_ref();
        card.is_some_and(|card| card.customer.is_none())
            && (keeps || self.setup_future_usage.is_none())
    }
}

pub fn currency(text: &str) -> Option<Currency> {
    text.to_ascii_uppercase().parse().ok()
}

#[derive(Deserialize)]
pub struct StripeRefund {
    id: String,
    amount: Cents,
    status: Option<String>,
    #[serde(default)]
    metadata: Option<Metadata>,
}

impl StripeRefund {
    pub fn seen(self) -> Option<RefundSeen> {
        let state = match self.status.as_deref()? {
            "pending" | "requires_action" => RefundState::Processing,
            "succeeded" => RefundState::Succeeded,
            "failed" | "canceled" => RefundState::Failed,
            _ => return None,
        };
        Some(RefundSeen {
            refund: self.id.parse().ok()?,
            ours: self.metadata.unwrap_or_default().refund(),
            amount: self.amount,
            state,
        })
    }
}
