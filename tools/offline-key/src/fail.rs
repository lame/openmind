//! What can go wrong, in plain words.

use std::fmt;
use std::io;

#[derive(Debug)]
pub enum Failed {
    Usage,
    Existing,
    NoFolder,
    InGit,
    Random,
    NotAKey,
    NameMismatch,
    Proof,
    ProofNotDeleted,
    Copies,
    NoCopies,
    NoSuchCompany(String),
    NoSuchKeyName(String, String),
    NeverSeen(String, String),
    NoCopyInUse(String),
    NeedsOther(String),
    DoesNotOpen,
    Io(io::Error),
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage => f.write_str(
                "usage:\n  offline-key make <file>\n  offline-key check <file> [<copies>]\n  offline-key open <file> <copies> <company> [<root key name>]",
            ),
            Self::Existing => f.write_str("that file already exists"),
            Self::NoFolder => f.write_str("the folder of that file does not exist"),
            Self::InGit => f.write_str("that file would be inside a git repository"),
            Self::Random => f.write_str("the system's random bytes could not be read"),
            Self::NotAKey => f.write_str(
                "that file does not hold an offline key, or a character of it is missing or wrong",
            ),
            Self::NameMismatch => f.write_str(
                "the name in the file does not match its key; check for a slip in typing it from paper",
            ),
            Self::Proof => f.write_str("the key did not open what its public half sealed"),
            Self::ProofNotDeleted => f.write_str(
                "the key did not open what its public half sealed; the new file was left in place",
            ),
            Self::Copies => {
                f.write_str("the copies are not the JSON that the control plane gave")
            }
            Self::NoCopies => f.write_str("there is no copy in that file"),
            Self::NoSuchCompany(company) => write!(f, "there are no copies for {company}"),
            Self::NoSuchKeyName(company, name) => {
                write!(f, "there is no copy for {company} with root key {name}")
            }
            Self::NeverSeen(company, names) => write!(
                f,
                "no copy of {company} has ever been seen; give the root key name: {names}"
            ),
            Self::NoCopyInUse(company) => {
                write!(f, "{company} has no copy in use that this key opens")
            }
            Self::NeedsOther(name) => write!(f, "this copy needs the offline key {name}"),
            Self::DoesNotOpen => f.write_str("this copy does not open with this offline key"),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl From<io::Error> for Failed {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
