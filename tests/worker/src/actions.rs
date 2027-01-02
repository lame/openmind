//! Runs every action's example on the platform's database, with the SQL of the product.

use openmind_app::action::{Ask, Command, Query, Secrets};
use openmind_app::actions::{self, Input, Sent, Visit};
use openmind_core::access::{Actor, HeldRole, Role, RoleAt, Scope, Strength};
use openmind_core::connection::Connection;
use openmind_core::id::Id;
use openmind_core::keys::RootKey;
use openmind_core::variable::Values;
use openmind_platform::ambient::{IDS, WorkerClock, WorkerEntropy};
use openmind_platform::database::DurableDatabase;
use openmind_ports::ambient::Clock;
use openmind_ports::database::{Database, DbFault, Sql};
use openmind_store::migrations;
use openmind_store::repos::SqlStore;
use openmind_testkit::ambient::EXAMPLE_ROOT;
use schemars::JsonSchema;
use worker::{DurableObject, Env, Request, Response, Result, State, durable_object, wasm_bindgen};

const COMPANY: &str =
    "INSERT INTO company VALUES (1, 'com_1', 'Harbour Yoga', 'en', '{}', '{}', 1, 0);
     INSERT INTO merchants VALUES
       ('mer_00000000010000000000000000', 'Harbour', 'USD', 'America/New_York', 'none', 'setup', NULL, 0);
     INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
     VALUES ('per_00000000010000000000000000', 'Ana', 'Diaz', 'active', 0, 0);
     INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
     VALUES ('rol_00000000010000000000000000', 'per_00000000010000000000000000', 'owner', 0);";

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
        let (Ok(_), Ok(()), Ok(root)) = (ready, filled, RootKey::read(EXAMPLE_ROOT)) else {
            return Response::error("could not start", 500);
        };
        let roles = vec![RoleAt {
            role: HeldRole::Named(Role::Owner),
            at: Scope::Company,
        }];
        let actor = Actor::Person {
            id: Id::example(1),
            roles,
            held_back: Vec::new(),
            strength: Strength::Strong,
        };
        let secrets = Secrets {
            root,
            set_up_code: None,
            variables: Values::default(),
            given: Values::default(),
            is_test: false,
            is_monitored: false,
        };
        Response::ok(run_all(&SqlStore(database), &actor, &secrets))
    }
}

fn run_all(store: &SqlStore<DurableDatabase>, actor: &Actor, secrets: &Secrets) -> String {
    let mut examples = Examples(Vec::new());
    actions::visit(&mut examples);
    let ask = Ask {
        page: None,
        pieces: None,
        connection: Connection::Unknown,
        network: "",
        at_box: None,
        actor,
        session: None,
        desk: None,
        entropy: &WorkerEntropy,
        secrets,
        outside: None,
        now: WorkerClock.now(),
        origin: "https://studio.example",
        ids: &IDS,
        sends_marketing: true,
    };
    let lines = actions::all().into_iter().zip(&examples.0);
    let lines = lines.map(|(action, input)| {
        let sent = Sent {
            input: Input::Json(input),
            idempotency_key: Some(&format!("the-key-of-{}", action.facts.name)),
        };
        match (action.run)(store, &ask, sent) {
            Ok(answer) => format!("{} {}", action.facts.name, answer.body),
            Err(failed) => format!("{} failed: {:?}", action.facts.name, failed.problem.code),
        }
    });
    lines.collect::<Vec<_>>().join("\n")
}
