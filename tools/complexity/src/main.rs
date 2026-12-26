//! `openmind-complexity <limit> <file or folder>...`: fails when a function is over the limit.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use openmind_complexity::measure;

type Failure = Box<dyn std::error::Error>;

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(failure) => {
            // With nowhere left to write, the exit code still says it failed.
            writeln!(io::stderr(), "complexity: {failure}").ok();
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool, Failure> {
    let mut arguments = std::env::args().skip(1);
    let limit: u32 = arguments.next().ok_or("give the limit first")?.parse()?;
    let mut files = Vec::new();
    for root in arguments {
        collect(Path::new(&root), &mut files)?;
    }
    if files.is_empty() {
        return Err("no Rust file to check".into());
    }
    files.sort();
    let mut within = true;
    for file in &files {
        within &= check(file, limit)?;
    }
    Ok(within)
}

fn collect(path: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            collect(&entry?.path(), files)?;
        }
    } else if path.extension().is_some_and(|extension| extension == "rs") {
        files.push(path.to_path_buf());
    }
    Ok(())
}

fn check(file: &Path, limit: u32) -> Result<bool, Failure> {
    let functions = measure(&fs::read_to_string(file)?)
        .map_err(|error| format!("{}: {error}", file.display()))?;
    let mut within = true;
    for function in functions
        .iter()
        .filter(|function| function.complexity > limit)
    {
        within = false;
        writeln!(
            io::stderr(),
            "{}:{}: `{}` has a complexity of {}; the limit is {limit}. Split it.",
            file.display(),
            function.line,
            function.name,
            function.complexity,
        )?;
    }
    Ok(within)
}
