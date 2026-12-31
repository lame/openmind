//! The rules of the managed service (docs/design/09-hosting.md, "Managed"). So far they run only in
//! tests: the Workers around them, their database and the real `Host` come later. None of it reads a
//! clock or the network by itself.

pub mod invoice;
pub mod operation;
pub mod overdue;
pub mod rollout;
pub mod run;
