//! The key file: reading it, making it, and proving a key works.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use openmind_core::keys::RootKey;
use openmind_core::offline::{OfflineKey, Zeroizing};

use crate::fail::Failed;

const HEADER: &str =
    "Openmind offline key, the private half. Whoever has it can open every company's backups.";
const SEED_BYTES: usize = 64;

/// Reads a key file and checks that its name belongs to its key.
pub fn load(path: &Path) -> Result<OfflineKey, Failed> {
    let text = Zeroizing::new(std::fs::read_to_string(path)?);
    let mut name: Option<&str> = None;
    let mut key_text: Option<&str> = None;
    for line in text.lines() {
        let line = line.trim();
        let Some((label, value)) = line.split_once(':') else {
            continue;
        };
        match label.trim() {
            "name" => name = Some(value.trim()),
            "key" => key_text = Some(value.trim()),
            _ => {}
        }
    }
    let name = name.ok_or(Failed::NotAKey)?;
    let key_text = key_text.ok_or(Failed::NotAKey)?;
    let key = OfflineKey::read(key_text).map_err(|_| Failed::NotAKey)?;
    if key.sealing_key().name() != name {
        return Err(Failed::NameMismatch);
    }
    Ok(key)
}

/// Proves that the key opens what its public half seals.
pub fn prove(key: &OfflineKey) -> Result<(), Failed> {
    let root = RootKey::read(&"A".repeat(43)).map_err(|_| Failed::Proof)?;
    let chance = Zeroizing::new([0; 32]);
    let sealed = key
        .sealing_key()
        .seal("made-up-company", &root, chance)
        .map_err(|_| Failed::Proof)?;
    let opened = key
        .open("made-up-company", &sealed)
        .map_err(|_| Failed::Proof)?;
    if opened.text().reveal() == root.text().reveal() {
        Ok(())
    } else {
        Err(Failed::Proof)
    }
}

/// Makes a new key file and prints its name and public half, only after proving it.
pub fn make(path: &Path, out: &mut dyn Write) -> Result<(), Failed> {
    check_place(path)?;
    let mut seed = Zeroizing::new([0u8; SEED_BYTES]);
    getrandom::fill(&mut *seed).map_err(|_| Failed::Random)?;
    let key = OfflineKey::from_seed(seed);
    let name = key.sealing_key().name();
    let content = Zeroizing::new(format!(
        "{HEADER}\nname: {name}\nkey: {}\n",
        key.text().reveal()
    ));
    write_new(path, &content)?;
    let read = load(path).map_err(|_| Failed::ProofNotDeleted)?;
    prove(&read).map_err(|_| Failed::ProofNotDeleted)?;
    let sealing = read.sealing_key();
    writeln!(out, "name: {}", sealing.name())?;
    writeln!(out, "OFFLINE_KEY: {}", sealing.line())?;
    Ok(())
}

fn check_place(path: &Path) -> Result<(), Failed> {
    if path.symlink_metadata().is_ok() {
        return Err(Failed::Existing);
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let resolved: PathBuf = std::fs::canonicalize(parent).map_err(|_| Failed::NoFolder)?;
    if !resolved.is_dir() {
        return Err(Failed::NoFolder);
    }
    let mut folder = Some(resolved.as_path());
    while let Some(here) = folder {
        if here.join(".git").exists() {
            return Err(Failed::InGit);
        }
        folder = here.parent();
    }
    Ok(())
}

fn write_new(path: &Path, content: &str) -> Result<(), Failed> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = match options.open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(Failed::Existing);
        }
        Err(error) => return Err(error.into()),
    };
    file.write_all(content.as_bytes())?;
    file.sync_all()?;
    Ok(())
}
