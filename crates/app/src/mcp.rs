//! The part of the Model Context Protocol that agents need: say who we are, list the tools, call
//! one. It holds no session. Version 2026-07-28 is spoken in full; the version before it gets its
//! greeting and the same tools.

use serde::Deserialize;
use serde_json::{Map, Value, json};

use openmind_ports::database::DbFault;
use openmind_ports::repos::Store;

use crate::action::Ask;
use crate::actions::Failed;

mod tools;

const VERSION: &str = "2026-07-28";
const VERSION_BEFORE: &str = "2025-11-25";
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
    pub fault: Option<Fault>,
}

/// What broke while a tool worked, when it was not the agent's doing. For the log only: the agent
/// is told the reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub reference: String,
    pub cause: DbFault,
}

struct Said {
    result: Value,
    fault: Option<Fault>,
}

impl From<Value> for Said {
    fn from(result: Value) -> Self {
        Self {
            result,
            fault: None,
        }
    }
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
            fault: None,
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

fn answer(store: &dyn Store, ask: &Ask<'_>, message: &Message) -> Result<Said, Wrong> {
    match message.method.as_str() {
        "server/discover" => Ok(json!({
            "supportedVersions": [VERSION],
            "capabilities": { "tools": {} },
            "ttlMs": KEEP_TOOLS_MS,
            "cacheScope": "public",
        })
        .into()),
        "tools/list" => Ok(json!({
            "tools": tools::list(),
            "ttlMs": KEEP_TOOLS_MS,
            "cacheScope": "public",
        })
        .into()),
        "tools/call" => call(store, ask, &message.params),
        _ => Err(NO_METHOD),
    }
}

fn answer_before(store: &dyn Store, ask: &Ask<'_>, message: &Message) -> Result<Said, Wrong> {
    match message.method.as_str() {
        "initialize" => Ok(json!({
            "protocolVersion": VERSION_BEFORE,
            "capabilities": { "tools": {} },
            "serverInfo": who_we_are(),
        })
        .into()),
        "ping" => Ok(json!({}).into()),
        "tools/list" => Ok(json!({ "tools": tools::list() }).into()),
        "tools/call" => call(store, ask, &message.params),
        _ => Err(NO_METHOD),
    }
}

fn who_we_are() -> Value {
    json!({ "name": "openmind", "version": env!("CARGO_PKG_VERSION") })
}

/// What every answer of this version carries.
fn signed(mut answer: Said) -> Said {
    if let Some(fields) = answer.result.as_object_mut() {
        fields.insert("resultType".to_owned(), json!("complete"));
        fields.insert(
            "_meta".to_owned(),
            json!({ "io.modelcontextprotocol/serverInfo": who_we_are() }),
        );
    }
    answer
}

/// A problem is an answer too, so the agent can read it and do better.
fn call(store: &dyn Store, ask: &Ask<'_>, params: &Map<String, Value>) -> Result<Said, Wrong> {
    let name = params.get("name").and_then(Value::as_str);
    let nothing = Map::new();
    let arguments = params.get("arguments").and_then(Value::as_object);
    let arguments = arguments.unwrap_or(&nothing);
    let answer = tools::call(name.unwrap_or_default(), arguments, store, ask).ok_or(NO_TOOL)?;
    let (data, failed, cause) = match answer {
        Ok(data) => (data, None, None),
        Err(Failed { problem, cause }) => (json!(problem), Some(problem.reference), cause),
    };
    let mut result = json!({
        "content": [{ "type": "text", "text": data.to_string() }],
        "isError": failed.is_some(),
    });
    if let (None, Some(fields)) = (&failed, result.as_object_mut()) {
        fields.insert("structuredContent".to_owned(), data);
    }
    let fault = failed.zip(cause);
    let fault = fault.map(|(reference, cause)| Fault { reference, cause });
    Ok(Said { result, fault })
}

fn written(id: &Value, outcome: Result<Said, Wrong>) -> Reply {
    let (status, body, fault) = match outcome {
        Ok(Said { result, fault }) => {
            let body = json!({ "jsonrpc": "2.0", "id": id, "result": result });
            (200, body, fault)
        }
        Err(wrong) => {
            let mut error = json!({ "code": wrong.code, "message": wrong.message });
            if let (Some(data), Some(fields)) = (wrong.data, error.as_object_mut()) {
                fields.insert("data".to_owned(), data);
            }
            let body = json!({ "jsonrpc": "2.0", "id": id, "error": error });
            (wrong.status, body, None)
        }
    };
    Reply {
        status,
        body: Some(body.to_string()),
        fault,
    }
}
