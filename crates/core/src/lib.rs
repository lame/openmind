//! The rules of Openmind, kept apart from Cloudflare so they run and are tested anywhere.
//!
//! Nothing here reads a clock, a network or a database: the caller passes the time in.

pub mod access;
pub mod agent;
pub mod appointment;
pub mod backup;
pub mod booking;
pub mod books;
pub mod busy;
pub mod card_account;
pub mod clip;
pub mod contact;
pub mod course;
pub mod experiment;
pub mod form;
pub mod id;
pub mod keys;
pub mod level;
pub mod locale;
pub mod media;
pub mod membership;
pub mod merchant;
pub mod money;
pub mod order;
pub mod outside;
pub mod pass;
pub mod passkey;
pub mod password;
pub mod payment;
pub mod picture;
pub mod posting;
pub mod product;
pub mod role;
pub mod schedule;
pub mod search;
pub mod secret;
pub mod service;
pub mod sign_in;
pub mod signed;
pub mod slug;
pub mod social;
pub mod split;
pub mod studio;
pub mod tax;
pub mod totp;
pub mod zone;
