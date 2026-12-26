//! A provider that answers what a test tells it to, and time that passes only while waiting.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use async_trait::async_trait;
use jiff::SignedDuration;
use openmind_ports::ambient::Entropy;
use openmind_ports::http::{Answer, Http, Limits, NoAnswer, Pause, Request};
use openmind_ports::service::{CallReport, ServiceWatch};

use crate::ambient::SetClock;

pub type Reply = Result<Answer, NoAnswer>;

pub fn answer(status: u16, body: &str) -> Reply {
    answer_with(status, &[], body)
}

pub fn answer_with(status: u16, headers: &[(&str, &str)], body: &str) -> Reply {
    Ok(Answer {
        status,
        headers: headers
            .iter()
            .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
            .collect(),
        body: body.as_bytes().to_vec(),
    })
}

/// Gives the replies in order, and keeps what it was sent. A request too many gets no answer. A
/// reply of [`NoAnswer::TimedOut`] takes the whole deadline.
#[derive(Debug)]
pub struct ScriptedHttp {
    clock: Rc<SetClock>,
    replies: RefCell<VecDeque<Reply>>,
    sent: RefCell<Vec<(Request, Limits)>>,
}

impl ScriptedHttp {
    pub fn new(clock: Rc<SetClock>, replies: impl IntoIterator<Item = Reply>) -> Self {
        Self {
            clock,
            replies: RefCell::new(replies.into_iter().collect()),
            sent: RefCell::default(),
        }
    }

    pub fn sent(&self) -> Vec<(Request, Limits)> {
        self.sent.borrow().clone()
    }
}

#[async_trait(?Send)]
impl Http for ScriptedHttp {
    async fn send(&self, request: &Request, limits: Limits) -> Reply {
        self.sent.borrow_mut().push((request.clone(), limits));
        let reply = self.replies.borrow_mut().pop_front();
        let reply = reply.unwrap_or(Err(NoAnswer::ConnectionLost));
        if reply == Err(NoAnswer::TimedOut) {
            self.clock.pass(limits.deadline);
        }
        reply
    }
}

/// Waits by moving the clock.
#[async_trait(?Send)]
impl Pause for SetClock {
    async fn pause(&self, time: SignedDuration) {
        self.pass(time);
    }
}

/// Every byte is this one.
#[derive(Clone, Copy, Debug)]
pub struct SameByte(pub u8);

impl Entropy for SameByte {
    fn fill(&self, into: &mut [u8]) {
        into.fill(self.0);
    }
}

#[derive(Debug, Default)]
pub struct Reports(pub RefCell<Vec<CallReport>>);

impl ServiceWatch for Reports {
    fn saw(&self, report: CallReport) {
        self.0.borrow_mut().push(report);
    }
}
