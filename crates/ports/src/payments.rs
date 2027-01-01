//! Taking and giving back money through a payment provider.

use std::rc::Rc;
use std::str::FromStr;

use async_trait::async_trait;
use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{Id, Payment, Person, Refund};
use openmind_core::membership::ChargeFailure;
use openmind_core::money::{Cents, Money};
use openmind_core::payment::{RefundState, Shown};
use openmind_core::secret::Secret;

use crate::service::{NotGenuine, SafeCode, ServiceFault, Written};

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
    /// What a person typed into the provider's form, without its use yet.
    ConfirmationToken,
    /// One line of the balance that the provider keeps for a merchant.
    ProviderMove,
    ProviderPayout,
    /// A card reader that stands on a counter.
    ProviderReader,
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
    /// The same, and the card is kept for later payments. The page says so.
    FormAndKeep { customer: ProviderCustomer },
    /// A saved card, while the person is not there. They agreed to it before.
    Saved {
        customer: ProviderCustomer,
        method: ProviderMethod,
    },
    /// In the payment box on a website. Only our own key can confirm it, because a script of that
    /// website may get hold of what the browser has. The card comes with [`Payments::take`].
    Here {
        customer: Option<ProviderCustomer>,
        /// The card is kept for this person.
        keeps: bool,
    },
    /// The person holds their card to a reader on the counter.
    Reader,
}

/// The card that someone chose in the payment box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardHere {
    /// They have just typed it.
    Typed(ConfirmationToken),
    /// They keep it here, and showed that they mean this order.
    Saved(ProviderMethod),
}

/// Whose turn it is with a payment that waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitsFor {
    /// It has no card, or the last one was declined.
    Card,
    /// The bank wants to check the person.
    Bank,
    /// The bank has checked them, and we confirm it once more.
    Us,
    /// It was not put on the card reader yet, or the reader has let go of it.
    Reader,
}

/// What the provider says about a payment now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaymentSeen {
    pub payment: ProviderPayment,
    /// Which of ours it is. `None`: it was not made by us, such as a sale of an old website.
    pub ours: Option<Id<Payment>>,
    pub money: Money,
    pub shown: Shown,
    /// While it is shown as `NeedsClient`.
    pub waits_for: Option<WaitsFor>,
    /// Why the last card was refused. Until it is cancelled, the payment can still take another.
    pub decline: Option<Decline>,
    /// Opens the provider's form. It is there only while the person has something to do.
    pub client_secret: Option<Secret>,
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
pub struct ReaderSeen {
    pub reader: ProviderReader,
    /// What the merchant calls it.
    pub name: String,
    pub is_online: bool,
}

/// What became of the wish to show a payment on a reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnReader {
    Shown,
    /// It is off, or has no network.
    Off,
    /// It is at work for something else.
    Busy,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MethodSeen {
    pub method: ProviderMethod,
    pub kind: MethodKind,
    /// Such as "visa", or the name of the bank.
    pub brand: String,
    pub last4: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MethodKind {
    /// Good through the last day of this month.
    Card {
        year: i16,
        month: i8,
    },
    Bank,
}

/// The movements of a stretch of time. Ask again for a stretch that overlaps the last one, and drop
/// the numbers already known: a provider may show a movement a little late.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovesAsk {
    pub from: Timestamp,
    pub until: Timestamp,
    /// Where the page before this one ended.
    pub after: Option<ProviderMove>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovesPage {
    pub moves: Vec<MoneyMove>,
    pub next: Option<ProviderMove>,
}

/// Money that came into the merchant's balance at the provider, or below zero, left it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoneyMove {
    pub id: ProviderMove,
    pub at: Timestamp,
    pub what: Moved,
    /// Before the fees, which are taken from it.
    pub money: Money,
    pub processing_fee: Cents,
    /// What Openmind Cloud took.
    pub platform_fee: Cents,
}

/// What a movement is about. The payment is `None` for what was not paid in the usual way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Moved {
    Payment(PaymentOf),
    /// Above zero, a refund that did not arrive came back.
    Refund {
        of: PaymentOf,
        refund: Option<ProviderRefund>,
        /// Our own id of the refund, if we asked for it.
        ours: Option<Id<Refund>>,
    },
    /// Above zero, the merchant won.
    Dispute(Option<ProviderPayment>),
    /// To the bank. Above zero, it came from there.
    Payout {
        payout: ProviderPayout,
        arrives_on: Date,
        /// The bank sent it back, or it was called off.
        is_return: bool,
    },
    /// A bill of the provider itself, such as for a dispute.
    ProviderFee,
    /// Not known to us. A person looks at it, because the books would miss it.
    Other(Option<SafeCode>),
}

/// Which payment a movement is of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaymentOf {
    pub payment: Option<ProviderPayment>,
    /// Our own id of it, which also tells while we do not know the provider's yet.
    pub ours: Option<Id<Payment>>,
}

/// A hint to look. What it says about money is not believed: the provider is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaymentNotice {
    Payment(ProviderPayment),
    /// Refunds of this payment changed.
    Reversal(ProviderPayment),
    /// A bank took this payment back, or gave it back.
    Dispute(ProviderPayment),
    /// Nothing that we follow.
    Other,
}

/// What opens one merchant's account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountAccess {
    pub key: Secret,
    /// Signs the news. `None` until the provider was told where to send them.
    pub news_secret: Option<Secret>,
}

/// Every account that takes cards.
pub trait PaymentAccounts {
    fn open(&self, access: AccountAccess) -> Rc<dyn Payments>;
}

/// One merchant's account at a provider.
#[async_trait(?Send)]
pub trait Payments {
    /// Reads a little of each thing we need, so a key without the rights shows at once.
    async fn try_out(&self) -> Result<(), ServiceFault>;
    /// Asks for the news of payments at this address of ours. Sent again with the same `once`, it
    /// is asked once. The answer is the secret that signs them.
    async fn send_news_to(&self, address: &str, once: &str) -> Written<Secret>;
    /// Sent again with the same payment, it is the same payment. One made with [`PayHow::Here`] takes
    /// no money before [`Payments::take`], and one with [`PayHow::Reader`] none before
    /// [`Payments::show_on`].
    async fn start(&self, ask: &PaymentAsk) -> Written<PaymentSeen>;
    /// Takes the money from this card, of a payment that has not been tried yet.
    async fn take(
        &self,
        ours: &Id<Payment>,
        payment: &ProviderPayment,
        card: &CardHere,
        keeps: bool,
    ) -> Written<PaymentSeen>;
    /// After the bank has checked the person: takes the money of a payment made with
    /// [`PayHow::Here`].
    async fn confirm_again(
        &self,
        ours: &Id<Payment>,
        payment: &ProviderPayment,
        now: Timestamp,
    ) -> Written<PaymentSeen>;
    async fn look(&self, payment: &ProviderPayment) -> Result<PaymentSeen, ServiceFault>;
    async fn readers(&self) -> Result<Vec<ReaderSeen>, ServiceFault>;
    /// The same as [`Payments::look`], and whether the reader still asks for a card.
    async fn look_at(
        &self,
        reader: &ProviderReader,
        payment: &ProviderPayment,
    ) -> Result<PaymentSeen, ServiceFault>;
    /// Has the reader ask for a card. It takes no reader away from something else.
    async fn show_on(
        &self,
        reader: &ProviderReader,
        ours: &Id<Payment>,
        payment: &ProviderPayment,
    ) -> Written<OnReader>;
    /// The reader stops asking for a card for this payment, if it does. If that fails, it asks in
    /// vain, because the payment itself is cancelled next.
    async fn take_off(&self, reader: &ProviderReader, payment: &ProviderPayment);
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
    /// All refunds of a payment, also those that someone made at the provider itself.
    async fn refunds_of(&self, payment: &ProviderPayment) -> Result<Vec<RefundSeen>, ServiceFault>;
    async fn look_refund(&self, refund: &ProviderRefund) -> Result<RefundSeen, ServiceFault>;
    /// Makes the person known, by our number only. The same `once` gives the same customer again for
    /// a day, with the cards they kept. So whoever was forgotten here needs another one. A second
    /// customer for the same person does no harm.
    async fn customer(&self, person: &Id<Person>, once: &str) -> Written<ProviderCustomer>;
    /// Opens the provider's form to save a card without paying.
    async fn save_method(&self, customer: &ProviderCustomer) -> Written<Secret>;
    async fn methods(&self, customer: &ProviderCustomer) -> Result<Vec<MethodSeen>, ServiceFault>;
    async fn remove_method(&self, method: &ProviderMethod) -> Written<()>;
    /// Forgets a person at the provider, and with them the cards kept there.
    async fn remove_customer(&self, customer: &ProviderCustomer) -> Written<()>;
    async fn moves(&self, ask: &MovesAsk) -> Result<MovesPage, ServiceFault>;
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
