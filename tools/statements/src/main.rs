//! `openmind-statements < written-out.rs`: the statements in it, as JSON.

use std::io::{self, Read, Write};

use openmind_statements::find;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut source = String::new();
    io::stdin().read_to_string(&mut source)?;
    let found = find(&source)?;
    if found.is_empty() {
        return Err("no statement found: the compiler wrote nothing out".into());
    }
    writeln!(io::stdout(), "{}", serde_json::to_string(&found)?)?;
    Ok(())
}
