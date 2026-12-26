//! Changes the code that a person brings back from another service for an answer about them.

use async_trait::async_trait;
use openmind_core::outside::Provider;
use openmind_core::secret::Secret;

use crate::service::ServiceFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeExchange {
    pub provider: Provider,
    pub client_id: String,
    pub client_secret: Secret,
    pub code: Secret,
    /// Shows that we are the one who sent the person there.
    pub verifier: Secret,
    /// The same address the person was told to come back to.
    pub return_address: String,
}

#[async_trait(?Send)]
pub trait OutsideSignIn {
    /// The ID token. The code works once, so this is never sent twice.
    async fn exchange(&self, exchange: &CodeExchange) -> Result<Secret, ServiceFault>;
}
