//! The database: migrations, and the SQL behind the repository traits. Written against
//! [`openmind_ports::database`], so it runs in the Durable Object and, in tests, on rusqlite.

mod columns;
pub mod migrations;
pub mod repos;
