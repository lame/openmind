//! Opens a backup without the platform it was made on. Download the folder `backups/bak_...` from
//! the bucket, and then:
//!
//! ```sh
//! ROOT_SECRET=... cargo run -p openmind-open-backup -- ./bak_... > everything.jsonl
//! ```
//!
//! What comes out is the name of a table, then its rows as JSON arrays, then the next table.

use std::fmt;
use std::io::{self, Write};
use std::path::Path;

use openmind_core::backup::{
    BrokenBackup, Line, MANIFEST, Manifest, Seal, Stopped, Tally, Unpacker, part_name,
};
use openmind_core::keys::RootKey;

#[derive(Debug)]
enum Failed {
    Asked,
    Key,
    Broken,
    Io(io::Error),
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Asked => f.write_str("name one folder, called like the backup: bak_..."),
            Self::Key => f.write_str("ROOT_SECRET is missing, or is not 32 bytes in base64url"),
            Self::Broken => f.write_str("a part is missing or changed, or the key is another one"),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl From<BrokenBackup> for Failed {
    fn from(_: BrokenBackup) -> Self {
        Self::Broken
    }
}

impl From<io::Error> for Failed {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<Stopped<io::Error>> for Failed {
    fn from(stopped: Stopped<io::Error>) -> Self {
        match stopped {
            Stopped::Broken => Self::Broken,
            Stopped::By(error) => Self::Io(error),
        }
    }
}

fn open(folder: &Path, root: &RootKey, out: &mut dyn Write) -> Result<(), Failed> {
    let backup = folder.file_name().and_then(|name| name.to_str());
    let backup = backup.and_then(|name| name.parse().ok());
    let backup = backup.ok_or(Failed::Asked)?;
    let seal = Seal {
        root,
        backup: &backup,
    };
    let read = |name: &str| -> Result<Vec<u8>, Failed> {
        Ok(seal.open(name, &std::fs::read(folder.join(name))?)?)
    };
    let manifest: Manifest =
        serde_json::from_slice(&read(MANIFEST)?).map_err(|_| Failed::Broken)?;
    let mut tally = Tally::default();
    let mut each = |line: Line<'_>| {
        tally.add(line);
        match line {
            Line::Table(name) => writeln!(out, "{name:?}"),
            Line::Row(row) => writeln!(out, "{row}"),
        }
    };
    let mut unpacker = Unpacker::default();
    for number in 0..manifest.parts {
        unpacker.add(&read(&part_name(number))?, &mut each)?;
    }
    unpacker.finish(&mut each)?;
    if tally.finish() == manifest.tables {
        Ok(())
    } else {
        Err(Failed::Broken)
    }
}

fn run() -> Result<(), Failed> {
    let mut asked = std::env::args_os().skip(1);
    let (Some(folder), None) = (asked.next(), asked.next()) else {
        return Err(Failed::Asked);
    };
    let secret = std::env::var("ROOT_SECRET").map_err(|_| Failed::Key)?;
    let root = RootKey::read(&secret).map_err(|_| Failed::Key)?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    open(Path::new(&folder), &root, &mut out)?;
    Ok(out.flush()?)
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
mod tests {
    use openmind_core::backup::Packer;
    use openmind_core::id::{Backup, Id};

    use super::*;

    #[test]
    fn a_downloaded_backup_opens_with_the_key_alone() {
        let root = RootKey::read(&"A".repeat(43)).unwrap();
        let backup = Id::<Backup>::example(1);
        let seal = Seal {
            root: &root,
            backup: &backup,
        };
        let lines = [Line::Table("people"), Line::Row(r#"["per_1","Ana"]"#)];
        let mut packer = Packer::new(seal, &|| [1; 24]);
        let mut tally = Tally::default();
        for line in lines {
            packer.add(line).unwrap();
            tally.add(line);
        }
        let parts = packer.finish().unwrap();
        let manifest = Manifest {
            backup_id: backup.clone(),
            schema_version: 1,
            parts: 1,
            tables: tally.finish(),
        };
        let manifest = serde_json::to_vec(&manifest).unwrap();

        let place = std::env::temp_dir().join(format!("open-backup-{}", std::process::id()));
        let folder = place.join(backup.as_str());
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("0000"), &parts[0]).unwrap();
        let manifest = seal.close(MANIFEST, &manifest, [2; 24]).unwrap();
        std::fs::write(folder.join(MANIFEST), manifest).unwrap();

        let mut out = Vec::new();
        open(&folder, &root, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text, "\"people\"\n[\"per_1\",\"Ana\"]\n");

        let other = RootKey::read(&format!("{}A", "B".repeat(42))).unwrap();
        let refused = open(&folder, &other, &mut Vec::new());
        assert!(matches!(refused, Err(Failed::Broken)));
        std::fs::remove_dir_all(place).unwrap();
    }
}
