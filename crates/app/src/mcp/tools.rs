//! The tools of an agent: one for each question it may ask, those for proposing changes, and three
//! that reach every other action. So the list stays short however much Openmind can do.

use openmind_contract::change_sets::{ProposeChanges, ProposedChange};
use openmind_contract::problem::ProblemCode;
use openmind_core::keys::Purpose;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Store;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::action::{Ask, Refusal};
use crate::actions::{Action, Failed, Input, Kind, Outcome, Sent, all};
use crate::run::failed;

/// Every action that an agent may use, with its types. Made from the list of actions; a hook keeps
/// it current.
const ACTIONS: &str = include_str!("../../../../generated/mcp-tools.json");
/// The commands that are tools of their own.
const DIRECT: [&str; 3] = ["propose_changes", "apply_changes", "refuse_changes"];
/// Our API wants at least sixteen characters, which is much to ask of an agent.
const KEY_START: &str = "sent-by-an-agent-";
const KEY: &str = "idempotency_key";

type Answered = Result<Value, Failed>;

/// `None` if there is no such tool.
pub fn call(
    name: &str,
    arguments: &Map<String, Value>,
    store: &dyn Store,
    ask: &Ask<'_>,
) -> Option<Answered> {
    Some(match name {
        "find_actions" => find(arguments, ask),
        "describe_action" => describe(arguments, ask),
        "run_action" => run(arguments, store, ask),
        _ => {
            let action = action(name).filter(is_tool)?;
            let (key, input) = without_key(arguments);
            send(&action, &input, key.as_deref(), store, ask)
        }
    })
}

fn action(name: &str) -> Option<Action> {
    let mut all = all().into_iter();
    all.find(|action| action.facts.scope.is_some() && action.facts.name == name)
}

fn is_tool(action: &Action) -> bool {
    action.kind == Kind::Query || DIRECT.contains(&action.facts.name)
}

fn without_key(arguments: &Map<String, Value>) -> (Option<String>, Map<String, Value>) {
    let mut input = arguments.clone();
    let key = input.remove(KEY);
    let key = key.as_ref().and_then(Value::as_str).map(str::to_owned);
    (key, input)
}

fn send(
    action: &Action,
    input: &Map<String, Value>,
    key: Option<&str>,
    store: &dyn Store,
    ask: &Ask<'_>,
) -> Answered {
    let input = Value::Object(input.clone()).to_string();
    let key = key
        .filter(|key| !key.is_empty())
        .map(|key| format!("{KEY_START}{key}"));
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: key.as_deref(),
    };
    answered((action.run)(store, ask, sent), ask)
}

fn answered(outcome: Outcome, ask: &Ask<'_>) -> Answered {
    let unreadable = DbFault::Corrupt { column: "answer" };
    serde_json::from_str(&outcome?.body).map_err(|_| failed(unreadable.into(), ask))
}

fn problem(refusal: impl Into<Refusal>, ask: &Ask<'_>) -> Failed {
    failed(refusal.into().into(), ask)
}

fn read<T: for<'de> Deserialize<'de>>(
    arguments: &Map<String, Value>,
    ask: &Ask<'_>,
) -> Result<T, Failed> {
    serde_json::from_value(Value::Object(arguments.clone()))
        .map_err(|_| problem(ProblemCode::UnreadableRequest, ask))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    #[serde(default)]
    words: String,
}

/// What it is about, such as `people`: the first part of its address.
fn topic(action: &Action) -> &'static str {
    let path = action.facts.path.trim_start_matches("/api/");
    let path = path.trim_start_matches("v1/");
    path.split('/').next().unwrap_or_default()
}

/// Those with every word in their name, title or description.
fn find(arguments: &Map<String, Value>, ask: &Ask<'_>) -> Answered {
    let Search { words } = read(arguments, ask)?;
    let words = words.to_lowercase();
    let fits = |action: &Action| {
        let facts = action.facts;
        let text = format!("{} {} {}", facts.name, facts.title, facts.description);
        let text = text.to_lowercase();
        words.split_whitespace().all(|word| text.contains(word))
    };
    let found = all()
        .into_iter()
        .filter(|action| action.facts.scope.is_some() && fits(action));
    let actions = found.map(|action| {
        json!({
            "name": action.facts.name,
            "title": action.facts.title,
            "topic": topic(&action),
            "changes_something": action.kind == Kind::Command,
        })
    });
    Ok(json!({ "actions": actions.collect::<Vec<_>>() }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Name {
    name: String,
}

fn describe(arguments: &Map<String, Value>, ask: &Ask<'_>) -> Answered {
    let Name { name } = read(arguments, ask)?;
    let known = action(&name).zip(listed().into_iter().find(|tool| tool.name == name));
    let (action, tool) = known.ok_or_else(|| problem(ProblemCode::NotFound, ask))?;
    let example: Value = serde_json::from_str(&(action.example)()).unwrap_or_default();
    Ok(json!({
        "name": name,
        "description": tool.description,
        "topic": topic(&action),
        "scope": action.facts.scope,
        "changes_something": action.kind == Kind::Command,
        "input_schema": tool.input_schema,
        "answer_schema": tool.output_schema,
        "example": example,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    name: String,
    #[serde(default)]
    input: Map<String, Value>,
    #[serde(default)]
    idempotency_key: Option<String>,
}

/// What an agent may not do alone becomes a proposal of one change.
fn run(arguments: &Map<String, Value>, store: &dyn Store, ask: &Ask<'_>) -> Answered {
    let asked: Run = read(arguments, ask)?;
    let action = action(&asked.name).ok_or_else(|| problem(ProblemCode::NotFound, ask))?;
    let key = asked.idempotency_key.as_deref();
    match send(&action, &asked.input, key, store, ask) {
        Ok(answer) => Ok(json!({ "type": "done", "answer": answer })),
        Err(refused)
            if refused.problem.code == ProblemCode::NeedsPerson && action.step.is_some() =>
        {
            let proposal = propose(&action, asked.input, key, store, ask)?;
            Ok(json!({ "type": "proposed", "change_set": proposal }))
        }
        Err(refused) => Err(refused),
    }
}

fn propose(
    action: &Action,
    input: Map<String, Value>,
    key: Option<&str>,
    store: &dyn Store,
    ask: &Ask<'_>,
) -> Answered {
    let proposal = json!(ProposeChanges {
        title: action.facts.title.to_owned().into(),
        changes: vec![ProposedChange {
            action: action.facts.name.to_owned(),
            input,
        }],
    });
    let nothing = Map::new();
    let proposal = proposal.as_object().unwrap_or(&nothing);
    let propose = self::action("propose_changes");
    let propose = propose.ok_or_else(|| problem(ProblemCode::NotFound, ask))?;
    // The key belongs to the action itself. Its proposal has another, made from it, so the same
    // request sent twice finds the same proposal.
    let key = key.map(|key| {
        let root = &ask.secrets.root;
        root.mark_text(Purpose::Request, &format!("the proposal of {key}"))
    });
    send(&propose, proposal, key.as_deref(), store, ask)
}

/// A tool as the protocol wants it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tool {
    name: String,
    title: String,
    description: String,
    input_schema: Map<String, Value>,
    output_schema: Value,
    annotations: Value,
}

fn listed() -> Vec<Tool> {
    serde_json::from_str(ACTIONS).unwrap_or_default()
}

pub fn list() -> Value {
    let kind_of = |tool: &Tool| {
        let action = action(&tool.name).filter(is_tool)?;
        Some(action.kind)
    };
    let direct = listed()
        .into_iter()
        .filter_map(|tool| match kind_of(&tool)? {
            Kind::Query => Some(tool),
            Kind::Command => Some(with_key(tool)),
        });
    let direct = direct.map(|tool| json!(tool));
    let tools = direct.chain([find_tool(), describe_tool(), run_tool()]);
    Value::Array(tools.collect())
}

fn key_schema() -> Value {
    json!({
        "type": "string",
        "minLength": 4,
        "maxLength": 100,
        "description": "A new text for each new change. Send the same one when you try the same \
                        change again, so that it is made once.",
    })
}

fn with_key(mut tool: Tool) -> Tool {
    let properties = tool.input_schema.get_mut("properties");
    if let Some(properties) = properties.and_then(Value::as_object_mut) {
        properties.insert(KEY.to_owned(), key_schema());
    }
    let required = tool.input_schema.get_mut("required");
    if let Some(required) = required.and_then(Value::as_array_mut) {
        required.push(KEY.into());
    }
    tool
}

fn find_tool() -> Value {
    json!({
        "name": "find_actions",
        "title": "Find an action",
        "description": "Finds what Openmind can do that has no tool of its own, such as adding a \
                        room, a service, a class series or a person. Without words it lists all.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "words": { "type": "string", "description": "Such as `series` or `tag person`." },
            },
            "additionalProperties": false,
        },
        "annotations": { "readOnlyHint": true, "openWorldHint": false },
    })
}

fn describe_tool() -> Value {
    json!({
        "name": "describe_action",
        "title": "Describe an action",
        "description": "What an action takes and answers, with an example. Read it before you run \
                        or propose the action.",
        "inputSchema": {
            "type": "object",
            "properties": { "name": { "type": "string" } },
            "required": ["name"],
            "additionalProperties": false,
        },
        "annotations": { "readOnlyHint": true, "openWorldHint": false },
    })
}

fn run_tool() -> Value {
    json!({
        "name": "run_action",
        "title": "Run an action",
        "description": "Runs one action. One that reaches clients is not run: it becomes a \
                        proposal, and a person decides at its `address`. For changes that belong \
                        together, use propose_changes instead.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "name": { "type": "string" },
                "input": { "type": "object", "description": "As describe_action says." },
                KEY: key_schema(),
            },
            "required": ["name", "input"],
            "additionalProperties": false,
        },
        "annotations": {
            "readOnlyHint": false,
            "destructiveHint": true,
            "idempotentHint": true,
            "openWorldHint": false,
        },
    })
}
