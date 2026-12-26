//! The rules of Openmind, kept apart from Cloudflare so they run and are tested anywhere.
//!
//! Nothing here reads a clock, a network or a database: the caller passes the time in.

pub mod busy;
pub mod id;
pub mod money;
pub mod secret;
pub mod signed;
pub mod split;
pub mod zone;
