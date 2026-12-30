//! The rules of the managed service (docs/design/09-hosting.md, "Managed"). Their database is in
//! [`book`]; the Workers around them and the real `Host` come later. None of it reads a clock or
//! the network by itself.

pub mod book;
pub mod cloudflare;
pub mod door;
pub mod health;
pub mod invoice;
pub mod life;
pub mod month;
pub mod operation;
pub mod overdue;
pub mod package;
pub mod rollout;
pub mod run;
pub mod usage;

#[cfg(test)]
mod fake;

mod words;

pub use book::run_due;
