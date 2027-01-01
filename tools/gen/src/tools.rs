//! The same actions for agents. One that only a person may do is left out.

use openmind_app::action::{Command, Facts, Query, Risk};
use openmind_app::actions::Visit;
use schemars::generate::SchemaSettings;
use schemars::transform::RecursiveTransform;
use schemars::{JsonSchema, Schema};
use serde_json::{Value, json};

#[derive(Default)]
pub struct Tools(Vec<Value>);

/// An agent reads the pattern and the limits. The name of the form is for the web app's words.
fn without_forms(schema: &mut Schema) {
    schema.remove("x-typed");
}

/// Complete in itself, because a tool has no shared part to point to.
fn schema<T: JsonSchema>() -> Value {
    let settings = SchemaSettings::draft2020_12().with(|settings| {
        settings.inline_subschemas = true;
        settings.meta_schema = None;
    });
    let settings = settings.with_transform(RecursiveTransform(without_forms));
    settings.into_generator().into_root_schema_for::<T>().into()
}

impl Tools {
    fn add<Input: JsonSchema, Answer: JsonSchema>(&mut self, facts: &Facts, hints: &Value) {
        if facts.scope.is_none() {
            return;
        }
        self.0.push(json!({
            "name": facts.name,
            "title": facts.title,
            "description": facts.description,
            "inputSchema": schema::<Input>(),
            "outputSchema": schema::<Answer>(),
            "annotations": hints,
        }));
    }

    pub fn finish(self) -> Vec<Value> {
        self.0
    }
}

impl Visit for Tools {
    fn query<Q: Query<Answer: JsonSchema> + JsonSchema>(&mut self) {
        let hints = json!({ "readOnlyHint": true, "openWorldHint": false });
        self.add::<Q, Q::Answer>(&Q::FACTS, &hints);
    }

    fn command<C: Command<Done: JsonSchema> + JsonSchema>(&mut self) {
        let hints = json!({
            "readOnlyHint": false,
            "destructiveHint": C::RISK > Risk::Change,
            "idempotentHint": true,
            "openWorldHint": C::RISK == Risk::ReachesPeople,
        });
        self.add::<C, C::Done>(&C::FACTS, &hints);
    }
}
