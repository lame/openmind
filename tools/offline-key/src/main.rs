//! Makes the offline key of the managed service and opens the root keys sealed to it.
//!
//! It runs on a computer without network and never prints the private half.

mod check;
mod copies;
mod fail;
mod keyfile;
mod open;

use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::path::Path;

use crate::fail::Failed;

fn parse_company(arg: &OsStr) -> Result<&str, Failed> {
    arg.to_str().ok_or(Failed::Usage)
}

fn open_command(
    file: &OsStr,
    copies: &OsStr,
    company: &OsStr,
    wanted: Option<&OsStr>,
    out: &mut dyn Write,
) -> Result<(), Failed> {
    let company = parse_company(company)?;
    let wanted = match wanted {
        Some(name) => Some(name.to_str().ok_or(Failed::Usage)?),
        None => None,
    };
    open::run(Path::new(file), Path::new(copies), company, wanted, out)
}

fn dispatch(args: &[OsString], out: &mut dyn Write) -> Result<(), Failed> {
    let Some((cmd, rest)) = args.split_first() else {
        return Err(Failed::Usage);
    };
    match (cmd.to_str(), rest) {
        (Some("make"), [file]) => keyfile::make(Path::new(file), out),
        (Some("check"), [file]) => check::run(Path::new(file), None, out),
        (Some("check"), [file, copies]) => {
            check::run(Path::new(file), Some(Path::new(copies)), out)
        }
        (Some("open"), [file, copies, company]) => open_command(file, copies, company, None, out),
        (Some("open"), [file, copies, company, wanted]) => {
            open_command(file, copies, company, Some(wanted), out)
        }
        _ => Err(Failed::Usage),
    }
}

fn run() -> Result<(), Failed> {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut out = io::BufWriter::new(io::stdout().lock());
    dispatch(&args, &mut out)?;
    out.flush()?;
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(failed) => {
            eprintln!("{failed}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
