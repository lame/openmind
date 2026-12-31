//! Websites and their hosts, for tests.

use std::cell::{Cell, RefCell};

use async_trait::async_trait;
use openmind_core::site::CalledAddress;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};
use openmind_ports::websites::{SignedCall, Websites};

/// Keeps which builds were started, or refuses in the ways it is told to, one for each call.
#[derive(Debug, Default)]
pub struct SomeWebsites {
    pub built: RefCell<Vec<String>>,
    pub told: RefCell<Vec<(String, SignedCall)>>,
    /// So many calls go well before the faults begin.
    pub yes_first: Cell<u32>,
    pub faults: RefCell<Vec<FaultKind>>,
}

impl SomeWebsites {
    fn answer(&self) -> Written<()> {
        if let Some(left) = self.yes_first.get().checked_sub(1) {
            self.yes_first.set(left);
            return Written::Done(());
        }
        self.faults
            .borrow_mut()
            .pop()
            .map_or(Written::Done(()), |kind| {
                Written::Not(ServiceFault {
                    service: Service::Webhook,
                    step: Step("websites.test"),
                    kind,
                    status: None,
                    code: None,
                    retry_after: None,
                })
            })
    }
}

#[async_trait(?Send)]
impl Websites for SomeWebsites {
    async fn start_build(&self, at: &CalledAddress) -> Written<()> {
        self.built.borrow_mut().push(at.as_str().to_owned());
        self.answer()
    }

    async fn tell(&self, at: &CalledAddress, news: &SignedCall) -> Written<()> {
        let told = (at.as_str().to_owned(), news.clone());
        self.told.borrow_mut().push(told);
        self.answer()
    }
}
