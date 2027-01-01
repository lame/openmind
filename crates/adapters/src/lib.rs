//! One module for each outside service, all built on [`client::ServiceClient`].

pub mod amazon;
pub mod client;
mod cloudflare;
pub mod google;
pub mod linked;
pub mod live_variables;
mod mail_news;
pub mod mailchimp;
pub mod mindbody;
pub mod move_side;
pub mod old_systems;
pub mod outside_sign_in;
pub mod programs;
pub mod realtime;
pub mod resend;
pub mod stream;
pub mod stripe;
pub mod telemetry;
pub mod turnstile;
pub mod twilio;
pub mod websites;
