//! Calls to the studio's own websites and to those who host them.

use async_trait::async_trait;
use openmind_core::site::CalledAddress;

use crate::service::Written;

#[async_trait(?Send)]
pub trait Websites {
    /// `Done` means that the host said yes. Asking twice starts it twice, which harms nothing.
    async fn start_build(&self, at: &CalledAddress) -> Written<()>;
}
