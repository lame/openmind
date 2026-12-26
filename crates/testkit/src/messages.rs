//! A mailbox for tests.

use std::cell::RefCell;

use async_trait::async_trait;
use openmind_ports::messages::{MessageSender, OutgoingMessage};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};

/// Keeps what is sent, or fails in the ways it is told to, one for each message.
#[derive(Debug, Default)]
pub struct Mailbox {
    pub sent: RefCell<Vec<OutgoingMessage>>,
    pub faults: RefCell<Vec<FaultKind>>,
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
}
