use jiff::Timestamp;
use openmind_core::keys::{RootKey, token_hash};
use openmind_ports::http::{Answer, Method, Request};
use serde_json::{Value, json};

use super::routes::refusal;
use super::{FAR_FUTURE_MS, FakeInstance, World, auth_of, bearer};

fn inside_answer(status: u16, body: &Value) -> Answer {
    Answer {
        status,
        headers: Vec::new(),
        body: serde_json::to_vec(body).unwrap(),
    }
}

fn inside_state(world: &World, script: &str, instance: &FakeInstance) -> Value {
    let secrets = world.secrets.get(script);
    let root_key = secrets
        .and_then(|map| map.get("ROOT_SECRET"))
        .and_then(|text| RootKey::read(text).ok())
        .map(|root| root.name());
    let has_root = root_key.is_some();
    let has_code = secrets.is_some_and(|map| map.contains_key("SETUP_CODE"));
    let backup = json!({
        "newest_good_at": instance.backup_newest_good_at,
        "newest_good_id": null,
        "is_failing": false,
        "is_running": instance.is_running,
        "failed_tries": 0
    });
    json!({
        "release": instance.release,
        "database": if instance.is_database_ready { "ready" } else { "refused" },
        "fault": null,
        "steps_here": 1,
        "steps_known": 1,
        "is_set_up": instance.is_set_up,
        "has_root_key": has_root,
        "root_key": root_key,
        "has_set_up_code": has_code,
        "has_bucket": true,
        "sends_email": false,
        "backup": backup,
        "held": null,
        "moving": instance.moving
    })
}

fn move_answer(set: Option<&(u16, Value)>, method: Method, path: &str) -> Answer {
    let is_known = matches!(
        (method, path),
        (Method::Post, "begin" | "rehearse" | "go" | "call-off") | (Method::Get, "standing")
    );
    if !is_known {
        return refusal(404, "not a move address");
    }
    match set {
        Some((status, body)) => inside_answer(*status, body),
        None => refusal(404, "no move"),
    }
}

pub(super) fn answer_inside(world: &mut World, script: &str, request: &Request) -> Answer {
    let auth = auth_of(request);
    let Some(key) = bearer(&auth) else {
        return refusal(401, "no key");
    };
    let hash = token_hash(key);
    let Some(instance) = world.instances.get(script) else {
        return refusal(401, "no instance");
    };
    let has_door = world
        .buckets
        .get(&instance.bucket)
        .and_then(|objects| objects.get(&format!("upkeep/door/{hash}")))
        .is_some();
    if !has_door {
        return refusal(401, "the door is not open");
    }
    let url = request.url.as_str();
    if request.method == Method::Get && url.ends_with("/api/upkeep/state") {
        let state = inside_state(world, script, instance);
        return inside_answer(200, &state);
    }
    if let Some(rest) = url.split_once("/api/upkeep/move/").map(|(_, rest)| rest) {
        return move_answer(instance.move_answer.as_ref(), request.method, rest);
    }
    if request.method == Method::Post && url.ends_with("/api/upkeep/backup") {
        let far = Timestamp::from_millisecond(FAR_FUTURE_MS).unwrap();
        if let Some(instance) = world.instances.get_mut(script) {
            instance.backup_newest_good_at = Some(far);
        }
        return inside_answer(202, &json!({ "asked_at": far }));
    }
    refusal(404, "not an upkeep address")
}
