//! `check`: proves the key and says what each copy does.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::Write;
use std::path::Path;

use openmind_core::offline::OfflineKey;

use crate::copies::{self, SealedCopy};
use crate::fail::Failed;
use crate::keyfile;

enum CopyStatus {
    Opens,
    DoesNotOpen,
    Needs(String),
}

impl fmt::Display for CopyStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Opens => f.write_str("opens"),
            Self::DoesNotOpen => f.write_str("does not open"),
            Self::Needs(name) => write!(f, "needs the offline key {name}"),
        }
    }
}

fn status_of(key: &OfflineKey, ours: &str, copy: &SealedCopy) -> CopyStatus {
    if copy.offline_key != ours {
        return CopyStatus::Needs(copy.offline_key.clone());
    }
    match key.open(&copy.company, &copy.sealed) {
        Ok(root) if root.name() == copy.root_key => CopyStatus::Opens,
        _ => CopyStatus::DoesNotOpen,
    }
}

pub fn run(key_path: &Path, copies_path: Option<&Path>, out: &mut dyn Write) -> Result<(), Failed> {
    let key = keyfile::load(key_path)?;
    let Some(copies_path) = copies_path else {
        keyfile::prove(&key)?;
        let sealing = key.sealing_key();
        writeln!(out, "{} works", sealing.name())?;
        writeln!(out, "OFFLINE_KEY: {}", sealing.line())?;
        return Ok(());
    };
    let copies = copies::load(copies_path)?;
    check_copies(&key, &copies, out)
}

fn check_copies(
    key: &OfflineKey,
    copies: &[SealedCopy],
    out: &mut dyn Write,
) -> Result<(), Failed> {
    let ours = key.sealing_key().name();
    let in_use = copies::in_use(copies);
    let mut opened_in_use: BTreeMap<&str, bool> = BTreeMap::new();
    let mut companies: BTreeSet<&str> = BTreeSet::new();
    for (index, copy) in copies.iter().enumerate() {
        let status = status_of(key, &ours, copy);
        let is_in_use = in_use.contains(&index);
        let marker = if is_in_use { " (in use)" } else { "" };
        writeln!(
            out,
            "{} {} {}{}",
            copy.company, copy.root_key, status, marker
        )?;
        companies.insert(copy.company.as_str());
        if is_in_use && matches!(status, CopyStatus::Opens) {
            opened_in_use.insert(copy.company.as_str(), true);
        }
    }
    for company in companies {
        if !opened_in_use.get(company).copied().unwrap_or(false) {
            return Err(Failed::NoCopyInUse(company.to_owned()));
        }
    }
    Ok(())
}
