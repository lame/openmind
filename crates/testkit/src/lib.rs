//! Fakes for the ports, and the tests every version of a port must pass. Only tests use this
//! crate, so a wrong answer panics.

#[cfg(not(target_arch = "wasm32"))]
pub mod sqlite;

pub mod ambient;
pub mod archive;
pub mod database_suite;
pub mod files;
pub mod http;
pub mod messages;
pub mod stripe;
pub mod websites;
