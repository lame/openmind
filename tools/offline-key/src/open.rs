//! `open`: prints a company's root key.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use crate::copies::{self, SealedCopy};
use crate::fail::Failed;
use crate::keyfile;

fn pick<'a>(
    company: &str,
    company_copies: &[(usize, &'a SealedCopy)],
    names: &[String],
    in_use: &BTreeSet<usize>,
    wanted: Option<&str>,
) -> Result<&'a SealedCopy, Failed> {
    if let Some(wanted) = wanted {
        return company_copies
            .iter()
            .map(|(_, copy)| *copy)
            .find(|copy| copy.root_key == wanted)
            .ok_or_else(|| Failed::NoSuchKeyName(company.to_owned(), wanted.to_owned()));
    }
    company_copies
        .iter()
        .filter(|(index, _)| in_use.contains(index))
        .map(|(_, copy)| *copy)
        .next()
        .ok_or_else(|| Failed::NeverSeen(company.to_owned(), names.join(", ")))
}

pub struct Call<'a> {
    pub key_file: &'a Path,
    pub copies_file: &'a Path,
    pub company: &'a str,
    pub wanted: Option<&'a str>,
}

pub fn run(call: &Call<'_>, out: &mut dyn Write, err: &mut dyn Write) -> Result<(), Failed> {
    let key = keyfile::load(call.key_file)?;
    let copies = copies::load(call.copies_file)?;
    let in_use = copies::in_use(&copies);
    let all: Vec<(usize, &SealedCopy)> = copies
        .iter()
        .enumerate()
        .filter(|(_, copy)| copy.company == call.company)
        .collect();
    if all.is_empty() {
        return Err(Failed::NoSuchCompany(call.company.to_owned()));
    }
    let names: Vec<String> = all.iter().map(|(_, copy)| copy.root_key.clone()).collect();
    let chosen = pick(call.company, &all, &names, &in_use, call.wanted)?;
    let others: Vec<&str> = all
        .iter()
        .filter(|(_, copy)| !std::ptr::eq(*copy, chosen))
        .map(|(_, copy)| copy.root_key.as_str())
        .collect();
    if !others.is_empty() {
        writeln!(
            err,
            "other copies for {}: {}; if the backup does not open, ask for one by its root key name",
            call.company,
            others.join(", ")
        )?;
    }
    let ours = key.sealing_key().name();
    if chosen.offline_key != ours {
        return Err(Failed::NeedsOther(chosen.offline_key.clone()));
    }
    let root = key
        .open(call.company, &chosen.sealed)
        .map_err(|_| Failed::DoesNotOpen)?;
    if root.name() != chosen.root_key {
        return Err(Failed::DoesNotOpen);
    }
    writeln!(out, "{}", root.text().reveal())?;
    Ok(())
}
