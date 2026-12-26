//! The part of the Model Context Protocol that agents need: say who we are, list the tools, call
//! one. It holds no session. Version 2026-07-28 is spoken in full; the version before it gets its
//! greeting and the same tools.

use serde::Deserialize;
use serde_json::{Map, Value, json};

use openmind_ports::repos::Store;

use crate::action::Ask;
use crate::actions::{self, Input, Sent};

const VERSION: &str = "2026-07-28";
const VERSION_BEFORE: &str = "2025-11-25";
/// Made from the list of actions. A test of the hooks keeps it current.
const TOOLS: &str = include_str!("../../../generated/mcp-tools.json");
/// Tools change only with a release.
const KEEP_TOOLS_MS: u32 = 300_000;

/// What arrived, with the headers that repeat parts of the body.
#[derive(Clone, Copy, Debug)]
pub struct Post<'a> {
    /// `MCP-Protocol-Version`
    pub version: Option<&'a str>,
    /// `Mcp-Method`
    pub method: Option<&'a str>,
    /// `Mcp-Name`
    pub name: Option<&'a str>,
    pub body: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    /// Nothing after a notification.
    pub body: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    id: Value,
    method: String,
    #[serde(default)]
    params: Map<String, Value>,
}

struct Wrong {
    status: u16,
    code: i32,
    message: &'static str,
    data: Option<Value>,
}

impl Wrong {
    const fn new(status: u16, code: i32, message: &'static str) -> Self {
        Self {
            status,
            code,
            message,
            data: None,
        }
    }
}

const NOT_JSON: Wrong = Wrong::new(400, -32700, "Parse error");
const NO_METHOD: Wrong = Wrong::new(404, -32601, "Method not found");
const NO_META: Wrong = Wrong::new(400, -32602, "Required _meta fields are missing");
const NO_TOOL: Wrong = Wrong::new(400, -32602, "Unknown tool");
const OTHER_HEADER: Wrong = Wrong::new(400, -32020, "A header does not match the body");

pub fn reply(store: &dyn Store, ask: &Ask<'_>, post: Post<'_>) -> Reply {
    let Ok(message) = serde_json::from_str::<Message>(post.body) else {
        return written(&Value::Null, Err(NOT_JSON));
    };
    if message.id.is_null() {
        return Reply {
            status: 202,
            body: None,
        };
    }
    let outcome = if speaks_before(&message, post) {
        // That version tells every refusal inside an answer with status 200.
        answer_before(store, ask, &message).map_err(|wrong| Wrong {
            status: 200,
            ..wrong
        })
    } else {
        check(&message, post)
            .and_then(|()| answer(store, ask, &message))
            .map(signed)
    };
    written(&message.id, outcome)
}

fn meta<'a>(message: &'a Message, field: &str) -> Option<&'a Value> {
    let name = format!("io.modelcontextprotocol/{field}");
    message.params.get("_meta")?.get(name)
}

fn speaks_before(message: &Message, post: Post<'_>) -> bool {
    meta(message, "protocolVersion").is_none()
        && message.method != "server/discover"
        && post.version.is_none_or(|version| version == VERSION_BEFORE)
}

/// The headers repeat the body so that a proxy can read them. They must agree, or a proxy could be
/// told one thing and we another.
fn check(message: &Message, post: Post<'_>) -> Result<(), Wrong> {
    let asked = meta(message, "protocolVersion").and_then(Value::as_str);
    let (Some(asked), Some(_)) = (asked, meta(message, "clientCapabilities")) else {
        return Err(NO_META);
    };
    if post.version != Some(asked) {
        return Err(OTHER_HEADER);
    }
    if asked != VERSION {
        return Err(Wrong {
            data: Some(json!({ "supported": [VERSION], "requested": asked })),
            ..Wrong::new(400, -32022, "Unsupported protocol version")
        });
    }
    let name = message.params.get("name").and_then(Value::as_str);
    let same_name = message.method != "tools/call" || post.name == name;
    if post.method == Some(message.method.as_str()) && same_name {
        Ok(())
    } else {
        Err(OTHER_HEADER)
    }
}

fn answer(store: &dyn Store, ask: &Ask<'_>, message: &Message) -> Result<Value, Wrong> {
    match message.method.as_str() {
        "server/discover" => Ok(json!({
            "supportedVersions": [VERSION],
            "capabilities": { "tools": {} },
            "ttlMs": KEEP_TOOLS_MS,
            "cacheScope": "public",
        })),
        "tools/list" => Ok(json!({
            "tools": tools(),
            "ttlMs": KEEP_TOOLS_MS,
            "cacheScope": "public",
        })),
        "tools/call" => call(store, ask, &message.params),
        _ => Err(NO_METHOD),
    }
}

fn answer_before(store: &dyn Store, ask: &Ask<'_>, message: &Message) -> Result<Value, Wrong> {
    match message.method.as_str() {
        "initialize" => Ok(json!({
            "protocolVersion": VERSION_BEFORE,
            "capabilities": { "tools": {} },
            "serverInfo": who_we_are(),
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => call(store, ask, &message.params),
        _ => Err(NO_METHOD),
    }
}

fn who_we_are() -> Value {
    json!({ "name": "openmind", "version": env!("CARGO_PKG_VERSION") })
}

fn tools() -> Value {
    serde_json::from_str(TOOLS).unwrap_or_default()
}

/// What every answer of this version carries.
fn signed(mut answer: Value) -> Value {
    if let Some(fields) = answer.as_object_mut() {
        fields.insert("resultType".to_owned(), json!("complete"));
        fields.insert(
            "_meta".to_owned(),
            json!({ "io.modelcontextprotocol/serverInfo": who_we_are() }),
        );
    }
    answer
}

/// Runs an action. A problem is an answer too, so the agent can read it and do better.
fn call(store: &dyn Store, ask: &Ask<'_>, params: &Map<String, Value>) -> Result<Value, Wrong> {
    let name = params.get("name").and_then(Value::as_str);
    let action = actions::all()
        .into_iter()
        .find(|action| action.facts.scope.is_some() && Some(action.facts.name) == name)
        .ok_or(NO_TOOL)?;
    let input = params
        .get("arguments")
        .map_or_else(|| "{}".to_owned(), Value::to_string);
    let sent = Sent {
        input: Input::Json(&input),
        // The first command an agent may use decides how it names a repeat.
        idempotency_key: None,
    };
    let (text, failed) = match (action.run)(store, ask, sent) {
        Ok(answer) => (answer.body, false),
        Err(failed) => (json!(failed.problem).to_string(), true),
    };
    let mut result = json!({
        "content": [{ "type": "text", "text": text }],
        "isError": failed,
    });
    if let (false, Some(fields)) = (failed, result.as_object_mut()) {
        let data = serde_json::from_str(&text).unwrap_or_default();
        fields.insert("structuredContent".to_owned(), data);
    }
    Ok(result)
}

fn written(id: &Value, outcome: Result<Value, Wrong>) -> Reply {
    let (status, body) = match outcome {
        Ok(result) => (200, json!({ "jsonrpc": "2.0", "id": id, "result": result })),
        Err(wrong) => {
            let mut error = json!({ "code": wrong.code, "message": wrong.message });
            if let (Some(data), Some(fields)) = (wrong.data, error.as_object_mut()) {
                fields.insert("data".to_owned(), data);
            }
            let body = json!({ "jsonrpc": "2.0", "id": id, "error": error });
            (wrong.status, body)
        }
    };
    Reply {
        status,
        body: Some(body.to_string()),
    }
}
