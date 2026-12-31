//! The managed service (docs/design/09-hosting.md, "Managed"): its rules, its database in [`book`],
//! and Cloudflare as its [`run::Host`] in [`cloudflare`]. The Workers around it are `crates/control`
//! and `crates/front`. None of it reads a clock or the network by itself.

pub mod book;
pub mod cloudflare;
pub mod door;
pub mod health;
pub mod invoice;
pub mod life;
pub mod month;
pub mod move_in;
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
