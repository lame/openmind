//! A phone network for tests.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use async_trait::async_trait;
use openmind_core::texting::{Registration, TextKeys};
use openmind_ports::service::{FaultKind, SafeCode, Service, ServiceFault, Step, Written};
use openmind_ports::texts::{
    AccountSeen, OTHER_ACCOUNT, OutgoingText, TextAccount, TextTaken, Texting,
};

/// Keeps what is sent, or fails in the ways it is told to, one for each text.
#[derive(Debug, Default)]
pub struct Network {
    pub sent: RefCell<Vec<OutgoingText>>,
    /// What becomes of the next ones. After that they all go out.
    pub outcomes: RefCell<VecDeque<Written<TextTaken>>>,
    /// The ids of the messages that were deleted.
    pub deleted: RefCell<Vec<String>>,
    /// What becomes of the next deletions. After that they all go.
    pub remove_outcomes: RefCell<VecDeque<Written<()>>>,
    /// Why the account cannot be looked at.
    pub closed: RefCell<Option<FaultKind>>,
    /// The numbers belong to another account than the one that was typed.
    pub is_foreign: Cell<bool>,
    pub registration: RefCell<Option<Registration>>,
    /// Where the answers go. It keeps the first address it is given.
    pub answers: RefCell<Option<String>>,
}

#[derive(Clone, Debug, Default)]
pub struct Phones(pub Rc<Network>);

pub fn text_fault(kind: FaultKind, code: Option<&str>) -> ServiceFault {
    ServiceFault {
        service: Service::Twilio,
        step: Step("twilio.send"),
        kind,
        status: None,
        code: code.and_then(SafeCode::read),
        retry_after: None,
    }
}

impl Texting for Phones {
    fn open(&self, _keys: TextKeys) -> Rc<dyn TextAccount> {
        Rc::new(self.clone())
    }
}

#[async_trait(?Send)]
impl TextAccount for Phones {
    async fn look(&self, answers: &str) -> Result<AccountSeen, ServiceFault> {
        if let Some(kind) = *self.0.closed.borrow() {
            return Err(text_fault(kind, None));
        }
        if self.0.is_foreign.get() {
            return Err(text_fault(FaultKind::NotFound, Some(OTHER_ACCOUNT)));
        }
        let mut there = self.0.answers.borrow_mut();
        let there = there.get_or_insert_with(|| answers.to_owned());
        Ok(AccountSeen {
            registration: self.0.registration.borrow().unwrap_or(Registration::None),
            hears: there == answers,
        })
    }

    async fn send(&self, text: &OutgoingText) -> Written<TextTaken> {
        let outcome = self.0.outcomes.borrow_mut().pop_front();
        if !matches!(outcome, Some(Written::Not(_))) {
            self.0.sent.borrow_mut().push(text.clone());
        }
        let id = format!("SM{}", self.0.sent.borrow().len());
        outcome.unwrap_or(Written::Done(TextTaken { id }))
    }

    async fn remove(&self, id: &str) -> Written<()> {
        let outcome = self.0.remove_outcomes.borrow_mut().pop_front();
        if !matches!(outcome, Some(Written::Not(_))) {
            self.0.deleted.borrow_mut().push(id.to_owned());
        }
        outcome.unwrap_or(Written::Done(()))
    }
}
