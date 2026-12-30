//! Calls to the studio's own websites and to those who host them.

use async_trait::async_trait;
use openmind_core::site::CalledAddress;

use crate::service::Written;

/// JSON, with what shows that it is ours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedCall {
    pub body: String,
    pub signature: String,
}

#[async_trait(?Send)]
pub trait Websites {
    /// `Done` means that the host said yes. Asking twice starts it twice, which harms nothing.
    async fn start_build(&self, at: &CalledAddress) -> Written<()>;

    /// Tells a server something, once. `Done` means that it said yes.
    async fn tell(&self, at: &CalledAddress, news: &SignedCall) -> Written<()>;
}
