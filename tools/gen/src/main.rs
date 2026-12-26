//! Prints the files made from the list of actions, as one JSON object of path and text.
//! `tools/gates/generate.ts` writes or compares them.

mod document;
mod permissions;
mod tools;

use openmind_app::actions::visit;
use serde_json::{Value, json};

fn pretty(value: &Value) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(value).map(|text| format!("{text}\n"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut document = document::Document::new();
    visit(&mut document);
    let mut tools = tools::Tools::default();
    visit(&mut tools);
    let mut permissions = permissions::Table::default();
    visit(&mut permissions);
    let files = json!({
        "generated/openapi.json": pretty(&document.finish())?,
        "generated/mcp-tools.json": pretty(&tools.finish())?,
        "generated/permissions.md": permissions.finish(),
    });
    println!("{files}");
    Ok(())
}
