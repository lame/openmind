use std::collections::BTreeMap;

use openmind_ports::http::{Answer, Method, Request};
use serde_json::{Value, json};

use super::multipart::{FormPart, parse_multipart};
use super::upload::{handle_session, handle_upload};
use super::{FakeInstance, Script, World, auth_of, bearer, extension_of};

pub(super) fn ok_result(result: &Value) -> Answer {
    let body = json!({ "success": true, "errors": [], "result": result });
    Answer {
        status: 200,
        headers: Vec::new(),
        body: serde_json::to_vec(&body).unwrap(),
    }
}

pub(super) fn refusal(status: u16, message: &str) -> Answer {
    let body = json!({
        "success": false,
        "errors": [{ "code": status, "message": message }],
        "result": null
    });
    Answer {
        status,
        headers: Vec::new(),
        body: serde_json::to_vec(&body).unwrap(),
    }
}

pub(super) fn body_json(request: &Request) -> Option<Value> {
    let body = request.body.as_ref()?;
    serde_json::from_slice(&body.bytes).ok()
}

fn segments(path: &str) -> Vec<&str> {
    path.split('/').filter(|part| !part.is_empty()).collect()
}

fn handle_create_bucket(world: &mut World, request: &Request) -> Answer {
    let Some(value) = body_json(request) else {
        return refusal(400, "no body");
    };
    let Some(name) = value.get("name").and_then(Value::as_str) else {
        return refusal(400, "no name");
    };
    if world.buckets.contains_key(name) {
        return refusal(409, "bucket exists");
    }
    world.buckets.insert(name.to_owned(), BTreeMap::new());
    ok_result(&json!({ "name": name }))
}

fn handle_bucket(world: &mut World, request: &Request, bucket: &str) -> Answer {
    match request.method {
        Method::Get => {
            if world.buckets.contains_key(bucket) {
                ok_result(&json!({ "name": bucket }))
            } else {
                refusal(404, "no bucket")
            }
        }
        Method::Delete => {
            let Some(objects) = world.buckets.get(bucket) else {
                return refusal(404, "no bucket");
            };
            if !objects.is_empty() {
                return refusal(409, "bucket not empty");
            }
            world.buckets.remove(bucket);
            ok_result(&json!({}))
        }
        Method::Post | Method::Put | Method::Patch => refusal(405, "wrong method"),
    }
}

fn handle_object(world: &mut World, request: &Request, bucket: &str, key_parts: &[&str]) -> Answer {
    if !world.buckets.contains_key(bucket) {
        return refusal(404, "no bucket");
    }
    let key = key_parts.join("/");
    match request.method {
        Method::Put => {
            let bytes = request
                .body
                .as_ref()
                .map(|body| body.bytes.clone())
                .unwrap_or_default();
            world.put_object(bucket, &key, &bytes);
            ok_result(&json!({}))
        }
        Method::Delete => {
            if let Some(objects) = world.buckets.get_mut(bucket) {
                objects.remove(&key);
            }
            ok_result(&json!({}))
        }
        Method::Get | Method::Post | Method::Patch => refusal(405, "wrong method"),
    }
}

fn jobs_answer(world: &mut World, bucket: &str) -> Answer {
    let Some(looks) = world.bucket_jobs.get(bucket).copied() else {
        return ok_result(&json!({ "jobs": [] }));
    };
    if looks == 0 {
        world.bucket_jobs.remove(bucket);
        return ok_result(&json!({ "jobs": [] }));
    }
    let left = looks.saturating_sub(1);
    world.bucket_jobs.insert(bucket.to_owned(), left);
    if left == 0
        && let Some(objects) = world.buckets.get_mut(bucket)
    {
        objects.clear();
    }
    ok_result(&json!({ "jobs": [{ "status": "RUNNING" }] }))
}

fn handle_jobs(world: &mut World, request: &Request, bucket: &str) -> Answer {
    if !world.buckets.contains_key(bucket) {
        return refusal(404, "no bucket");
    }
    match request.method {
        Method::Get => jobs_answer(world, bucket),
        Method::Post => {
            world.prefix_delete_jobs_made = world.prefix_delete_jobs_made.saturating_add(1);
            if world.initial_job_looks == 0 {
                if let Some(objects) = world.buckets.get_mut(bucket) {
                    objects.clear();
                }
            } else {
                let looks = world.initial_job_looks;
                world.bucket_jobs.insert(bucket.to_owned(), looks);
            }
            ok_result(&json!({}))
        }
        Method::Put | Method::Delete | Method::Patch => refusal(405, "wrong method"),
    }
}

fn handle_r2(world: &mut World, request: &Request, segs: &[&str]) -> Answer {
    if segs.get(1) != Some(&"buckets") {
        return refusal(404, "not r2");
    }
    let Some(bucket) = segs.get(2) else {
        if request.method == Method::Post {
            return handle_create_bucket(world, request);
        }
        return refusal(405, "wrong method");
    };
    match segs.get(3).copied() {
        None => handle_bucket(world, request, bucket),
        Some("objects") => handle_object(world, request, bucket, &segs[4..]),
        Some("jobs") => handle_jobs(world, request, bucket),
        Some(_) => refusal(404, "not r2"),
    }
}

fn migrate_tag(metadata: &Value, old: Option<&str>) -> Result<Option<String>, String> {
    let Some(migrations) = metadata.get("migrations") else {
        return Ok(old.map(str::to_owned));
    };
    let old_tag = migrations.get("old_tag").and_then(Value::as_str);
    if old_tag != old {
        return Err("old_tag differs from the script's tag".to_owned());
    }
    let new_tag = migrations
        .get("new_tag")
        .and_then(Value::as_str)
        .ok_or("missing new_tag")?;
    let steps = migrations
        .get("steps")
        .and_then(Value::as_array)
        .ok_or("missing steps")?;
    if steps.iter().any(|step| step.get("tag").is_some()) {
        return Err("a step still has a tag".to_owned());
    }
    Ok(Some(new_tag.to_owned()))
}

fn binding_text(bindings: &[Value], kind: &str, field: &str) -> Option<String> {
    bindings
        .iter()
        .find(|binding| binding.get("type").and_then(Value::as_str) == Some(kind))
        .and_then(|binding| binding.get(field).and_then(Value::as_str))
        .map(str::to_owned)
}

fn collect_files(parts: &[FormPart]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut files = BTreeMap::new();
    for part in parts.iter().skip(1) {
        let name = part.name.clone();
        if part.filename.as_deref() != Some(name.as_str()) {
            return Err("a file part has another name".to_owned());
        }
        let wanted = match extension_of(&name) {
            "js" | "mjs" => "application/javascript+module",
            "wasm" => "application/wasm",
            _ => "application/octet-stream",
        };
        if part.content_type != wanted {
            return Err(format!("wrong type for {name}"));
        }
        files.insert(name, part.bytes.clone());
    }
    if !files.contains_key("index.js") {
        return Err("index.js is missing".to_owned());
    }
    Ok(files)
}

fn session_assets(
    world: &World,
    script: &str,
    jwt: &str,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let session = world
        .sessions
        .values()
        .find(|session| session.script == script && session.final_jwt == jwt)
        .ok_or("unknown assets jwt")?;
    let is_direct = session.initial_jwt == session.final_jwt;
    if is_direct {
        return Ok(BTreeMap::new());
    }
    if session.uploaded.len() != session.manifest.len() {
        return Err("not all assets were uploaded".to_owned());
    }
    let mut assets = BTreeMap::new();
    for (path, entry) in &session.manifest {
        let bytes = session
            .uploaded
            .get(&entry.hash)
            .ok_or("missing uploaded asset")?;
        assets.insert(path.clone(), bytes.clone());
    }
    Ok(assets)
}

fn metadata_of(parts: &[FormPart]) -> Result<Value, String> {
    let part = parts.first().ok_or("no metadata")?;
    if part.name != "metadata" || part.filename.is_some() {
        return Err("the first part is not metadata".to_owned());
    }
    if part.content_type != "application/json" {
        return Err("metadata is not JSON".to_owned());
    }
    serde_json::from_slice(&part.bytes).map_err(|_| "metadata is not JSON".to_owned())
}

fn check_metadata_head(metadata: &Value, script: &str) -> Result<(), String> {
    if metadata.get("main_module").and_then(Value::as_str) != Some("index.js") {
        return Err("main_module is not index.js".to_owned());
    }
    let keep = metadata.get("keep_bindings").and_then(Value::as_array);
    let keeps_secrets = keep.is_some_and(|list| {
        list.iter().any(|item| item == "secret_text")
            && list.iter().any(|item| item == "secret_key")
    });
    if !keeps_secrets {
        return Err("keep_bindings lacks secrets".to_owned());
    }
    let tags = metadata.get("tags").and_then(Value::as_array);
    if tags != Some(&vec![Value::String(script.to_owned())]) {
        return Err("tags do not name the script".to_owned());
    }
    Ok(())
}

fn store_script(world: &mut World, script: &str, parts: &[FormPart]) -> Result<(), String> {
    let metadata = metadata_of(parts)?;
    check_metadata_head(&metadata, script)?;
    let bindings = metadata
        .get("bindings")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let release = binding_text(&bindings, "plain_text", "text").ok_or("no RELEASE binding")?;
    let bucket =
        binding_text(&bindings, "r2_bucket", "bucket_name").ok_or("no r2_bucket binding")?;
    let old_tag = world
        .scripts
        .get(script)
        .and_then(|state| state.tag.clone());
    let tag = migrate_tag(&metadata, old_tag.as_deref())?;
    let jwt = metadata
        .get("assets")
        .and_then(|assets| assets.get("jwt"))
        .and_then(Value::as_str)
        .ok_or("no assets jwt")?;
    let assets = session_assets(world, script, jwt)?;
    let files = collect_files(parts)?;
    world.scripts.insert(
        script.to_owned(),
        Script {
            tag,
            release: release.clone(),
            bindings,
            metadata,
            files,
            assets,
        },
    );
    let instance = world
        .instances
        .entry(script.to_owned())
        .or_insert_with(|| FakeInstance {
            release: String::new(),
            bucket: String::new(),
            is_set_up: Some(false),
            is_database_ready: true,
            backup_newest_good_at: None,
            is_running: false,
            moving: None,
            move_answer: None,
        });
    instance.release = release;
    instance.bucket = bucket;
    Ok(())
}

fn handle_script(world: &mut World, request: &Request, script: &str, query: &str) -> Answer {
    match request.method {
        Method::Get => match world.scripts.get(script).map(|state| state.tag.clone()) {
            Some(Some(tag)) => ok_result(&json!({ "script": { "migration_tag": tag } })),
            Some(None) => ok_result(&json!({ "script": {} })),
            None => refusal(404, "no script"),
        },
        Method::Put => {
            let Some(body) = &request.body else {
                return refusal(400, "no body");
            };
            let parts = match parse_multipart(body.content_type.as_ref(), &body.bytes) {
                Ok(parts) => parts,
                Err(why) => return refusal(400, &why),
            };
            match store_script(world, script, &parts) {
                Ok(()) => ok_result(&json!({ "id": script })),
                Err(why) => refusal(400, &why),
            }
        }
        Method::Delete => {
            if query != "force=true" {
                return refusal(400, "force is required");
            }
            world.scripts.remove(script);
            world.instances.remove(script);
            world.secrets.remove(script);
            ok_result(&json!({}))
        }
        Method::Post | Method::Patch => refusal(405, "wrong method"),
    }
}

fn handle_secret(world: &mut World, request: &Request, script: &str) -> Answer {
    if !world.scripts.contains_key(script) {
        return refusal(404, "no script");
    }
    let Some(value) = body_json(request) else {
        return refusal(400, "no body");
    };
    let Some(name) = value.get("name").and_then(Value::as_str) else {
        return refusal(400, "no name");
    };
    let Some(text) = value.get("text").and_then(Value::as_str) else {
        return refusal(400, "no text");
    };
    if value.get("type").and_then(Value::as_str) != Some("secret_text") {
        return refusal(400, "not secret_text");
    }
    if name == "ROOT_SECRET" {
        world.root_secret_puts = world.root_secret_puts.saturating_add(1);
    }
    world
        .secrets
        .entry(script.to_owned())
        .or_default()
        .insert(name.to_owned(), text.to_owned());
    ok_result(&json!({}))
}

fn handle_workers(world: &mut World, request: &Request, segs: &[&str], query: &str) -> Answer {
    if segs == ["workers", "assets", "upload"] {
        return handle_upload(world, request, query);
    }
    let is_dispatch = segs.get(1) == Some(&"dispatch")
        && segs.get(2) == Some(&"namespaces")
        && segs.get(4) == Some(&"scripts");
    if !is_dispatch || segs.get(3) != Some(&world.namespace.as_str()) {
        return refusal(404, "not a script");
    }
    let Some(script) = segs.get(5).copied() else {
        return refusal(404, "no script");
    };
    match segs.get(6).copied() {
        None => handle_script(world, request, script, query),
        Some("secrets") => handle_secret(world, request, script),
        Some("assets-upload-session") => handle_session(world, request, script),
        Some(_) => refusal(404, "not a script part"),
    }
}

pub(super) fn route(world: &mut World, request: &Request) -> Answer {
    let auth = auth_of(request);
    let url = request.url.as_str();
    let Some(path_and_query) = url.strip_prefix(&world.api) else {
        return refusal(404, "elsewhere");
    };
    let (path, query) = path_and_query
        .split_once('?')
        .unwrap_or((path_and_query, ""));
    let prefix = format!("/accounts/{}/", world.account_id);
    let Some(rest) = path.strip_prefix(&prefix) else {
        return refusal(404, "no account");
    };
    let segs = segments(rest);
    if segs == ["workers", "assets", "upload"] {
        let valid = bearer(&auth).is_some_and(|token| world.sessions.contains_key(token));
        if !valid {
            return refusal(401, "jwt required");
        }
    } else if bearer(&auth) != Some(world.token.as_str()) {
        return refusal(401, "token required");
    }
    match segs.first().copied() {
        Some("r2") => handle_r2(world, request, &segs),
        Some("workers") => handle_workers(world, request, &segs, query),
        Some(_) | None => refusal(404, "not known"),
    }
}
