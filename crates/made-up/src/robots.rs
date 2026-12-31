//! The check for robots of a try-out studio. Its box has a made-up widget, which anyone can tick.

use async_trait::async_trait;
use openmind_core::robots::MADE_UP_ANSWER;
use openmind_core::secret::Secret;
use openmind_ports::robots::RobotChecks;
use openmind_ports::service::ServiceFault;

#[derive(Clone, Copy, Debug)]
pub struct MadeUpRobots;

#[async_trait(?Send)]
impl RobotChecks for MadeUpRobots {
    async fn is_person(&self, _: &Secret, answer: &Secret) -> Result<bool, ServiceFault> {
        Ok(answer.reveal() == MADE_UP_ANSWER)
    }
}
