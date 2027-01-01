//! The manifest that a release carries, with every field checked.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{BrokenPackage, is_safe_path};
use crate::operation::Release;

const REQUIRED_FILES: [&str; 2] = ["worker/index.js", "web/index.html"];
const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setting {
    pub name: String,
    pub is_secret: bool,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseFile {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format: u32,
    pub version: Release,
    pub schema_version: u32,
    pub upgrades_from: Release,
    pub is_security: bool,
    pub notes: String,
    pub settings: Vec<Setting>,
    pub worker: WorkerSettings,
    pub files: Vec<ReleaseFile>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkerSettings {
    pub compatibility_date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<WorkerLimits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observability: Option<Observability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assets: Option<Assets>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub durable_objects: Option<DurableObjects>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migrations: Option<Vec<Migration>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r2_buckets: Option<Vec<R2Bucket>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_email: Option<Vec<SendEmail>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ratelimits: Option<Vec<RateLimit>>,
}

/// How long the Worker may compute, and how often it may ask other services, for one request or one
/// timed task.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkerLimits {
    pub cpu_ms: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subrequests: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observability {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logs: Option<ObservabilityLogs>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservabilityLogs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invocation_logs: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_found_handling: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_worker_first: Option<RunWorkerFirst>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RunWorkerFirst {
    Bool(bool),
    Paths(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DurableObjects {
    #[serde(default)]
    pub bindings: Vec<DurableObjectBinding>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DurableObjectBinding {
    pub name: String,
    pub class_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Migration {
    pub tag: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub new_sqlite_classes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct R2Bucket {
    pub binding: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SendEmail {
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RateLimit {
    pub name: String,
    pub namespace_id: String,
    pub simple: SimpleLimit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimpleLimit {
    pub limit: u32,
    pub period: u32,
}

/// Reads and checks a manifest from the exact bytes that were signed.
pub(super) fn read(bytes: &[u8]) -> Result<Manifest, BrokenPackage> {
    let text = std::str::from_utf8(bytes).map_err(|_| BrokenPackage::ManifestNotUtf8)?;
    let value: Value = serde_json::from_str(text).map_err(|_| BrokenPackage::ManifestNotJson)?;
    let Some(object) = value.as_object() else {
        return Err(BrokenPackage::ManifestNotObject);
    };
    if let Some(Value::Number(format)) = object.get("format")
        && format.as_u64() != Some(1)
    {
        return Err(BrokenPackage::ManifestNewerFormat);
    }
    let manifest: Manifest = serde_json::from_value(value)
        .map_err(|error| BrokenPackage::ManifestInvalid(error.to_string()))?;
    check(&manifest)?;
    Ok(manifest)
}

fn check(manifest: &Manifest) -> Result<(), BrokenPackage> {
    if manifest.format != 1 {
        return Err(BrokenPackage::ManifestNewerFormat);
    }
    if manifest.upgrades_from > manifest.version {
        return invalid("upgrades_from is newer than version");
    }
    if manifest.schema_version == 0 {
        return invalid("schema_version must be above 0");
    }
    if manifest.notes.trim().is_empty() {
        return invalid("notes are empty");
    }
    for setting in &manifest.settings {
        if setting.name.is_empty() {
            return invalid("a setting has no name");
        }
        if setting.description.is_empty() {
            return invalid("a setting has no description");
        }
    }
    check_files(&manifest.files)
}

fn invalid(why: &str) -> Result<(), BrokenPackage> {
    Err(BrokenPackage::ManifestInvalid(why.to_owned()))
}

fn check_files(files: &[ReleaseFile]) -> Result<(), BrokenPackage> {
    let mut seen = BTreeSet::new();
    let mut previous: Option<&str> = None;
    for file in files {
        let path = file.path.as_str();
        if !is_allowed_path(path) {
            return Err(BrokenPackage::ManifestInvalid(format!(
                "a file path is not allowed: {path}"
            )));
        }
        if file.bytes > MAX_SAFE_INTEGER {
            return invalid("a file size is too large");
        }
        if !is_sha256(&file.sha256) {
            return invalid("a file checksum is not a SHA-256");
        }
        if previous.is_some_and(|before| path < before) {
            return invalid("files are not sorted by path");
        }
        if !seen.insert(path.to_lowercase()) {
            return Err(BrokenPackage::ManifestInvalid(format!(
                "the manifest lists {path} twice"
            )));
        }
        previous = Some(path);
    }
    for required in REQUIRED_FILES {
        if !files.iter().any(|file| file.path == required) {
            return Err(BrokenPackage::ManifestInvalid(format!(
                "the manifest must list {required}"
            )));
        }
    }
    Ok(())
}

fn is_allowed_path(path: &str) -> bool {
    is_safe_path(path) && (path.starts_with("worker/") || path.starts_with("web/"))
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
