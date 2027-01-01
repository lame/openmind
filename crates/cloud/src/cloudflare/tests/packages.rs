use std::io::Write;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use flate2::Compression;
use flate2::write::GzEncoder;
use ml_dsa::signature::Keypair;
use ml_dsa::{MlDsa87, Seed, SigningKey};
use openmind_core::keys::hex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::package::{Package, TrustedKey};

const CONTEXT: &[u8] = b"openmind release 1";
const SEED: u8 = 7;
const WEB: &[u8] = b"<html><body>Openmind</body></html>";
const WORKER: &[u8] = b"export default { fetch() { return new Response('ok'); } };";
const WASM: &[u8] = &[0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];

fn signing_key() -> SigningKey<MlDsa87> {
    SigningKey::<MlDsa87>::from_seed(&Seed::from([SEED; 32]))
}

pub fn public_key() -> String {
    let key = signing_key();
    URL_SAFE_NO_PAD.encode(key.verifying_key().encode().as_slice())
}

pub fn trusted_key() -> TrustedKey {
    TrustedKey {
        name: "the made-up signing key".to_owned(),
        public_key: public_key(),
    }
}

fn sign(manifest: &[u8]) -> String {
    let key = signing_key();
    let signature = key
        .expanded_key()
        .sign_deterministic(manifest, CONTEXT)
        .unwrap();
    URL_SAFE_NO_PAD.encode(signature.encode().as_slice())
}

fn write_octal(header: &mut [u8], offset: usize, length: usize, value: usize) {
    let digits = format!("{value:o}");
    let width = length.saturating_sub(1);
    let text = format!("{digits:0>width$}\0");
    header[offset..offset.saturating_add(length)].copy_from_slice(text.as_bytes());
}

fn fix_checksum(header: &mut [u8]) {
    for byte in &mut header[148..156] {
        *byte = b' ';
    }
    let sum = header
        .iter()
        .fold(0usize, |sum, &byte| sum.saturating_add(usize::from(byte)));
    let text = format!("{sum:06o}\0 ");
    header[148..156].copy_from_slice(text.as_bytes());
}

fn header_for(path: &str, data: &[u8]) -> Vec<u8> {
    let mut header = vec![0u8; 512];
    header[..path.len()].copy_from_slice(path.as_bytes());
    write_octal(&mut header, 100, 8, 0o644);
    write_octal(&mut header, 108, 8, 0);
    write_octal(&mut header, 116, 8, 0);
    write_octal(&mut header, 124, 12, data.len());
    write_octal(&mut header, 136, 12, 0);
    header[156] = b'0';
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    fix_checksum(&mut header);
    header
}

fn tar(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (path, data) in entries {
        out.extend_from_slice(&header_for(path, data));
        out.extend_from_slice(data);
        let rem = data.len().checked_rem(512).unwrap();
        let pad = if rem == 0 {
            0
        } else {
            512usize.checked_sub(rem).unwrap()
        };
        out.resize(out.len().checked_add(pad).unwrap(), 0);
    }
    out.extend_from_slice(&[0u8; 1024]);
    out
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

fn files() -> Vec<(&'static str, &'static [u8])> {
    vec![
        ("web/_headers", b"/live\n  Referrer-Policy: no-referrer\n"),
        ("web/_redirects", b"/old /new 302\n"),
        ("web/index.html", WEB),
        ("worker/engine.wasm", WASM),
        ("worker/index.js", WORKER),
    ]
}

fn worker(tag: &str, extra: &Value) -> Value {
    let mut worker = json!({
        "compatibility_date": "2026-12-01",
        "limits": { "cpu_ms": 300_000, "subrequests": 1_000_000 },
        "observability": { "enabled": true, "logs": { "invocation_logs": false } },
        "assets": {
            "binding": "ASSETS",
            "not_found_handling": "single-page-application",
            "run_worker_first": ["/api/*"]
        },
        "durable_objects": {
            "bindings": [{ "name": "COMPANY_STORE", "class_name": "CompanyStore" }]
        },
        "migrations": [{ "tag": tag, "new_sqlite_classes": ["CompanyStore"] }],
        "r2_buckets": [{ "binding": "FILES" }],
        "send_email": [{ "name": "EMAIL" }]
    });
    if let (Some(target), Some(source)) = (worker.as_object_mut(), extra.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
        }
    }
    worker
}

fn manifest(version: &str, files: &[(&str, &[u8])], worker: &Value) -> Value {
    let mut sorted = files.to_vec();
    sorted.sort_by(|left, right| left.0.cmp(right.0));
    let listed: Vec<Value> = sorted
        .into_iter()
        .map(|(path, bytes)| {
            json!({
                "path": path,
                "bytes": bytes.len(),
                "sha256": hex(&Sha256::digest(bytes)),
            })
        })
        .collect();
    json!({
        "format": 1,
        "version": version,
        "schema_version": 1,
        "upgrades_from": version,
        "is_security": false,
        "notes": "A made-up release for tests.",
        "settings": [
            { "name": "ROOT_SECRET", "is_secret": true, "description": "Seals backups." },
            { "name": "SETUP_CODE", "is_secret": true, "description": "Opens the first set-up." }
        ],
        "worker": worker,
        "files": listed,
    })
}

pub fn make_package(version: &str, tag: &str, extra_worker: &Value) -> Package {
    let files = files();
    let manifest = manifest(version, &files, &worker(tag, extra_worker));
    let manifest_bytes = serde_json::to_vec(&manifest).unwrap();
    let signature = format!("{}\n", sign(&manifest_bytes));
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("manifest.json", &manifest_bytes),
        ("manifest.sig", signature.as_bytes()),
    ];
    entries.extend_from_slice(&files);
    let archive = gzip(&tar(&entries));
    Package::open(&archive, &[trusted_key()]).unwrap()
}
