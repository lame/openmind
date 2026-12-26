//! What the design expects of the platform, one behaviour for each path.

use std::cell::Cell;
use std::time::Duration;

use openmind_platform::database::DurableDatabase;
use openmind_platform::files::BucketFiles;
use openmind_ports::database::{Database, DbFault, Row, Sql};
use openmind_testkit::files::faults_in;
use worker::js_sys::{Function, Promise, Reflect};
use worker::wasm_bindgen::{JsCast, JsValue};
use worker::wasm_bindgen_futures::JsFuture;
use worker::{
    Delay, DurableObject, Env, Error, Request, Response, Result, State, WebSocket,
    WebSocketIncomingMessage, WebSocketPair, durable_object, wasm_bindgen,
};

#[durable_object]
#[derive(Debug)]
pub struct Platform {
    state: State,
    database: DurableDatabase,
    files: BucketFiles,
    /// How many requests this copy of the object in memory has seen.
    seen: Cell<u32>,
}

impl DurableObject for Platform {
    fn new(state: State, env: Env) -> Self {
        let database = DurableDatabase::of(&state);
        Self {
            state,
            database,
            files: BucketFiles(env.bucket("FILES").ok()),
            seen: Cell::new(0),
        }
    }

    async fn fetch(&self, request: Request) -> Result<Response> {
        self.seen.set(self.seen.get().saturating_add(1));
        let path = request.path();
        match path.split('/').nth(3) {
            Some("seen") => Response::ok(self.seen.get().to_string()),
            Some("note") => self.note(),
            Some("notes") => self.notes(),
            Some("alarm") => self.set_alarm().await,
            Some("socket") => self.open_socket(),
            Some("slow") => self.slow().await,
            Some("bookmark") => self.bookmark().await,
            Some("files") => Response::ok(faults_in(&self.files).await),
            Some("panic") => self.fall_over(),
            _ => Response::error("no such test", 404),
        }
    }

    async fn alarm(&self) -> Result<Response> {
        self.note()
    }

    async fn websocket_message(
        &self,
        socket: WebSocket,
        _message: WebSocketIncomingMessage,
    ) -> Result<()> {
        self.seen.set(self.seen.get().saturating_add(1));
        let tags = self.state.get_tags(&socket).join(",");
        socket.send_with_str(format!("{tags} {}", self.seen.get()))
    }

    async fn websocket_close(
        &self,
        _socket: WebSocket,
        _code: usize,
        _reason: String,
        _was_clean: bool,
    ) -> Result<()> {
        Ok(())
    }
}

fn failed(fault: &DbFault) -> Error {
    Error::RustError(fault.to_string())
}

const NOTES: &str = "CREATE TABLE IF NOT EXISTS notes (at INTEGER PRIMARY KEY) STRICT";

impl Platform {
    fn note(&self) -> Result<Response> {
        self.database
            .transact(|tx| {
                tx.script(NOTES)?;
                tx.run("INSERT INTO notes DEFAULT VALUES", &[])
            })
            .map_err(|fault| failed(&fault))?;
        self.notes()
    }

    fn notes(&self) -> Result<Response> {
        let count = |row: &dyn Row| row.int("n");
        let counts = self
            .database
            .look(|tx| {
                tx.script(NOTES)?;
                tx.rows("SELECT count(*) AS n FROM notes", &[], count)
            })
            .map_err(|fault| failed(&fault))?;
        Response::ok(counts.iter().map(i64::to_string).collect::<String>())
    }

    async fn set_alarm(&self) -> Result<Response> {
        self.state
            .storage()
            .set_alarm(Duration::from_millis(50))
            .await?;
        Response::ok("set")
    }

    fn open_socket(&self) -> Result<Response> {
        let pair = WebSocketPair::new()?;
        self.state
            .accept_websocket_with_tags(&pair.server, &["studio:1:schedule"]);
        Response::from_websocket(pair.client)
    }

    /// Waits long enough for another request to come in between, also on a busy computer. The panic
    /// ends the wait.
    async fn slow(&self) -> Result<Response> {
        self.note()?;
        Delay::from(Duration::from_secs(5)).await;
        Response::ok("done")
    }

    /// The place in the last 30 days that the database is at now. The `worker` crate has no name
    /// for it, so the platform's own object is asked.
    async fn bookmark(&self) -> Result<Response> {
        let storage = self.state.storage();
        let raw: &JsValue = storage.as_raw().as_ref();
        let ask: Function = Reflect::get(raw, &"getCurrentBookmark".into())?.dyn_into()?;
        let bookmark = JsFuture::from(Promise::from(ask.call0(raw)?)).await?;
        Response::ok(bookmark.as_string().unwrap_or_default())
    }

    /// Writes, then panics, all without a pause.
    fn fall_over(&self) -> Result<Response> {
        self.note()?;
        panic!("on purpose");
    }
}
