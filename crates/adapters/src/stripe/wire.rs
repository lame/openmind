//! What Stripe answers, as far as we read it. `None` from a `seen` means that it said something we
//! do not know, which is never taken for one of the things we do.

use std::str::FromStr;

use openmind_core::id::{Id, Kind, Payment};
use openmind_core::money::{Cents, Currency, Money};
use openmind_core::payment::{Closed, RefundState, Shown};
use openmind_core::secret::Secret;
use openmind_ports::payments::{Decline, DeclineReason, PaymentSeen, RefundSeen};
use openmind_ports::service::SafeCode;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
pub struct List<T> {
    pub data: Vec<T>,
    pub has_more: bool,
}

/// People can edit it at Stripe, so it is read as text. A number that is not ours is no number.
#[derive(Default, Deserialize)]
struct Metadata {
    openmind_payment: Option<String>,
    openmind_refund: Option<String>,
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
    /// Only an id until the payment is paid and its fee was asked for.
    latest_charge: Option<Value>,
    #[serde(default)]
    metadata: Metadata,
}

#[derive(Deserialize)]
struct LastError {
    code: Option<String>,
    decline_code: Option<String>,
    advice_code: Option<String>,
}

#[derive(Deserialize)]
struct BalanceLine {
    fee: Cents,
    currency: String,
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

    /// Only a fee in the currency of the sale can be written in the merchant's books.
    fn fee(&self) -> Option<Cents> {
        let line = self.latest_charge.as_ref()?.get("balance_transaction")?;
        let line = BalanceLine::deserialize(line).ok()?;
        (line.currency == self.currency).then_some(line.fee)
    }

    pub fn seen(&self) -> Option<PaymentSeen> {
        let shown = self.shown()?;
        let open = shown == Shown::NeedsClient;
        let secret = self.client_secret.clone().filter(|_| open);
        Some(PaymentSeen {
            payment: self.id.parse().ok()?,
            ours: ours(self.metadata.openmind_payment.as_ref()),
            money: Money {
                amount: self.amount,
                currency: currency(&self.currency)?,
            },
            shown,
            decline: self
                .last_payment_error
                .as_ref()
                .filter(|_| shown != Shown::Succeeded)
                .map(LastError::decline),
            client_secret: secret.map(Secret::new),
            fee: self.fee(),
        })
    }
}

fn currency(text: &str) -> Option<Currency> {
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
            ours: ours(self.metadata.unwrap_or_default().openmind_refund.as_ref()),
            amount: self.amount,
            state,
        })
    }
}
