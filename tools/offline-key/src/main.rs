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

fn open_call<'a>(
    file: &'a OsStr,
    copies: &'a OsStr,
    company: &'a OsStr,
    wanted: Option<&'a OsStr>,
) -> Result<open::Call<'a>, Failed> {
    let company = parse_company(company)?;
    let wanted = match wanted {
        Some(name) => Some(name.to_str().ok_or(Failed::Usage)?),
        None => None,
    };
    Ok(open::Call {
        key_file: Path::new(file),
        copies_file: Path::new(copies),
        company,
        wanted,
    })
}

fn dispatch(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> Result<(), Failed> {
    let Some((cmd, rest)) = args.split_first() else {
        return Err(Failed::Usage);
    };
    match (cmd.to_str(), rest) {
        (Some("make"), [file]) => keyfile::make(Path::new(file), out),
        (Some("check"), [file]) => check::run(Path::new(file), None, out),
        (Some("check"), [file, copies]) => {
            check::run(Path::new(file), Some(Path::new(copies)), out)
        }
        (Some("open"), [file, copies, company]) => {
            let call = open_call(file, copies, company, None)?;
            open::run(&call, out, err)
        }
        (Some("open"), [file, copies, company, wanted]) => {
            let call = open_call(file, copies, company, Some(wanted))?;
            open::run(&call, out, err)
        }
        _ => Err(Failed::Usage),
    }
}

fn run() -> Result<(), Failed> {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut err = io::BufWriter::new(io::stderr().lock());
    dispatch(&args, &mut out, &mut err)?;
    out.flush()?;
    err.flush()?;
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
