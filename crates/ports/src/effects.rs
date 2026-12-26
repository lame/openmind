//! What Openmind asks the outside world to do. Each wish is saved in the same transaction as the
//! change that needs it, and carried out afterwards. So a crash loses neither.

use jiff::Timestamp;
use openmind_core::id::{
    Challenge, Connection, EffectRow, Experiment, Id, Merchant, Payment, PaymentMethod, Person,
    Refund, SocialPost, StoredFile,
};
use serde::{Deserialize, Serialize};

use crate::database::DbFault;
use crate::service::ServiceFault;

/// Ids only: the handler reads the facts when it runs, so it acts on what is true then.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "about")]
pub enum Effect {
    SendSignInCode(Id<Challenge>),
    /// Tells a person that someone, they hope they themselves, changed how they sign in.
    SendNotice {
        person: Id<Person>,
        notice: Notice,
    },
    /// Deletes the bytes of a file that nothing shows any more.
    DeleteFile {
        file: Id<StoredFile>,
        parts: u32,
    },
    /// Deletes what came of a clip, if the rest never did.
    GiveUpClip(Id<StoredFile>),
    /// Deletes the marks of the visitors of a test that has ended.
    ForgetVisitors(Id<Experiment>),
    /// Tells a person that it is time to post by hand, if this is still the time of the post.
    RemindToPost {
        post: Id<SocialPost>,
        at: Timestamp,
    },
    /// Asks a provider to send its news of payments to this address of ours.
    SetUpCardAccount {
        connection: Id<Connection>,
        address: String,
    },
    /// Asks the provider about a payment by card, and does what the answer calls for. One with a
    /// number comes back until the payment is over.
    FollowPayment {
        payment: Id<Payment>,
        asked: Option<u32>,
    },
    /// Asks the provider which cards of a person it keeps.
    ReadCards {
        person: Id<Person>,
        merchant: Id<Merchant>,
    },
    /// Asks the provider to forget a card.
    RemoveCard(Id<PaymentMethod>),
    /// Asks the provider to pay money back, and then what became of it, in the same way.
    FollowRefund {
        refund: Id<Refund>,
        asked: Option<u32>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Notice {
    PasswordChanged,
    SecondFactorAdded,
    SecondFactorRemoved,
    PasskeyAdded,
    PasskeyRemoved,
    Card(CardNews),
}

/// What someone hears about the card their membership is charged to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardNews {
    /// It is tried again.
    Declined,
    /// It is not tried again.
    DeclinedTooOften,
    DeclinedForGood,
    /// The bank wants them to confirm it.
    BankAsks,
    /// There is a bill, and no card to charge it to.
    NoCard,
    /// Nobody paid in time, with or without a card.
    StandsStill,
    /// Nobody paid in time, and they were leaving.
    EndedUnpaid,
}

impl Effect {
    /// The name in the `kind` column.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::SendSignInCode(_) => "SendSignInCode",
            Self::SendNotice { .. } => "SendNotice",
            Self::DeleteFile { .. } => "DeleteFile",
            Self::GiveUpClip(_) => "GiveUpClip",
            Self::ForgetVisitors(_) => "ForgetVisitors",
            Self::RemindToPost { .. } => "RemindToPost",
            Self::SetUpCardAccount { .. } => "SetUpCardAccount",
            Self::FollowPayment { .. } => "FollowPayment",
            Self::FollowRefund { .. } => "FollowRefund",
            Self::ReadCards { .. } => "ReadCards",
            Self::RemoveCard(_) => "RemoveCard",
        }
    }
}

/// So far every effect may run twice without harm. The first that may not brings `repeat`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewEffect {
    pub id: Id<EffectRow>,
    pub effect: Effect,
    /// Adding the same key again keeps the first.
    pub once_key: String,
    /// The one outside thing it changes. Effects of one lane run one after the other.
    pub lane: String,
    /// It waits until this merchant is live. `None`: work for the company itself.
    pub merchant: Option<Id<Merchant>>,
    pub run_after: Timestamp,
    pub give_up_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimedEffect {
    pub id: Id<EffectRow>,
    pub effect: Effect,
    /// 1 for the first.
    pub attempt: u32,
    pub give_up_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectResult {
    Done,
    TryAgain {
        at: Timestamp,
        fault: ServiceFault,
    },
    /// A person must act first, such as to connect a service.
    NeedsPerson(ServiceFault),
    Failed(ServiceFault),
    /// No longer true or no longer wanted.
    Dropped,
}

pub trait EffectRepo {
    fn add(&self, effect: &NewEffect, at: Timestamp) -> Result<(), DbFault>;
    /// Takes effects that are due, each for no longer than until `lease_until`.
    fn claim_due(
        &self,
        now: Timestamp,
        lease_until: Timestamp,
        at_most: u8,
    ) -> Result<Vec<ClaimedEffect>, DbFault>;
    fn settle(&self, id: &Id<EffectRow>, result: &EffectResult) -> Result<(), DbFault>;
    /// When the next one is due.
    fn next_due(&self) -> Result<Option<Timestamp>, DbFault>;
}
