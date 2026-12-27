//! A mailbox for tests.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use async_trait::async_trait;
use openmind_ports::messages::{MarketingMessage, MessageSender, OutgoingMessage};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};

/// Keeps what is sent, or fails in the ways it is told to, one for each message.
#[derive(Debug, Default)]
pub struct Mailbox {
    pub sent: RefCell<Vec<OutgoingMessage>>,
    pub faults: RefCell<Vec<FaultKind>>,
    /// Marketing that arrived here, also what was handed over twice.
    pub marketing: RefCell<Vec<MarketingMessage>>,
    /// What becomes of the next ones with marketing. After that they all go out.
    pub outcomes: RefCell<VecDeque<Written<()>>>,
    /// Like a service that would send the same one with marketing twice.
    pub forgets: Cell<bool>,
}

#[async_trait(?Send)]
impl MessageSender for Mailbox {
    async fn send(&self, message: &OutgoingMessage) -> Written<()> {
        let fault = self.faults.borrow_mut().pop();
        if let Some(kind) = fault {
            return Written::Not(ServiceFault {
                service: Service::CloudflareEmail,
                step: Step("cloudflare_email.send"),
                kind,
                status: None,
                code: None,
                retry_after: None,
            });
        }
        self.sent.borrow_mut().push(message.clone());
        Written::Done(())
    }

    fn takes_marketing(&self) -> bool {
        true
    }

    fn knows_marketing_again(&self) -> bool {
        !self.forgets.get()
    }

    async fn send_marketing(&self, message: &MarketingMessage) -> Written<()> {
        let outcome = self.outcomes.borrow_mut().pop_front();
        if !matches!(outcome, Some(Written::Not(_))) {
            self.marketing.borrow_mut().push(message.clone());
        }
        outcome.unwrap_or(Written::Done(()))
    }
}
