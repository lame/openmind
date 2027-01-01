//! The database: migrations, and the SQL behind the repository traits. Written against
//! [`openmind_ports::database`], so it runs in the Durable Object and, in tests, on rusqlite.

pub mod apart;
pub mod backup;
pub mod bench;
mod columns;
pub mod exchange;
pub mod ledger;
mod level;
pub mod migrations;
mod replace;
pub mod repos;
pub mod way_back;
