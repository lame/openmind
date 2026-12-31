//! Bringing a studio in: the operator's ticket, the root key in memory, and the sealed copy.

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jiff::Timestamp;
use openmind_contract::sign_in::Token;
use openmind_core::keys::{RootKey, token_hash};
use openmind_core::moving::MoveTicket;
use openmind_core::offline::{SealingKey, Zeroizing};
use openmind_core::secret::Secret;
use openmind_ports::ambient::Entropy;
use openmind_ports::database::Database;

pub use openmind_contract::moving::{MoveTake, MoveTaken};

use crate::book::{Book, BookFault, Refusal, WaitingOperation};
use crate::operation::Step;
use crate::run::{Health, Host, Instance, MoveAnswer, MoveAsked, MovingSide, SealedKey};

/// What the old instance answered to `take`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakeAnswer {
    Taken(MoveTaken),
    Refused { status: u16, reason: Option<String> },
    NoAnswer,
}

/// The old side, over the network.
#[async_trait(?Send)]
pub trait OldSides {
    async fn take(&self, from: &str, take: &MoveTake) -> TakeAnswer;
}

/// What the ticket flow keeps and changes in the book.
#[async_trait(?Send)]
pub trait TicketBook {
    async fn waiting_at_ticket(
        &self,
        instance_id: &str,
    ) -> Result<Option<WaitingOperation>, BookFault>;
    async fn keep_sealed(
        &self,
        operation_id: &str,
        revision: i64,
        copy: &SealedKey,
        now: Timestamp,
    ) -> Result<(), BookFault>;
    async fn is_key_on_its_way(
        &self,
        operation_id: &str,
        revision: i64,
        now: Timestamp,
    ) -> Result<bool, BookFault>;
    async fn go_on(
        &self,
        operation_id: &str,
        revision: i64,
        now: Timestamp,
    ) -> Result<(), BookFault>;
}

#[async_trait(?Send)]
impl<D: Database> TicketBook for Book<D> {
    async fn waiting_at_ticket(
        &self,
        instance_id: &str,
    ) -> Result<Option<WaitingOperation>, BookFault> {
        self.waiting_at(instance_id, Step::WaitForTicket)
    }

    async fn keep_sealed(
        &self,
        operation_id: &str,
        revision: i64,
        copy: &SealedKey,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.keep_sealed_at(operation_id, revision, copy, now)
    }

    async fn is_key_on_its_way(
        &self,
        operation_id: &str,
        revision: i64,
        now: Timestamp,
    ) -> Result<bool, BookFault> {
        self.is_key_on_its_way_at(operation_id, revision, now)
    }

    async fn go_on(
        &self,
        operation_id: &str,
        revision: i64,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.move_on(operation_id, revision, Step::Look, now)
    }
}

/// What the operator's ticket request came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowOutcome {
    Begun,
    KeyOnItsWay,
    Refused(Refusal),
    Unavailable,
}

pub struct TicketAsk<'a> {
    pub instance: &'a Instance,
    pub instance_id: &'a str,
    pub ticket: &'a Secret,
    pub now: Timestamp,
}

impl std::fmt::Debug for TicketAsk<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TicketAsk(..)")
    }
}

pub struct TicketPorts<'a> {
    pub host: &'a dyn Host,
    pub old_sides: &'a dyn OldSides,
    pub book: &'a dyn TicketBook,
    pub entropy: &'a dyn Entropy,
    pub sealing: &'a SealingKey,
}

impl std::fmt::Debug for TicketPorts<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TicketPorts(..)")
    }
}

fn random_bytes<const N: usize>(entropy: &dyn Entropy) -> Zeroizing<[u8; N]> {
    let mut bytes = Zeroizing::new([0; N]);
    entropy.fill(&mut *bytes);
    bytes
}

fn own_address(instance: &Instance) -> String {
    format!("https://{}", instance.hostname)
}

fn take_refusal(status: u16, reason: Option<&str>) -> Refusal {
    if status == 404 {
        return Refusal::TicketUnknown;
    }
    match reason {
        Some(word) => Refusal::from_instance_word(word),
        None => Refusal::Refused,
    }
}

/// Hands the operator's ticket over, one step at a time, and saves what must outlast a crash.
pub async fn give_ticket(ports: TicketPorts<'_>, ask: &TicketAsk<'_>) -> FlowOutcome {
    let waiting = match ports.book.waiting_at_ticket(ask.instance_id).await {
        Ok(Some(waiting)) => waiting,
        Ok(None) => return FlowOutcome::Refused(Refusal::NotWaiting),
        Err(_) => return FlowOutcome::Unavailable,
    };
    let Ok(ticket) = MoveTicket::read(ask.ticket.reveal()) else {
        return FlowOutcome::Refused(Refusal::TicketNotGood);
    };
    let address = own_address(ask.instance);
    if ticket.from_address().eq_ignore_ascii_case(&address) {
        return FlowOutcome::Refused(Refusal::TicketNotGood);
    }
    let Ok(Some(health)) = ports.host.probe(ask.instance).await else {
        return FlowOutcome::Unavailable;
    };
    if let Some(moving) = &health.moving {
        if moving.side == MovingSide::New {
            return finish(ports.book, &waiting, ask.now).await;
        }
        return FlowOutcome::Refused(Refusal::NotEmpty);
    }
    match health.is_set_up {
        Some(false) => {}
        Some(true) => return FlowOutcome::Refused(Refusal::NotEmpty),
        None => return FlowOutcome::Unavailable,
    }
    let was_on_its_way = ports
        .book
        .is_key_on_its_way(&waiting.operation_id, waiting.revision, ask.now)
        .await
        .unwrap_or(false);
    let handover = Handover {
        ports,
        ask,
        waiting,
        ticket,
        address,
        health,
        was_on_its_way,
    };
    handover.run().await
}

struct Handover<'a> {
    ports: TicketPorts<'a>,
    ask: &'a TicketAsk<'a>,
    waiting: WaitingOperation,
    ticket: MoveTicket,
    address: String,
    health: Health,
    was_on_its_way: bool,
}

impl Handover<'_> {
    async fn run(&self) -> FlowOutcome {
        let claim =
            Secret::new(URL_SAFE_NO_PAD.encode(random_bytes::<32>(self.ports.entropy).as_slice()));
        let taken = match self.take(&claim).await {
            Ok(taken) => taken,
            Err(outcome) => return outcome,
        };
        let Some(root) = open_root(&self.ticket, &taken) else {
            return FlowOutcome::Refused(Refusal::WrongRootKey);
        };
        if self.health.has_root_key && self.health.root_key.as_deref() != Some(root.name().as_str())
        {
            return FlowOutcome::Refused(Refusal::WrongRootKey);
        }
        if let Err(outcome) = self.save_sealed(&root).await {
            return outcome;
        }
        let has_key = self.health.has_root_key
            && self.health.root_key.as_deref() == Some(root.name().as_str());
        if !has_key {
            return self.give_key(&root).await;
        }
        self.begin(claim).await
    }

    async fn take(&self, claim: &Secret) -> Result<MoveTaken, FlowOutcome> {
        let take = MoveTake {
            take: Token(self.ticket.take()),
            origin: self.address.clone(),
            claim_hash: token_hash(claim.reveal()),
        };
        match self
            .ports
            .old_sides
            .take(self.ticket.from_address(), &take)
            .await
        {
            TakeAnswer::Taken(taken) => Ok(taken),
            TakeAnswer::Refused { status, reason } => Err(FlowOutcome::Refused(take_refusal(
                status,
                reason.as_deref(),
            ))),
            TakeAnswer::NoAnswer => Err(FlowOutcome::Unavailable),
        }
    }

    async fn save_sealed(&self, root: &RootKey) -> Result<(), FlowOutcome> {
        let Ok(sealed) = self.ports.sealing.seal(
            &self.ask.instance.script,
            root,
            random_bytes::<32>(self.ports.entropy),
        ) else {
            return Err(FlowOutcome::Unavailable);
        };
        let copy = SealedKey {
            root_key: root.name(),
            offline_key: self.ports.sealing.name(),
            sealed,
        };
        self.ports
            .book
            .keep_sealed(
                &self.waiting.operation_id,
                self.waiting.revision,
                &copy,
                self.ask.now,
            )
            .await
            .map_err(|_| FlowOutcome::Unavailable)
    }

    async fn give_key(&self, root: &RootKey) -> FlowOutcome {
        if !self.was_on_its_way
            && self
                .ports
                .host
                .put_secret(&self.ask.instance.script, "ROOT_SECRET", &root.text())
                .await
                .is_err()
        {
            return FlowOutcome::Unavailable;
        }
        FlowOutcome::KeyOnItsWay
    }

    async fn begin(&self, claim: Secret) -> FlowOutcome {
        let asked = MoveAsked::Begin {
            from: self.ticket.from_address().to_owned(),
            address: self.address.clone(),
            claim,
        };
        match self.ports.host.move_door(self.ask.instance, asked).await {
            Ok(MoveAnswer::Stands(_)) => finish(self.ports.book, &self.waiting, self.ask.now).await,
            Ok(MoveAnswer::Refused { code, reason }) => {
                FlowOutcome::Refused(Refusal::from_instance_answer(&code, &reason))
            }
            Ok(MoveAnswer::NotThere) | Err(_) => FlowOutcome::Unavailable,
        }
    }
}

fn open_root(ticket: &MoveTicket, taken: &MoveTaken) -> Option<RootKey> {
    let root = ticket.open_root(&taken.sealed_root).ok()?;
    (root.name() == taken.root_key_name).then_some(root)
}

async fn finish(book: &dyn TicketBook, waiting: &WaitingOperation, now: Timestamp) -> FlowOutcome {
    match book
        .go_on(&waiting.operation_id, waiting.revision, now)
        .await
    {
        Ok(()) => FlowOutcome::Begun,
        Err(_) => FlowOutcome::Unavailable,
    }
}

/// Whether the answer was a refusal that means the instance already did what was asked.
pub fn is_over_refusal(answer: &MoveAnswer) -> bool {
    matches!(answer, MoveAnswer::Refused { reason, .. } if reason == "over")
}

/// The refusal to show for an answer of the new side.
pub fn refused_answer(answer: &MoveAnswer) -> Option<Refusal> {
    match answer {
        MoveAnswer::Refused { code, reason } => Some(Refusal::from_instance_answer(code, reason)),
        MoveAnswer::Stands(_) | MoveAnswer::NotThere => None,
    }
}

#[cfg(test)]
mod tests;
