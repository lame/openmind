//! What people, agents and other software can do. Each action is one type with its facts, its
//! permission and its work. [`actions`] lists them all, and [`run`] is the one path that runs them.

pub mod action;
pub mod actions;
pub mod company;
pub mod mcp;
pub mod run;

#[cfg(test)]
mod tests;
