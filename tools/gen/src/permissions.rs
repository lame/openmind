//! Who may do what, as a table, so a change of a permission is seen in review.

use std::fmt::{Debug, Write};

use openmind_app::action::{Command, Facts, Query};
use openmind_app::actions::Visit;
use openmind_core::access::Need;
use schemars::JsonSchema;

const HEAD: &str = "# Who may do what

Made from the list of actions by `npm run gen`. What an action asks for is worked out from its example.

| Action | Risk | A person needs | An agent needs | Called from |
| --- | --- | --- | --- | --- |
";

#[derive(Default)]
pub struct Table(String);

impl Table {
    fn add(&mut self, facts: &Facts, risk: &dyn Debug, need: &Need) {
        let agent = facts
            .scope
            .map_or_else(|| "only a person".to_owned(), |scope| format!("{scope:?}"));
        let Facts { name, from, .. } = facts;
        // Writing to a String cannot fail.
        writeln!(
            self.0,
            "| `{name}` | {risk:?} | `{need:?}` | {agent} | {from:?} |"
        )
        .ok();
    }

    pub fn finish(self) -> String {
        format!("{HEAD}{}", self.0)
    }
}

struct Reads;

impl Debug for Reads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Reads")
    }
}

impl Visit for Table {
    fn query<Q: Query<Answer: JsonSchema> + JsonSchema>(&mut self) {
        self.add(&Q::FACTS, &Reads, &Q::example().needs());
    }

    fn command<C: Command<Done: JsonSchema> + JsonSchema>(&mut self) {
        self.add(&C::FACTS, &C::RISK, &C::example().needs());
    }
}
