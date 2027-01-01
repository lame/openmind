//! [`Moments`] of the Durable Object's own `SQLite`. Cloudflare keeps each change for 30 days. The
//! `worker` crate has no name for this, so the platform's own object is asked.

use async_trait::async_trait;
use openmind_ports::database::DbFault;
use openmind_ports::moments::{Bookmark, Moments};
use worker::js_sys::{Function, Promise, Reflect};
use worker::wasm_bindgen::{JsCast, JsValue};
use worker::wasm_bindgen_futures::JsFuture;
use worker::{State, Storage};

pub struct DurableMoments(Storage);

impl std::fmt::Debug for DurableMoments {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DurableMoments(..)")
    }
}

impl DurableMoments {
    pub fn of(state: &State) -> Self {
        Self(state.storage())
    }

    async fn ask(&self) -> Result<JsValue, JsValue> {
        let raw: &JsValue = self.0.as_raw().as_ref();
        let ask: Function = Reflect::get(raw, &"getCurrentBookmark".into())?.dyn_into()?;
        let asked: Promise = ask.call0(raw)?.dyn_into()?;
        JsFuture::from(asked).await
    }
}

#[async_trait(?Send)]
impl Moments for DurableMoments {
    async fn current(&self) -> Result<Bookmark, DbFault> {
        let answer = self.ask().await.map_err(|_| DbFault::Unavailable)?;
        let text = answer.as_string().filter(|text| !text.is_empty());
        text.map(Bookmark).ok_or(DbFault::Unavailable)
    }
}
