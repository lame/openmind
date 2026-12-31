//! What the news of every email service has in common.

use jiff::Timestamp;

/// News can come hours late, and after an answer that got lost it comes again.
pub fn happened(said: Option<&str>, now: Timestamp) -> Timestamp {
    let said = said.and_then(|said| said.parse::<Timestamp>().ok());
    said.map_or(now, |said| said.min(now))
}
