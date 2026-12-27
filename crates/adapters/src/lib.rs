//! One module for each outside service, all built on [`client::ServiceClient`].

pub mod amazon;
pub mod client;
pub mod live_variables;
mod mail_news;
pub mod outside_sign_in;
pub mod programs;
pub mod resend;
pub mod stripe;
