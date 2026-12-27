//! The API description, in `OpenAPI` 3.1.

use openmind_app::action::{CalledFrom, Command, Facts, Query};
use openmind_app::actions::Visit;
use openmind_contract::problem::Problem;
use schemars::generate::SchemaSettings;
use schemars::transform::RecursiveTransform;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde_json::{Map, Value, json};

pub struct Document {
    schemas: SchemaGenerator,
    paths: Map<String, Value>,
}

fn content(schema: &impl serde::Serialize) -> Value {
    json!({ "application/json": { "schema": schema } })
}

/// Says "this and that" for a choice that points to another type and adds the word that tells it
/// apart. It means the same, and the makers of types from this description overlook the short form.
fn both_parts(schema: &mut Schema) {
    let Some(object) = schema.as_object_mut() else {
        return;
    };
    if !(object.contains_key("$ref") && object.contains_key("properties")) {
        return;
    }
    let target = object.remove("$ref");
    let own = ["type", "properties", "required"];
    let own = own.map(|key| (key.to_owned(), object.remove(key).unwrap_or_default()));
    let own: Map<String, Value> = own.into_iter().collect();
    object.insert("allOf".to_owned(), json!([{ "$ref": target }, own]));
}

impl Document {
    pub fn new() -> Self {
        let settings = SchemaSettings::draft2020_12().with(|settings| {
            settings.definitions_path = "/components/schemas".into();
            settings.meta_schema = None;
        });
        let settings = settings.with_transform(RecursiveTransform(both_parts));
        Self {
            schemas: settings.into_generator(),
            paths: Map::new(),
        }
    }

    /// What both kinds of action share.
    fn describe<Answer: JsonSchema>(&mut self, facts: &Facts) -> Value {
        json!({
            "operationId": facts.name,
            "summary": facts.title,
            "description": facts.description,
            "x-studio-sites": facts.from == CalledFrom::StudioSites,
            "responses": {
                "200": {
                    "description": "Done",
                    "content": content(&self.schemas.subschema_for::<Answer>()),
                },
                "default": {
                    "description": "A problem",
                    "content": content(&self.schemas.subschema_for::<Problem>()),
                },
            },
        })
    }

    /// Each field of a query, as a part of its address.
    fn inputs<Q: JsonSchema>(&mut self) -> Vec<Value> {
        let schema: Value = Q::json_schema(&mut self.schemas).into();
        let required = |name: &str| {
            let names = schema.get("required").and_then(Value::as_array);
            names.is_some_and(|names| names.iter().any(|one| one == name))
        };
        let fields = schema.get("properties").and_then(Value::as_object);
        let inputs = fields.into_iter().flatten().map(|(name, field)| {
            json!({ "name": name, "in": "query", "required": required(name), "schema": field })
        });
        inputs.collect()
    }

    pub fn finish(mut self) -> Value {
        json!({
            "openapi": "3.1.0",
            "info": { "title": "Openmind", "version": "1" },
            "paths": self.paths,
            "components": { "schemas": self.schemas.take_definitions(true) },
        })
    }
}

impl Visit for Document {
    fn query<Q: Query<Answer: JsonSchema> + JsonSchema>(&mut self) {
        let mut operation = self.describe::<Q::Answer>(&Q::FACTS);
        let inputs = self.inputs::<Q>();
        if let Some(fields) = operation.as_object_mut().filter(|_| !inputs.is_empty()) {
            fields.insert("parameters".to_owned(), inputs.into());
        }
        self.paths
            .insert(Q::FACTS.path.to_owned(), json!({ "get": operation }));
    }

    fn command<C: Command<Done: JsonSchema> + JsonSchema>(&mut self) {
        let mut operation = self.describe::<C::Done>(&C::FACTS);
        if let Some(fields) = operation.as_object_mut() {
            let mut body = content(&self.schemas.subschema_for::<C>());
            if let Some(json) = body
                .pointer_mut("/application~1json")
                .and_then(Value::as_object_mut)
            {
                json.insert("example".to_owned(), json!(C::example()));
            }
            fields.insert(
                "requestBody".to_owned(),
                json!({ "required": true, "content": body }),
            );
            fields.insert("parameters".to_owned(), json!([idempotency_key()]));
        }
        self.paths
            .insert(C::FACTS.path.to_owned(), json!({ "post": operation }));
    }
}

fn idempotency_key() -> Value {
    json!({
        "name": "Idempotency-Key",
        "in": "header",
        "required": true,
        "description": "Made once for each press of a button. The same key and request give the first answer again.",
        "schema": { "type": "string", "minLength": 16, "maxLength": 128 },
    })
}
