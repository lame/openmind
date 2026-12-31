//! Prints the files made from the list of actions, as one JSON object of path and text.
//! `tools/gates/generate.ts` writes or compares them.

mod cases;
mod document;
mod permissions;
mod problems;
mod tools;

use openmind_app::actions::visit;
use serde_json::{Value, json};

fn pretty(value: &Value) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(value).map(|text| format!("{text}\n"))
}

/// One line for each, because the server carries this file and spaces would make it twice as large.
fn lines(all: &[Value]) -> Result<String, serde_json::Error> {
    let lines: Result<Vec<_>, _> = all.iter().map(serde_json::to_string).collect();
    Ok(format!("[\n{}\n]\n", lines?.join(",\n")))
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
        "generated/mcp-tools.json": lines(&tools.finish())?,
        "generated/problems.json": pretty(&problems::list()?)?,
        "generated/flag-cases.json": cases::cases()?,
        "generated/permissions.md": permissions.finish(),
    });
    println!("{files}");
    Ok(())
}
