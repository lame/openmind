//! Every problem code, with what it means and what a website does then.

use openmind_contract::next::Next;
use openmind_contract::problem::ProblemCode;
use schemars::{JsonSchema, schema_for};
use serde_json::{Value, json};

/// Each name of a list, with its comment. The schema has those with a comment one by one, and those
/// without one together.
fn names<T: JsonSchema>() -> Vec<(Value, Value)> {
    let schema: Value = schema_for!(T).into();
    let kinds = schema.get("oneOf").and_then(Value::as_array);
    let mut found = Vec::new();
    for kind in kinds.into_iter().flatten() {
        let means = kind.get("description").cloned().unwrap_or_default();
        let alone = kind.get("const").into_iter();
        let together = kind.get("enum").and_then(Value::as_array);
        let named = alone.chain(together.into_iter().flatten());
        found.extend(named.map(|name| (name.clone(), means.clone())));
    }
    found
}

pub fn list() -> Result<Value, serde_json::Error> {
    let next = names::<Next>().into_iter();
    let next = next.map(|(name, means)| json!({ "next": name, "do": means }));
    let mut codes = Vec::new();
    for (name, means) in names::<ProblemCode>() {
        let code: ProblemCode = serde_json::from_value(name)?;
        codes.push(json!({
            "code": code,
            "status": code.status(),
            "next": code.next(),
            "means": means,
        }));
    }
    Ok(json!({ "next": next.collect::<Vec<_>>(), "codes": codes }))
}
