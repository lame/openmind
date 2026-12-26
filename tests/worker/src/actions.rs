//! Runs every action's example on the platform's database, with the SQL of the product.

use openmind_app::action::{Ask, Command, Query};
use openmind_app::actions::{self, Sent, Visit};
use openmind_core::access::{Actor, Role, RoleAt, Scope, Strength};
use openmind_core::id::{Id, Kind, Person};
use openmind_platform::ambient::{IDS, WorkerClock};
use openmind_platform::database::DurableDatabase;
use openmind_ports::ambient::{Clock, IdSource};
use openmind_ports::database::{Database, DbFault, Sql};
use openmind_store::migrations;
use openmind_store::repos::SqlStore;
use schemars::JsonSchema;
use worker::{DurableObject, Env, Request, Response, Result, State, durable_object, wasm_bindgen};

const COMPANY: &str =
    "INSERT INTO company VALUES (1, 'com_1', 'Harbour Yoga', 'en', '{}', '{}', 1, 0)";

#[durable_object]
#[derive(Debug)]
pub struct Actions {
    state: State,
}

struct Examples(Vec<String>);

impl Visit for Examples {
    fn query<Q: Query<Answer: JsonSchema> + JsonSchema>(&mut self) {
        self.0.extend(serde_json::to_string(&Q::example()));
    }

    fn command<C: Command<Done: JsonSchema> + JsonSchema>(&mut self) {
        self.0.extend(serde_json::to_string(&C::example()));
    }
}

impl DurableObject for Actions {
    fn new(state: State, _env: Env) -> Self {
        Self { state }
    }

    /// Answers one line for each action: its name, then its answer.
    async fn fetch(&self, _request: Request) -> Result<Response> {
        let database = DurableDatabase::of(&self.state);
        let ready = migrations::migrate(&database, migrations::ALL, WorkerClock.now());
        let filled: std::result::Result<_, DbFault> = database.transact(|tx| tx.script(COMPANY));
        let owner: std::result::Result<Id<Person>, _> = IDS.next(Person::PREFIX).parse();
        let (Ok(_), Ok(()), Ok(id)) = (ready, filled, owner) else {
            return Response::error("could not start", 500);
        };
        let roles = vec![RoleAt {
            role: Role::Owner,
            at: Scope::Company,
        }];
        let actor = Actor::Person {
            id,
            roles,
            strength: Strength::Strong,
        };
        Response::ok(run_all(&SqlStore(database), &actor))
    }
}

fn run_all(store: &SqlStore<DurableDatabase>, actor: &Actor) -> String {
    let mut examples = Examples(Vec::new());
    actions::visit(&mut examples);
    let ask = Ask {
        actor,
        now: WorkerClock.now(),
        ids: &IDS,
    };
    let lines = actions::all().into_iter().zip(&examples.0);
    let lines = lines.map(|(action, input)| {
        let sent = Sent {
            input,
            idempotency_key: Some("a-key-of-one-press"),
        };
        match (action.run)(store, &ask, sent) {
            Ok(answer) => format!("{} {answer}", action.facts.name),
            Err(failed) => format!("{} failed: {failed:?}", action.facts.name),
        }
    });
    lines.collect::<Vec<_>>().join("\n")
}
