//! Every fault of our own goes through here: into the logs at Cloudflare, and to the operator's
//! monitoring, if there is one.

use std::fmt::Display;

use openmind_contract::problem::ProblemCode;
use openmind_core::telemetry::{About, Plain};
use openmind_platform::ambient::WorkerClock;
use openmind_platform::recording::note;
use openmind_ports::ambient::Clock as _;

/// An answer that refuses something, before it goes out.
pub(crate) fn answers(code: ProblemCode) {
    note(|work| work.is_expected = code.is_expected());
}

pub(crate) fn log(part: &'static str, fault: &dyn Plain) {
    worker::console_error!("{part}: {fault}");
    note(|work| work.failed(part, About::plain(fault), WorkerClock.now()));
}

/// The person who met it was shown the reference, and may tell it to whoever helps.
pub(crate) fn log_known(reference: &str, fault: &dyn Plain) {
    worker::console_error!("{reference}: {fault}");
    let about = About::plain(fault).known_as(reference);
    note(|work| work.failed("action", about, WorkerClock.now()));
}

/// The platform chose the words, so they stay in the logs at Cloudflare.
pub(crate) fn log_platform(part: &'static str, error: &dyn Display) {
    worker::console_error!("{part}: {error}");
    note(|work| work.failed(part, About::default(), WorkerClock.now()));
}
