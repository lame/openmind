//! The rules of who may do what, and the engine that reads them: docs/design/27-access.md.
//! The rules stand in `rules/`. Those of permissions, and the groups of actions, are made from the
//! list of actions by `npm run gen`.

mod facts;
mod names;
mod rules;
#[cfg(test)]
mod tests;

pub use rules::{ACTIONS, RULES, Rules};
