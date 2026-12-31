use std::collections::{BTreeMap, BTreeSet};

use base64::{Engine, engine::general_purpose::STANDARD};
use openmind_ports::http::{Answer, Request};
use serde_json::{Value, json};

use super::multipart::{FormPart, parse_multipart};
use super::routes::{body_json, ok_result, refusal};
use super::{
    ManifestEntry, UploadSession, World, asset_hash, auth_of, bearer, extension_of, is_hash,
};

fn upload_manifest(value: &Value) -> Result<BTreeMap<String, ManifestEntry>, &'static str> {
    let Some(manifest_value) = value.get("manifest").and_then(Value::as_object) else {
        return Err("no manifest");
    };
    let mut manifest = BTreeMap::new();
    for (path, entry) in manifest_value {
        let hash = entry.get("hash").and_then(Value::as_str).ok_or("no hash")?;
        let size = entry.get("size").and_then(Value::as_u64).ok_or("no size")?;
        if !path.starts_with('/') || !is_hash(hash) {
            return Err("bad manifest entry");
        }
        manifest.insert(
            path.clone(),
            ManifestEntry {
                hash: hash.to_owned(),
                size,
            },
        );
    }
    Ok(manifest)
}

pub(super) fn handle_session(world: &mut World, request: &Request, script: &str) -> Answer {
    let Some(value) = body_json(request) else {
        return refusal(400, "no body");
    };
    let manifest = match upload_manifest(&value) {
        Ok(manifest) => manifest,
        Err(why) => return refusal(400, why),
    };
    let hashes: BTreeSet<String> = manifest.values().map(|entry| entry.hash.clone()).collect();
    let number = world.next_session;
    world.next_session = number.saturating_add(1);
    let initial = format!("jwt-initial-{number}");
    let is_direct = world.no_buckets.get() || hashes.is_empty();
    let final_jwt = if is_direct {
        initial.clone()
    } else {
        format!("jwt-final-{number}")
    };
    let buckets = if is_direct {
        Vec::new()
    } else {
        vec![hashes.into_iter().collect::<Vec<String>>()]
    };
    world.sessions.insert(
        initial.clone(),
        UploadSession {
            script: script.to_owned(),
            initial_jwt: initial.clone(),
            final_jwt: final_jwt.clone(),
            manifest,
            uploaded: BTreeMap::new(),
        },
    );
    ok_result(&json!({ "jwt": initial, "buckets": buckets }))
}

fn upload_part(session: &mut UploadSession, part: &FormPart) -> Result<(), &'static str> {
    let hash = part.name.as_str();
    if part.filename.as_deref() != Some(hash) {
        return Err("part name differs from filename");
    }
    let (path, entry) = session
        .manifest
        .iter()
        .find(|(_, entry)| entry.hash == hash)
        .ok_or("hash not in the manifest")?;
    let text = std::str::from_utf8(&part.bytes).map_err(|_| "not text")?;
    let bytes = STANDARD.decode(text).map_err(|_| "not base64")?;
    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    if size != entry.size || asset_hash(&bytes, extension_of(path)) != hash {
        return Err("content does not match its hash");
    }
    session.uploaded.insert(hash.to_owned(), bytes);
    Ok(())
}

pub(super) fn handle_upload(world: &mut World, request: &Request, query: &str) -> Answer {
    if query != "base64=true" {
        return refusal(400, "base64 is required");
    }
    let Some(body) = &request.body else {
        return refusal(400, "no body");
    };
    let parts = match parse_multipart(body.content_type.as_ref(), &body.bytes) {
        Ok(parts) => parts,
        Err(why) => return refusal(400, &why),
    };
    let auth = auth_of(request);
    let Some(token) = bearer(&auth) else {
        return refusal(401, "no jwt");
    };
    let Some(session) = world.sessions.get_mut(token) else {
        return refusal(401, "unknown jwt");
    };
    let final_jwt = session.final_jwt.clone();
    for part in &parts {
        if let Err(why) = upload_part(session, part) {
            return refusal(400, why);
        }
    }
    ok_result(&json!({ "jwt": final_jwt }))
}
