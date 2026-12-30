//! Calls to the studio's own websites and to those who host them.

use async_trait::async_trait;
use openmind_core::site::CalledAddress;

use crate::service::{FaultKind, Service, ServiceFault, Step, Written};

/// JSON, with what shows that it is ours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedCall {
    pub body: String,
    pub signature: String,
}

/// Nothing was sent, because no address can be read.
pub fn unusable(step: Step) -> ServiceFault {
    ServiceFault {
        service: Service::Webhook,
        step,
        kind: FaultKind::Refused,
        status: None,
        code: None,
        retry_after: None,
    }
}

#[async_trait(?Send)]
pub trait Websites {
    /// `Done` means that the host said yes. Asking twice starts it twice, which harms nothing.
    async fn start_build(&self, at: &CalledAddress) -> Written<()>;

    /// Tells a server something, once. `Done` means that it said yes.
    async fn tell(&self, at: &CalledAddress, news: &SignedCall) -> Written<()>;
}
