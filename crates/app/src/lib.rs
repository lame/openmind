//! What people, agents and other software can do. Each action is one type with its facts, its
//! permission and its work. [`actions`] lists them all, and [`run`] is the one path that runs them.

pub mod action;
pub mod actions;
pub mod agents;
pub mod appointments;
pub mod backups;
pub mod before;
pub mod booking;
pub mod books;
pub mod card_accounts;
pub mod cash;
pub mod change_sets;
pub mod checkout;
pub mod company;
pub mod consents;
pub mod contacts;
mod courses;
pub mod credit;
pub mod discounts;
pub mod effects;
mod family;
mod form;
mod forms;
mod gift_cards;
mod homes;
pub mod instructors;
pub mod jobs;
pub mod levels;
pub mod live;
pub mod marketing;
pub mod mcp;
pub mod me;
pub mod memberships;
pub mod passes;
pub mod payouts;
pub mod people;
pub mod places;
mod plan;
pub mod prices;
pub mod products;
mod proposal;
pub mod run;
pub mod sales;
pub mod saved_cards;
pub mod schedule;
pub mod series;
pub mod services;
pub mod sessions;
pub mod sign_in;
pub mod tags;
pub mod team;
pub mod telling;
mod version;
mod words;

#[cfg(test)]
mod tests;
