//! One case of the database suite in each object, so each has an empty database.

use openmind_platform::database::DurableDatabase;
use openmind_testkit::database_suite::cases;
use worker::{DurableObject, Env, Request, Response, Result, State, durable_object, wasm_bindgen};

#[durable_object]
#[derive(Debug)]
pub struct Suite {
    database: DurableDatabase,
}

impl DurableObject for Suite {
    fn new(state: State, _env: Env) -> Self {
        Self {
            database: DurableDatabase::of(&state),
        }
    }

    /// `/SUITE/<number of the case>/run`: answers the name of the case, then what failed. After
    /// the last case it answers 404.
    async fn fetch(&self, request: Request) -> Result<Response> {
        let path = request.path();
        let case = path
            .split('/')
            .nth(2)
            .and_then(|number| number.parse::<usize>().ok())
            .and_then(|number| cases().into_iter().nth(number));
        match case {
            Some((name, run)) => {
                let outcome = run(&self.database).err().unwrap_or_default();
                Response::ok(format!("{name}\n{outcome}"))
            }
            None => Response::error("no such case", 404),
        }
    }
}
