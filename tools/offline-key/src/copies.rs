//! The copies that the control plane gave, as JSON.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;

use crate::fail::Failed;

#[derive(Debug, Deserialize)]
pub struct SealedCopy {
    pub company: String,
    pub root_key: String,
    pub offline_key: String,
    pub sealed: String,
    #[serde(default)]
    pub seen_at: Option<String>,
}

pub fn load(path: &Path) -> Result<Vec<SealedCopy>, Failed> {
    let text = std::fs::read_to_string(path)?;
    let copies: Vec<SealedCopy> = serde_json::from_str(&text).map_err(|_| Failed::Copies)?;
    if copies.is_empty() {
        return Err(Failed::NoCopies);
    }
    Ok(copies)
}

fn moment_key(text: &str) -> Option<String> {
    let trimmed = text.trim();
    let without_z = trimmed.strip_suffix('Z').unwrap_or(trimmed);
    let (base, fraction) = without_z.split_once('.').unwrap_or((without_z, ""));
    if base.len() < 19 {
        return None;
    }
    let mut digits: String = fraction.chars().take(9).collect();
    digits.extend("000000000".chars().skip(digits.len()));
    Some(format!("{base}.{digits}"))
}

/// The index of the copy with the newest `seen_at` of each company.
pub fn in_use(copies: &[SealedCopy]) -> BTreeSet<usize> {
    let mut newest: BTreeMap<&str, (String, usize)> = BTreeMap::new();
    for (index, copy) in copies.iter().enumerate() {
        let Some(seen_at) = copy.seen_at.as_deref() else {
            continue;
        };
        let Some(key) = moment_key(seen_at) else {
            continue;
        };
        let is_newer = newest
            .get(copy.company.as_str())
            .is_none_or(|(best, _)| key > *best);
        if is_newer {
            newest.insert(&copy.company, (key, index));
        }
    }
    newest.values().map(|(_, index)| *index).collect()
}
