//! Websites and their hosts, for tests.

use std::cell::RefCell;

use async_trait::async_trait;
use openmind_core::site::CalledAddress;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};
use openmind_ports::websites::Websites;

/// Keeps which builds were started, or refuses in the ways it is told to, one for each call.
#[derive(Debug, Default)]
pub struct SomeWebsites {
    pub built: RefCell<Vec<String>>,
    pub faults: RefCell<Vec<FaultKind>>,
}

#[async_trait(?Send)]
impl Websites for SomeWebsites {
    async fn start_build(&self, at: &CalledAddress) -> Written<()> {
        self.built.borrow_mut().push(at.as_str().to_owned());
        match self.faults.borrow_mut().pop() {
            None => Written::Done(()),
            Some(kind) => Written::Not(ServiceFault {
                service: Service::Webhook,
                step: Step("websites.start_build"),
                kind,
                status: None,
                code: None,
                retry_after: None,
            }),
        }
    }
}
