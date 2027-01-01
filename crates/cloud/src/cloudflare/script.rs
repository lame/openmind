//! Uploads a release: its assets, its Worker modules and its settings.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::Path;

use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::lock::{Mutex, MutexGuard};
use openmind_core::keys::hex;
use openmind_ports::ambient::Entropy;
use openmind_ports::http::{Body, Method, Request};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::multipart::{self, Part};
use super::{Cloudflare, Monitoring, Reply};
use crate::operation::Release;
use crate::package::{
    Migration, Observability, Package, RateLimit, RunWorkerFirst, SimpleLimit, WorkerLimits,
    WorkerSettings,
};
use crate::run::{HostFault, Hosted, Instance};

const HEADERS: &str = "web/_headers";
const REDIRECTS: &str = "web/_redirects";

#[derive(Deserialize)]
struct ScriptAnswer {
    #[serde(default)]
    script: Option<ScriptDetails>,
}

#[derive(Deserialize)]
struct ScriptDetails {
    #[serde(default)]
    migration_tag: Option<String>,
}

#[derive(Serialize)]
struct MigrationsPlan {
    #[serde(skip_serializing_if = "Option::is_none")]
    old_tag: Option<String>,
    new_tag: String,
    steps: Vec<MigrationStep>,
}

#[derive(Serialize)]
struct MigrationStep {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    new_sqlite_classes: Vec<String>,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum Binding<'a> {
    #[serde(rename = "assets")]
    Assets { name: &'a str },
    #[serde(rename = "durable_object_namespace")]
    DurableObjectNamespace { name: &'a str, class_name: &'a str },
    #[serde(rename = "r2_bucket")]
    R2Bucket { name: &'a str, bucket_name: &'a str },
    #[serde(rename = "send_email")]
    SendEmail { name: &'a str },
    #[serde(rename = "ratelimit")]
    Ratelimit {
        name: &'a str,
        namespace_id: String,
        simple: &'a SimpleLimit,
    },
    #[serde(rename = "plain_text")]
    PlainText { name: &'static str, text: &'a str },
    #[serde(rename = "secret_text")]
    SecretText { name: &'static str, text: &'a str },
}

#[derive(Serialize)]
struct AssetsConfig<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    not_found_handling: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    run_worker_first: Option<&'a RunWorkerFirst>,
    #[serde(rename = "_headers", skip_serializing_if = "Option::is_none")]
    headers: Option<&'a str>,
    #[serde(rename = "_redirects", skip_serializing_if = "Option::is_none")]
    redirects: Option<&'a str>,
}

#[derive(Serialize)]
struct AssetsMetadata<'a> {
    jwt: &'a str,
    config: AssetsConfig<'a>,
}

#[derive(Serialize)]
struct Metadata<'a> {
    main_module: &'static str,
    compatibility_date: &'a str,
    bindings: Vec<Binding<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    migrations: Option<MigrationsPlan>,
    keep_bindings: [&'static str; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    observability: Option<&'a Observability>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limits: Option<WorkerLimits>,
    assets: AssetsMetadata<'a>,
    tags: Vec<&'a str>,
}

#[derive(Serialize)]
struct UploadManifest {
    manifest: BTreeMap<String, AssetDigest>,
}

#[derive(Serialize)]
struct AssetDigest {
    hash: String,
    size: u64,
}

#[derive(Debug, Default)]
pub struct Uploads(Mutex<()>);

impl Uploads {
    async fn lock(&self) -> MutexGuard<'_, ()> {
        self.0.lock().await
    }
}

struct Asset<'a> {
    bytes: &'a [u8],
    content_type: &'static str,
}

struct Collected<'a> {
    manifest: BTreeMap<String, AssetDigest>,
    by_hash: BTreeMap<String, Asset<'a>>,
}

#[derive(Deserialize)]
struct UploadSession {
    #[serde(default)]
    jwt: Option<String>,
    #[serde(default)]
    buckets: Vec<Vec<String>>,
}

#[derive(Deserialize)]
struct UploadAnswer {
    #[serde(default)]
    jwt: Option<String>,
}

impl Cloudflare<'_> {
    pub(super) async fn upload_script(&self, instance: &Instance, release: &Release) -> Hosted<()> {
        let _upload = self.uploads.lock().await;
        let package = self.packages.open(release).await?;
        if package.manifest.version != *release {
            return Err(HostFault::NO);
        }
        let tag_now = self.script_migration_tag(&instance.script).await?;
        let migrations = migrations_plan(
            package.manifest.worker.migrations.as_deref(),
            tag_now.as_deref(),
        );
        let mut bindings = bindings(&package.manifest.worker, instance, release)?;
        if let Some(monitoring) = &self.account.monitoring {
            add_monitoring(&mut bindings, monitoring, instance);
        }
        let jwt = self.upload_assets(&instance.script, &package).await?;
        let metadata = metadata(instance, &package, bindings, migrations, &jwt)?;
        let form = script_form(self.entropy, &metadata, &package)?;
        let mut request = Request::new(Method::Put, self.script_url(&instance.script));
        request.body = Some(Body {
            content_type: Cow::Owned(form.content_type),
            bytes: form.bytes,
        });
        match self.call::<Value>(request, &self.account.token).await? {
            Reply::Ok { .. } => Ok(()),
            Reply::NotFound | Reply::Conflict => Err(HostFault::NO),
        }
    }

    async fn script_migration_tag(&self, script: &str) -> Hosted<Option<String>> {
        let request = Request::new(Method::Get, self.script_url(script));
        match self
            .call::<ScriptAnswer>(request, &self.account.token)
            .await?
        {
            Reply::Ok { result, .. } => {
                let tag = result
                    .and_then(|answer| answer.script)
                    .and_then(|details| details.migration_tag);
                Ok(tag.filter(|tag| !tag.is_empty()))
            }
            Reply::NotFound => Ok(None),
            Reply::Conflict => Err(HostFault::NO),
        }
    }

    async fn upload_assets(&self, script: &str, package: &Package) -> Hosted<String> {
        let collected = collect_assets(package)?;
        let body = UploadManifest {
            manifest: collected.manifest,
        };
        let url = self.script_url(script).step("assets-upload-session");
        let request = Self::json_request(Method::Post, url, &body)?;
        let session = match self
            .call::<UploadSession>(request, &self.account.token)
            .await?
        {
            Reply::Ok {
                result: Some(session),
                ..
            } => session,
            Reply::Ok { result: None, .. } => return Err(HostFault::Later),
            Reply::NotFound | Reply::Conflict => return Err(HostFault::NO),
        };
        let first_jwt = session
            .jwt
            .filter(|jwt| !jwt.is_empty())
            .ok_or(HostFault::Later)?;
        if session.buckets.iter().all(Vec::is_empty) {
            return Ok(first_jwt);
        }
        let mut final_jwt: Option<String> = None;
        for bucket in &session.buckets {
            if bucket.is_empty() {
                continue;
            }
            let upload = self
                .upload_bucket(&first_jwt, bucket, &collected.by_hash)
                .await?;
            if upload.is_some() {
                final_jwt = upload;
            }
        }
        final_jwt.ok_or(HostFault::Later)
    }

    async fn upload_bucket(
        &self,
        jwt: &str,
        hashes: &[String],
        assets: &BTreeMap<String, Asset<'_>>,
    ) -> Hosted<Option<String>> {
        let form = {
            let mut parts = Vec::new();
            for hash in hashes {
                let asset = assets.get(hash).ok_or(HostFault::Later)?;
                parts.push(Part {
                    name: Cow::Borrowed(hash.as_str()),
                    filename: Some(Cow::Borrowed(hash.as_str())),
                    content_type: asset.content_type,
                    bytes: Cow::Owned(STANDARD.encode(asset.bytes).into_bytes()),
                });
            }
            multipart::form(self.entropy, &parts)
        };
        let mut request = Request::new(Method::Post, self.upload_url());
        request.body = Some(Body {
            content_type: Cow::Owned(form.content_type),
            bytes: form.bytes,
        });
        let token = openmind_core::secret::Secret::new(jwt.to_owned());
        match self.call::<UploadAnswer>(request, &token).await? {
            Reply::Ok { result, .. } => Ok(result
                .and_then(|answer| answer.jwt)
                .filter(|jwt| !jwt.is_empty())),
            Reply::NotFound | Reply::Conflict => Err(HostFault::NO),
        }
    }
}

fn step_of(migration: &Migration) -> MigrationStep {
    MigrationStep {
        new_sqlite_classes: migration.new_sqlite_classes.clone(),
    }
}

fn migrations_plan(
    migrations: Option<&[Migration]>,
    tag_now: Option<&str>,
) -> Option<MigrationsPlan> {
    let list = migrations?;
    let new_tag = list.last()?.tag.clone();
    match tag_now {
        Some(tag) if tag == new_tag => None,
        None => Some(MigrationsPlan {
            old_tag: None,
            new_tag,
            steps: list.iter().map(step_of).collect(),
        }),
        Some(tag) => {
            let Some(index) = list.iter().position(|entry| entry.tag == tag) else {
                // An older release is put back on purpose. The newer classes stay,
                // and this release does not see them.
                return None;
            };
            let steps = list
                .iter()
                .skip(index.saturating_add(1))
                .map(step_of)
                .collect();
            Some(MigrationsPlan {
                old_tag: Some(tag.to_owned()),
                new_tag,
                steps,
            })
        }
    }
}

/// An instance's limits are `number * 100 + position`. Numbers below 100 are ours, such as the
/// operators' own limit.
fn add_rate_limits<'a>(
    list: &mut Vec<Binding<'a>>,
    limits: &'a [RateLimit],
    number: u32,
) -> Hosted<()> {
    if limits.len() > 99 {
        return Err(HostFault::NO);
    }
    let base = number.checked_mul(100).ok_or(HostFault::NO)?;
    for (index, limit) in limits.iter().enumerate() {
        let position = u32::try_from(index)
            .map_err(|_| HostFault::NO)?
            .checked_add(1)
            .ok_or(HostFault::NO)?;
        let id = base.checked_add(position).ok_or(HostFault::NO)?;
        list.push(Binding::Ratelimit {
            name: &limit.name,
            namespace_id: id.to_string(),
            simple: &limit.simple,
        });
    }
    Ok(())
}

fn bindings<'a>(
    worker: &'a WorkerSettings,
    instance: &'a Instance,
    release: &'a Release,
) -> Hosted<Vec<Binding<'a>>> {
    let mut list = Vec::new();
    let assets_name = worker
        .assets
        .as_ref()
        .and_then(|assets| assets.binding.as_deref())
        .unwrap_or("ASSETS");
    list.push(Binding::Assets { name: assets_name });
    if let Some(objects) = &worker.durable_objects {
        for binding in &objects.bindings {
            list.push(Binding::DurableObjectNamespace {
                name: &binding.name,
                class_name: &binding.class_name,
            });
        }
    }
    if let Some(buckets) = &worker.r2_buckets {
        for bucket in buckets {
            list.push(Binding::R2Bucket {
                name: &bucket.binding,
                bucket_name: &instance.bucket,
            });
        }
    }
    if let Some(emails) = &worker.send_email {
        for email in emails {
            list.push(Binding::SendEmail { name: &email.name });
        }
    }
    if let Some(limits) = &worker.ratelimits {
        add_rate_limits(&mut list, limits, instance.number)?;
    }
    list.push(Binding::PlainText {
        name: "RELEASE",
        text: release.as_str(),
    });
    Ok(list)
}

/// Under the name of its Worker, so that an alert says which instance it is about.
fn add_monitoring<'a>(
    list: &mut Vec<Binding<'a>>,
    monitoring: &'a Monitoring,
    instance: &'a Instance,
) {
    list.extend([
        Binding::PlainText {
            name: "OTEL_EXPORTER_OTLP_ENDPOINT",
            text: &monitoring.endpoint,
        },
        Binding::PlainText {
            name: "OTEL_SERVICE_NAME",
            text: &instance.script,
        },
    ]);
    list.extend(
        monitoring
            .headers
            .iter()
            .map(|headers| Binding::SecretText {
                name: "OTEL_EXPORTER_OTLP_HEADERS",
                text: headers.reveal(),
            }),
    );
}

fn metadata<'a>(
    instance: &'a Instance,
    package: &'a Package,
    bindings: Vec<Binding<'a>>,
    migrations: Option<MigrationsPlan>,
    jwt: &'a str,
) -> Hosted<Metadata<'a>> {
    let worker = &package.manifest.worker;
    let assets = worker.assets.as_ref();
    let config = AssetsConfig {
        not_found_handling: assets.and_then(|assets| assets.not_found_handling.as_deref()),
        run_worker_first: assets.and_then(|assets| assets.run_worker_first.as_ref()),
        headers: rules(package, HEADERS)?,
        redirects: rules(package, REDIRECTS)?,
    };
    Ok(Metadata {
        main_module: "index.js",
        compatibility_date: &worker.compatibility_date,
        bindings,
        migrations,
        keep_bindings: ["secret_text", "secret_key"],
        observability: worker.observability.as_ref(),
        limits: worker.limits,
        assets: AssetsMetadata { jwt, config },
        tags: vec![instance.script.as_str()],
    })
}

/// Cloudflare takes these rules as text beside the assets. Uploaded as files, they would only be
/// two more pages that anyone can read.
fn rules<'a>(package: &'a Package, path: &str) -> Hosted<Option<&'a str>> {
    let bytes = package.files.get(path);
    let text = bytes.map(|bytes| std::str::from_utf8(bytes));
    text.transpose().map_err(|_| HostFault::NO)
}

fn script_parts<'a>(metadata: &Metadata<'_>, package: &'a Package) -> Hosted<Vec<Part<'a>>> {
    let json = serde_json::to_vec(metadata).map_err(|_| HostFault::NO)?;
    let mut parts = vec![Part {
        name: Cow::Borrowed("metadata"),
        filename: None,
        content_type: "application/json",
        bytes: Cow::Owned(json),
    }];
    for (path, bytes) in &package.files {
        let Some(name) = path.strip_prefix("worker/") else {
            continue;
        };
        parts.push(Part {
            name: Cow::Borrowed(name),
            filename: Some(Cow::Borrowed(name)),
            content_type: worker_content_type(name),
            bytes: Cow::Borrowed(bytes.as_slice()),
        });
    }
    Ok(parts)
}

fn script_form(
    entropy: &dyn Entropy,
    metadata: &Metadata<'_>,
    package: &Package,
) -> Hosted<multipart::Form> {
    let parts = script_parts(metadata, package)?;
    Ok(multipart::form(entropy, &parts))
}

fn worker_content_type(path: &str) -> &'static str {
    match extension_of(path) {
        "js" | "mjs" => "application/javascript+module",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

fn extension_of(path: &str) -> &str {
    Path::new(path)
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or("")
}

fn content_type_of(extension: &str) -> &'static str {
    match extension {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        "wasm" => "application/wasm",
        "xml" => "application/xml",
        _ => "application/null",
    }
}

fn asset_hash(bytes: &[u8], extension: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.update(extension.as_bytes());
    let digest = hasher.finalize();
    hex(digest.as_slice()).chars().take(32).collect()
}

fn collect_assets(package: &Package) -> Hosted<Collected<'_>> {
    let mut manifest = BTreeMap::new();
    let mut by_hash = BTreeMap::new();
    for (path, bytes) in &package.files {
        let Some(relative) = path.strip_prefix("web/") else {
            continue;
        };
        if path == HEADERS || path == REDIRECTS {
            continue;
        }
        let extension = extension_of(relative);
        let hash = asset_hash(bytes, extension);
        let size = u64::try_from(bytes.len()).map_err(|_| HostFault::NO)?;
        manifest.insert(
            format!("/{relative}"),
            AssetDigest {
                hash: hash.clone(),
                size,
            },
        );
        by_hash.entry(hash).or_insert_with(|| Asset {
            bytes: bytes.as_slice(),
            content_type: content_type_of(extension),
        });
    }
    Ok(Collected { manifest, by_hash })
}
