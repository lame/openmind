//! A signed release package: a gzipped ustar archive with a manifest and signature.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use openmind_core::keys::hex;
use openmind_core::release::is_signed_with;
use sha2::{Digest, Sha256};

use crate::book::ReleaseInfo;
pub use manifest::{
    Assets, DurableObjectBinding, DurableObjects, Manifest, Migration, Observability,
    ObservabilityLogs, R2Bucket, RateLimit, ReleaseFile, RunWorkerFirst, SendEmail, Setting,
    SimpleLimit, WorkerLimits, WorkerSettings,
};

mod manifest;
mod tar;
#[cfg(test)]
mod tests;

const MANIFEST_NAME: &str = "manifest.json";
const SIGNATURE_NAME: &str = "manifest.sig";

/// A public key whose signature on a release we accept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustedKey {
    pub name: String,
    pub public_key: String,
}

/// A release that opened, with what it holds and who signed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub manifest: Manifest,
    pub files: BTreeMap<String, Vec<u8>>,
    pub signed_by: String,
    archive_sha256: String,
}

/// Why a package cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrokenPackage {
    NotGzip,
    TooLarge,
    EndedEarly,
    BadChecksum,
    NotUstar,
    NotRegularFile,
    BadName,
    BadField(&'static str),
    UnsafePath(String),
    Twice(String),
    BadEnd,
    AfterEnd,
    NoManifest,
    NoSignature,
    BadSignatureText,
    NotSigned,
    ManifestNotUtf8,
    ManifestNotJson,
    ManifestNotObject,
    ManifestNewerFormat,
    ManifestInvalid(String),
    FileNotListed(String),
    FileMissing(String),
    FileSize(String),
    FileHash(String),
}

impl fmt::Display for BrokenPackage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotGzip => f.write_str("The package is not a valid gzip file."),
            Self::TooLarge => f.write_str("The package is too large."),
            Self::EndedEarly => f.write_str("The package ends too soon."),
            Self::BadChecksum => {
                f.write_str("A file header has a bad checksum. The package is damaged.")
            }
            Self::NotUstar => f.write_str("The package is not in the ustar format."),
            Self::NotRegularFile => {
                f.write_str("The package holds something that is not a regular file.")
            }
            Self::BadName => f.write_str("The package has a file name that is not valid text."),
            Self::BadField(what) => write!(f, "A file header has a bad {what} field."),
            Self::UnsafePath(path) => write!(f, "The package has an unsafe file path: {path}"),
            Self::Twice(path) => write!(f, "The package lists {path} twice."),
            Self::BadEnd => f.write_str("The package does not end with two empty blocks."),
            Self::AfterEnd => f.write_str("The package has data after its end marker."),
            Self::NoManifest => {
                f.write_str("The package has no manifest.json, so it is not an Openmind release.")
            }
            Self::NoSignature => {
                f.write_str("The package has no manifest.sig, so it is not signed.")
            }
            Self::BadSignatureText => {
                f.write_str("The signature in this package is not valid text.")
            }
            Self::NotSigned => f.write_str("No trusted key signed this package."),
            Self::ManifestNotUtf8 => f.write_str("The manifest is not valid UTF-8."),
            Self::ManifestNotJson => f.write_str("The manifest is not valid JSON."),
            Self::ManifestNotObject => f.write_str("The manifest is not a JSON object."),
            Self::ManifestNewerFormat => f.write_str("This release needs a newer openmind-host."),
            Self::ManifestInvalid(why) => write!(f, "The manifest is wrong: {why}"),
            Self::FileNotListed(path) => {
                write!(
                    f,
                    "The package holds {path}, which its manifest does not list."
                )
            }
            Self::FileMissing(path) => write!(f, "The package is missing {path}."),
            Self::FileSize(path) => {
                write!(f, "{path} is not the size its manifest says.")
            }
            Self::FileHash(path) => {
                write!(f, "{path} is not the file its manifest says.")
            }
        }
    }
}

impl std::error::Error for BrokenPackage {}

impl Package {
    /// Opens a package, checking its signature before reading its manifest and every file after.
    pub fn open(archive: &[u8], keys: &[TrustedKey]) -> Result<Self, BrokenPackage> {
        let unzipped = tar::unzip(archive)?;
        let entries = tar::read(&unzipped)?;
        let manifest_bytes = entries
            .get(MANIFEST_NAME)
            .ok_or(BrokenPackage::NoManifest)?;
        let signature_bytes = entries
            .get(SIGNATURE_NAME)
            .ok_or(BrokenPackage::NoSignature)?;
        let signature_text =
            std::str::from_utf8(signature_bytes).map_err(|_| BrokenPackage::BadSignatureText)?;
        let signature = signature_text.strip_suffix('\n').unwrap_or(signature_text);
        let signed_by =
            find_signer(manifest_bytes, signature, keys).ok_or(BrokenPackage::NotSigned)?;
        let manifest = manifest::read(manifest_bytes)?;
        let files = listed_files(&entries, &manifest)?;
        let archive_sha256 = hex(&Sha256::digest(archive));
        Ok(Self {
            manifest,
            files,
            signed_by,
            archive_sha256,
        })
    }

    /// What the control plane keeps of this release.
    pub fn info(&self) -> ReleaseInfo {
        ReleaseInfo {
            release: self.manifest.version.clone(),
            schema_version: self.manifest.schema_version,
            upgrades_from: self.manifest.upgrades_from.clone(),
            is_security: self.manifest.is_security,
            notes: self.manifest.notes.clone(),
            archive_sha256: self.archive_sha256.clone(),
        }
    }
}

fn find_signer(manifest: &[u8], signature: &str, keys: &[TrustedKey]) -> Option<String> {
    keys.iter().find_map(|key| {
        is_signed_with(manifest, signature, &key.public_key).then(|| key.name.clone())
    })
}

fn listed_files(
    entries: &BTreeMap<String, &[u8]>,
    manifest: &Manifest,
) -> Result<BTreeMap<String, Vec<u8>>, BrokenPackage> {
    let listed: BTreeSet<&str> = manifest
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    for path in entries.keys() {
        let is_special = path == MANIFEST_NAME || path == SIGNATURE_NAME;
        if !is_special && !listed.contains(path.as_str()) {
            return Err(BrokenPackage::FileNotListed(path.clone()));
        }
    }
    let mut files = BTreeMap::new();
    for file in &manifest.files {
        let path = file.path.clone();
        let actual = entries
            .get(&path)
            .copied()
            .ok_or_else(|| BrokenPackage::FileMissing(path.clone()))?;
        let size =
            u64::try_from(actual.len()).map_err(|_| BrokenPackage::FileSize(path.clone()))?;
        if size != file.bytes {
            return Err(BrokenPackage::FileSize(path));
        }
        if hex(&Sha256::digest(actual)) != file.sha256 {
            return Err(BrokenPackage::FileHash(path));
        }
        files.insert(path, actual.to_vec());
    }
    Ok(files)
}

/// A path may be in a package: plain characters, no empty or parent part.
pub(super) fn is_safe_path(path: &str) -> bool {
    let has_no_edges = !path.is_empty() && !path.starts_with('/') && !path.ends_with('/');
    let is_chars = path
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"._/@$+-".contains(&byte));
    let is_parts = path
        .split('/')
        .all(|part| !part.is_empty() && part != "." && part != "..");
    has_no_edges && is_chars && is_parts
}
