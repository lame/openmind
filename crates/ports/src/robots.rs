//! The service that tells a person from a program.

use async_trait::async_trait;
use openmind_core::secret::Secret;

use crate::service::ServiceFault;

#[async_trait(?Send)]
pub trait RobotChecks {
    /// Whether this answer of the widget in the browser is a person's. Each is good once, and for
    /// some minutes. A fault says nothing about who is there.
    async fn is_person(&self, secret: &Secret, answer: &Secret) -> Result<bool, ServiceFault>;
}
