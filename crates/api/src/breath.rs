//! Lets others in between two pieces of longer work. Nobody is served while the database is read or
//! written, and the clock stands still meanwhile.

use std::time::Duration;

use jiff::Timestamp;
use openmind_platform::ambient::WorkerClock;
use openmind_ports::ambient::Clock;
use worker::Delay;

const SHORTEST: Duration = Duration::from_millis(10);
const LONGEST: Duration = Duration::from_millis(500);

/// Waits as long as the piece took that began at this time, and a short moment at least. What others
/// did meanwhile counts too, so it steps back further the busier the studio is. Answers what time it is
/// then.
pub async fn take(since: Timestamp) -> Timestamp {
    Delay::from(SHORTEST).await;
    // Only now has the clock moved, and the moment just waited is in it.
    let passed = WorkerClock.now().duration_since(since).unsigned_abs();
    let took = passed.saturating_sub(SHORTEST).min(LONGEST);
    let more = took.saturating_sub(SHORTEST);
    if !more.is_zero() {
        Delay::from(more).await;
    }
    WorkerClock.now()
}
