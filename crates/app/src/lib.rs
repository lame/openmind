//! What people, agents and other software can do. Each action is one type with its facts, its
//! permission and its work. [`actions`] lists them all, and [`run`] is the one path that runs them.

pub mod action;
pub mod actions;
pub mod books;
pub mod company;
pub mod contacts;
pub mod effects;
mod form;
pub mod levels;
pub mod marketing;
pub mod mcp;
pub mod me;
pub mod people;
pub mod places;
pub mod run;
pub mod services;
pub mod sign_in;
pub mod tags;
pub mod team;
mod words;

#[cfg(test)]
mod tests;
