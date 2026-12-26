//! What Openmind needs from the outside, as traits named for the need. `testkit` has a fake of
//! each, and one set of tests that the fake and the real one must both pass.

pub mod ambient;
pub mod database;
pub mod http;
pub mod repos;
pub mod service;
