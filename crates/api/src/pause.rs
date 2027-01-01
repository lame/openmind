//! A short rest between two pieces of long work.

use std::time::Duration;

use async_trait::async_trait;
use openmind_ports::backups::Breath;
use worker::Delay;

const PAUSE: Duration = Duration::from_millis(1);

/// Lets others go first, who share the one thread of the object.
#[derive(Clone, Copy, Debug)]
pub struct Pause;

#[async_trait(?Send)]
impl Breath for Pause {
    async fn take(&self) {
        Delay::from(PAUSE).await;
    }
}
