//! Reads what a program says about itself at its own address.

use async_trait::async_trait;
use openmind_core::agent::Program;

use crate::http::Url;
use crate::service::ServiceFault;

#[async_trait(?Send)]
pub trait Programs {
    async fn describe(&self, address: Url) -> Result<Program, ServiceFault>;
}
