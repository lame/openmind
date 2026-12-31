use std::io::Write;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use flate2::Compression;
use flate2::write::GzEncoder;
use ml_dsa::signature::Keypair;
use ml_dsa::{MlDsa87, Seed, SigningKey};
use openmind_core::keys::hex;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::*;

const WEB: &[u8] = b"<html></html>";
const WORKER: &[u8] = b"export default {};";
const CONTEXT: &[u8] = b"openmind release 1";

#[derive(Deserialize)]
struct Fixture {
    public_key: String,
    version: String,
    archive_sha256: String,
}

fn seed(fill: u8) -> String {
    URL_SAFE_NO_PAD.encode([fill; 32])
}

fn public_key(fill: u8) -> String {
    let key = SigningKey::<MlDsa87>::from_seed(&Seed::from([fill; 32]));
    URL_SAFE_NO_PAD.encode(key.verifying_key().encode().as_slice())
}

fn sign(manifest: &[u8], fill: u8) -> String {
    let key = SigningKey::<MlDsa87>::from_seed(&Seed::from([fill; 32]));
    let signature = key
        .expanded_key()
        .sign_deterministic(manifest, CONTEXT)
        .unwrap();
    URL_SAFE_NO_PAD.encode(signature.encode().as_slice())
}

fn trusted(fill: u8) -> TrustedKey {
    TrustedKey {
        name: format!("key {fill}"),
        public_key: public_key(fill),
    }
}

fn base_files() -> Vec<(&'static str, &'static [u8])> {
    vec![("web/index.html", WEB), ("worker/index.js", WORKER)]
}

fn listed(files: &[(&str, &[u8])]) -> Value {
    let mut sorted = files.to_vec();
    sorted.sort_by(|left, right| left.0.cmp(right.0));
    let rows: Vec<Value> = sorted
        .into_iter()
        .map(|(path, bytes)| {
            json!({
                "path": path,
                "bytes": bytes.len(),
                "sha256": hex(&Sha256::digest(bytes)),
            })
        })
        .collect();
    Value::Array(rows)
}

fn base_manifest(files: &[(&str, &[u8])]) -> Value {
    json!({
        "format": 1,
        "version": "1.2.3",
        "schema_version": 1,
        "upgrades_from": "1.2.3",
        "is_security": false,
        "notes": "A made-up release.",
        "settings": [],
        "worker": { "compatibility_date": "2026-12-01" },
        "files": listed(files),
    })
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

fn archive_entries(manifest: &[u8], signature: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
    let sig = format!("{signature}\n");
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("manifest.json", manifest),
        ("manifest.sig", sig.as_bytes()),
    ];
    entries.extend_from_slice(files);
    gzip(&tar(&entries))
}

fn archive(manifest: &Value, files: &[(&str, &[u8])]) -> Vec<u8> {
    let bytes = serde_json::to_vec(manifest).unwrap();
    archive_entries(&bytes, &sign(&bytes, 7), files)
}

fn refused(manifest: &Value, files: &[(&str, &[u8])]) -> BrokenPackage {
    Package::open(&archive(manifest, files), &[trusted(7)]).unwrap_err()
}

fn edited(change: impl FnOnce(&mut Value)) -> Value {
    let files = base_files();
    let mut manifest = base_manifest(&files);
    change(&mut manifest);
    manifest
}

#[test]
fn the_typescript_fixture_opens_and_has_the_archive_hash() {
    let fixture: Fixture = serde_json::from_str(include_str!("fixture.json")).unwrap();
    let bytes = include_bytes!("fixture.tar.gz");
    let key = TrustedKey {
        name: "made-up key".to_owned(),
        public_key: fixture.public_key,
    };
    let package = Package::open(bytes, &[key]).unwrap();
    assert_eq!(package.signed_by, "made-up key");
    let info = package.info();
    assert_eq!(info.release.to_string(), fixture.version);
    assert_eq!(info.archive_sha256, fixture.archive_sha256);
    assert!(package.files.contains_key("web/index.html"));
    assert!(!package.files.contains_key("manifest.json"));
}

#[test]
fn a_package_opens_with_its_files_and_info() {
    let files = base_files();
    let manifest = base_manifest(&files);
    let bytes = archive(&manifest, &files);
    let package = Package::open(&bytes, &[trusted(8), trusted(7)]).unwrap();
    assert_eq!(package.signed_by, "key 7");
    assert_eq!(package.files.len(), 2);
    assert_eq!(package.files.get("worker/index.js").unwrap(), WORKER);
    assert_eq!(package.info().archive_sha256, hex(&Sha256::digest(&bytes)));
    assert_eq!(package.manifest.version.to_string(), "1.2.3");
}

#[test]
fn text_that_is_not_gzip_is_refused() {
    assert_eq!(
        Package::open(b"not a gzip file", &[trusted(7)]).unwrap_err(),
        BrokenPackage::NotGzip
    );
}

#[test]
fn a_manifest_missing_or_a_signature_missing_is_refused() {
    let files = base_files();
    let manifest = serde_json::to_vec(&base_manifest(&files)).unwrap();
    let no_sig = gzip(&tar(&[("manifest.json", &manifest)]));
    assert_eq!(
        Package::open(&no_sig, &[trusted(7)]).unwrap_err(),
        BrokenPackage::NoSignature
    );
    let sig = format!("{}\n", sign(&manifest, 7));
    let no_manifest = gzip(&tar(&[("manifest.sig", sig.as_bytes())]));
    assert_eq!(
        Package::open(&no_manifest, &[trusted(7)]).unwrap_err(),
        BrokenPackage::NoManifest
    );
}

#[test]
fn a_changed_byte_another_key_or_a_bad_signature_is_refused() {
    let files = base_files();
    let manifest = base_manifest(&files);
    let bytes = serde_json::to_vec(&manifest).unwrap();
    let signature = sign(&bytes, 7);
    let changed = b"{\"format\":2}";
    let bad_manifest = archive_entries(changed, &signature, &files);
    assert_eq!(
        Package::open(&bad_manifest, &[trusted(7)]).unwrap_err(),
        BrokenPackage::NotSigned
    );
    let bad_signature = format!("{}A", &signature[..signature.len() - 1]);
    let bad_sig = archive_entries(&bytes, &bad_signature, &files);
    assert_eq!(
        Package::open(&bad_sig, &[trusted(7)]).unwrap_err(),
        BrokenPackage::NotSigned
    );
    assert_eq!(
        Package::open(&archive(&manifest, &files), &[trusted(8)]).unwrap_err(),
        BrokenPackage::NotSigned
    );
}

#[test]
fn a_file_too_many_missing_or_changed_is_refused() {
    let mut files = base_files();
    files.push(("web/extra.txt", b"extra"));
    let manifest = base_manifest(&base_files());
    assert_eq!(
        refused(&manifest, &files),
        BrokenPackage::FileNotListed("web/extra.txt".to_owned())
    );
    let missing = &base_files()[..1];
    assert_eq!(
        refused(&manifest, missing),
        BrokenPackage::FileMissing("worker/index.js".to_owned())
    );
    let changed: Vec<(&str, &[u8])> = vec![
        ("web/index.html", b"<html></html>"),
        ("worker/index.js", b"Export default {};"),
    ];
    assert!(matches!(
        refused(&manifest, &changed),
        BrokenPackage::FileHash(_)
    ));
    let short: Vec<(&str, &[u8])> = vec![("web/index.html", WEB), ("worker/index.js", b"short")];
    assert!(matches!(
        refused(&manifest, &short),
        BrokenPackage::FileSize(_)
    ));
}

#[test]
fn a_tar_header_that_is_bad_is_refused() {
    let files = base_files();
    let manifest = serde_json::to_vec(&base_manifest(&files)).unwrap();
    let sig = format!("{}\n", sign(&manifest, 7));
    let base = tar(&[
        ("manifest.json", &manifest),
        ("manifest.sig", sig.as_bytes()),
    ]);
    let with_header = |change: fn(&mut [u8])| {
        let mut bytes = base.clone();
        change(&mut bytes[..512]);
        gzip(&bytes)
    };
    let archive_bytes = with_header(|header| header[0] ^= 0xff);
    assert_eq!(
        Package::open(&archive_bytes, &[trusted(7)]).unwrap_err(),
        BrokenPackage::BadChecksum
    );
    let magic = with_header(|header| {
        header[257] = b'x';
        fix_checksum(header);
    });
    assert_eq!(
        Package::open(&magic, &[trusted(7)]).unwrap_err(),
        BrokenPackage::NotUstar
    );
    let kind = with_header(|header| {
        header[156] = b'2';
        fix_checksum(header);
    });
    assert_eq!(
        Package::open(&kind, &[trusted(7)]).unwrap_err(),
        BrokenPackage::NotRegularFile
    );
    let size = with_header(|header| {
        header[124] = b'x';
        fix_checksum(header);
    });
    assert_eq!(
        Package::open(&size, &[trusted(7)]).unwrap_err(),
        BrokenPackage::BadField("size")
    );
}

#[test]
fn an_unsafe_path_or_a_path_twice_in_another_case_is_refused() {
    let files = base_files();
    let manifest = base_manifest(&files);
    let bytes = serde_json::to_vec(&manifest).unwrap();
    let sig = sign(&bytes, 7);
    for path in ["../x", "/x", "a//b", "a\\b"] {
        let archive = archive_entries(&bytes, &sig, &[(path, b"x")]);
        assert!(
            matches!(
                Package::open(&archive, &[trusted(7)]).unwrap_err(),
                BrokenPackage::UnsafePath(_)
            ),
            "{path}"
        );
    }
    let sig_text = format!("{sig}\n");
    let twice = gzip(&tar(&[
        ("manifest.json", &bytes),
        ("manifest.sig", sig_text.as_bytes()),
        ("worker/a.js", b"one"),
        ("worker/A.js", b"two"),
    ]));
    assert_eq!(
        Package::open(&twice, &[trusted(7)]).unwrap_err(),
        BrokenPackage::Twice("worker/A.js".to_owned())
    );
}

#[test]
fn a_tar_that_ends_early_or_wrongly_is_refused() {
    let files = base_files();
    let manifest = serde_json::to_vec(&base_manifest(&files)).unwrap();
    let sig = format!("{}\n", sign(&manifest, 7));
    let full = tar(&[
        ("manifest.json", &manifest),
        ("manifest.sig", sig.as_bytes()),
        ("web/index.html", WEB),
        ("worker/index.js", WORKER),
    ]);
    for end in [100usize, 600, full.len().saturating_sub(512)] {
        let cut = gzip(&full[..end]);
        assert!(matches!(
            Package::open(&cut, &[trusted(7)]).unwrap_err(),
            BrokenPackage::EndedEarly | BrokenPackage::BadEnd
        ));
    }
    let single = full[..full.len().saturating_sub(512)].to_vec();
    let gzip_single = gzip(&single);
    assert_eq!(
        Package::open(&gzip_single, &[trusted(7)]).unwrap_err(),
        BrokenPackage::EndedEarly
    );
    let mut with_tail = full;
    with_tail.extend_from_slice(&[1]);
    assert_eq!(
        Package::open(&gzip(&with_tail), &[trusted(7)]).unwrap_err(),
        BrokenPackage::AfterEnd
    );
}

#[test]
fn a_manifest_that_is_not_text_json_or_an_object_is_refused() {
    let files = base_files();
    for (bytes, wanted) in [
        (vec![0x7b, 0xff, 0x7d], BrokenPackage::ManifestNotUtf8),
        (b"{".to_vec(), BrokenPackage::ManifestNotJson),
        (b"[]".to_vec(), BrokenPackage::ManifestNotObject),
    ] {
        let archive = archive_entries(&bytes, &sign(&bytes, 7), &files);
        assert_eq!(Package::open(&archive, &[trusted(7)]).unwrap_err(), wanted);
    }
    let newer = edited(|manifest| manifest["format"] = json!(2));
    assert_eq!(refused(&newer, &files), BrokenPackage::ManifestNewerFormat);
}

#[test]
fn a_manifest_with_a_wrong_field_is_refused() {
    let files = base_files();
    let cases = [
        edited(|manifest| manifest["extra"] = json!(true)),
        edited(|manifest| manifest["worker"]["mystery"] = json!(true)),
        edited(|manifest| manifest["worker"]["assets"]["directory"] = json!("d")),
        edited(|manifest| manifest["version"] = json!("1.2")),
        edited(|manifest| manifest["upgrades_from"] = json!("1.2.4")),
        edited(|manifest| manifest["schema_version"] = json!(0)),
        edited(|manifest| manifest["notes"] = json!("   ")),
        edited(|manifest| {
            manifest["settings"] = json!([{"name": "", "is_secret": true, "description": "x"}]);
        }),
        edited(|manifest| {
            manifest["settings"] = json!([{"name": "A", "is_secret": true, "description": ""}]);
        }),
    ];
    for manifest in &cases {
        assert!(matches!(
            refused(manifest, &files),
            BrokenPackage::ManifestInvalid(_)
        ));
    }
}

#[test]
fn a_manifest_with_a_wrong_file_entry_is_refused() {
    let files = base_files();
    let cases = [
        edited(|manifest| {
            manifest["files"] = json!([
                {"path": "other/index.html", "bytes": 1, "sha256": "0".repeat(64)}
            ]);
        }),
        edited(|manifest| manifest["files"][0]["sha256"] = json!("A".repeat(64))),
        edited(|manifest| {
            manifest["files"] = json!([
                {"path": "worker/index.js", "bytes": 2, "sha256": "0".repeat(64)},
                {"path": "web/index.html", "bytes": 2, "sha256": "0".repeat(64)}
            ]);
        }),
        edited(|manifest| {
            manifest["files"] = json!([
                {"path": "web/INDEX.HTML", "bytes": 2, "sha256": "0".repeat(64)},
                {"path": "web/index.html", "bytes": 2, "sha256": "0".repeat(64)},
                {"path": "worker/index.js", "bytes": 2, "sha256": "0".repeat(64)}
            ]);
        }),
        edited(|manifest| {
            manifest["files"] = json!([
                {"path": "worker/index.js", "bytes": 2, "sha256": "0".repeat(64)}
            ]);
        }),
    ];
    for manifest in &cases {
        assert!(matches!(
            refused(manifest, &files),
            BrokenPackage::ManifestInvalid(_)
        ));
    }
}

#[test]
fn content_more_than_64_mib_is_refused() {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    let chunk = vec![0u8; 1_048_576];
    for _ in 0..65 {
        encoder.write_all(&chunk).unwrap();
    }
    let compressed = encoder.finish().unwrap();
    assert_eq!(
        Package::open(&compressed, &[trusted(7)]).unwrap_err(),
        BrokenPackage::TooLarge
    );
}

#[test]
fn a_key_made_from_a_fixed_seed_matches_the_typescript_fixture() {
    let fixture: Fixture = serde_json::from_str(include_str!("fixture.json")).unwrap();
    assert_eq!(public_key(7), fixture.public_key);
    assert_ne!(seed(7), "");
}
