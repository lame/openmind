//! The database: migrations, and the SQL behind the repository traits. Written against
//! [`openmind_ports::database`], so it runs in the Durable Object and, in tests, on rusqlite.

pub mod backup;
mod columns;
pub mod ledger;
pub mod migrations;
mod replace;
pub mod repos;
