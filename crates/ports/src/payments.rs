//! Taking and giving back money through a payment provider.

use std::str::FromStr;

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::id::{Id, Payment, Refund};
use openmind_core::membership::ChargeFailure;
use openmind_core::money::{Cents, Money};
use openmind_core::payment::{RefundState, Shown};
use openmind_core::secret::Secret;

use crate::service::{SafeCode, ServiceFault, Written};

macro_rules! provider_ids {
    ($($(#[$about:meta])* $name:ident),+ $(,)?) => {
        $(
            $(#[$about])*
            #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
            pub struct $name(String);

            impl FromStr for $name {
                type Err = NotAReference;

                fn from_str(text: &str) -> Result<Self, NotAReference> {
                    is_reference(text)
                        .then(|| Self(text.to_owned()))
                        .ok_or(NotAReference)
                }
            }

            impl $name {
                pub fn as_str(&self) -> &str {
                    &self.0
                }
            }
        )+
    };
}

/// Not the kind of id that a provider gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAReference;

fn is_reference(text: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    (1..=255).contains(&text.len()) && text.bytes().all(plain)
}

provider_ids! {
    /// The provider's own id of a payment.
    ProviderPayment,
    ProviderRefund,
    /// A person, at one merchant's account.
    ProviderCustomer,
    /// A saved card or bank account.
    ProviderMethod,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaymentAsk {
    /// One try. The same id is the same try, however often it is sent.
    pub payment: Id<Payment>,
    pub money: Money,
    pub how: PayHow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PayHow {
    /// The person fills in a card in the provider's own form.
    Form { customer: Option<ProviderCustomer> },
    /// A saved card, while the person is not there. They agreed to it before.
    Saved {
        customer: ProviderCustomer,
        method: ProviderMethod,
    },
}

/// What the provider says about a payment now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaymentSeen {
    pub payment: ProviderPayment,
    /// Which of ours it is. `None`: it was not made by us, such as a sale of an old website.
    pub ours: Option<Id<Payment>>,
    pub money: Money,
    pub shown: Shown,
    /// Why the last card was refused. Until it is cancelled, the payment can still take another.
    pub decline: Option<Decline>,
    /// Opens the provider's form. It is there only while the person has something to do.
    pub client_secret: Option<Secret>,
    /// What the provider kept, once it knows.
    pub fee: Option<Cents>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decline {
    pub code: Option<SafeCode>,
    pub reason: DeclineReason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclineReason {
    MayPass,
    Final,
    /// The bank wants the person to confirm it.
    NeedsPerson,
}

impl DeclineReason {
    /// Whether the same card is tried again without the person.
    pub fn failure(self) -> ChargeFailure {
        match self {
            // They get a link. Until they use it, a later try may still pass.
            Self::MayPass | Self::NeedsPerson => ChargeFailure::MayPass,
            Self::Final => ChargeFailure::Final,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefundAsk {
    pub refund: Id<Refund>,
    pub payment: ProviderPayment,
    pub amount: Cents,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefundSeen {
    pub refund: ProviderRefund,
    pub ours: Option<Id<Refund>>,
    pub amount: Cents,
    pub state: RefundState,
}

/// A hint to look. What it says about money is not believed: the provider is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaymentNotice {
    Payment(ProviderPayment),
    /// Refunds or disputes of this payment changed.
    Reversal(ProviderPayment),
    /// Nothing that we follow.
    Other,
}

/// The signature is wrong, too old, or not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotGenuine;

/// One merchant's account at a provider.
#[async_trait(?Send)]
pub trait Payments {
    /// Sent again with the same payment, it is the same payment.
    async fn start(&self, ask: &PaymentAsk) -> Written<PaymentSeen>;
    async fn look(&self, payment: &ProviderPayment) -> Result<PaymentSeen, ServiceFault>;
    /// Looks for a payment whose number we never got. `None` is sure only a while after it was
    /// sent, as `core::payment::settle` says.
    async fn find(
        &self,
        payment: &Id<Payment>,
        first_sent: Timestamp,
    ) -> Result<Option<PaymentSeen>, ServiceFault>;
    /// The answer says what is true now: cancelled, or paid just before.
    async fn cancel(&self, payment: &ProviderPayment) -> Written<PaymentSeen>;
    async fn refund(&self, ask: &RefundAsk) -> Written<RefundSeen>;
    async fn look_refund(&self, refund: &ProviderRefund) -> Result<RefundSeen, ServiceFault>;
    /// `signature` is the header that the provider signs with.
    fn read_notice(
        &self,
        signature: &str,
        body: &[u8],
        now: Timestamp,
    ) -> Result<PaymentNotice, NotGenuine>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_cannot_carry_anything_else() {
        assert!("pi_3Nxyz".parse::<ProviderPayment>().is_ok());
        for text in ["", "pi_1/cancel", "pi 1", "pi_1?x", &"a".repeat(256)] {
            assert_eq!(text.parse::<ProviderPayment>(), Err(NotAReference));
        }
    }
}
