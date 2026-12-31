//! One Worker inside a dispatch namespace, by its name. In tests a service binding stands there.

use worker::js_sys::{Array, Function, Promise, Reflect};
use worker::wasm_bindgen::{JsCast, JsValue};
use worker::wasm_bindgen_futures::JsFuture;
use worker::{Env, Error, Fetcher, Result};

/// Looks up a Worker by its script name. A dispatch namespace answers at once and a service binding
/// answers with a promise, so the answer is always awaited.
pub async fn named(env: &Env, binding: &str, script: &str) -> Result<Fetcher> {
    let target = Reflect::get(env, &JsValue::from_str(binding))?;
    if target.is_undefined() || target.is_null() {
        return Err(Error::RustError(format!("no binding {binding}")));
    }
    let get = Reflect::get(&target, &JsValue::from_str("get"))?;
    if get.is_undefined() || get.is_null() {
        return Err(Error::RustError(format!("{binding} has no get")));
    }
    // The `get` of a service binding is callable, but no `Function`, and its `call` would be asked of
    // the other Worker. So it is applied from outside.
    let get: Function = get.unchecked_into();
    let answer = Reflect::apply(&get, &target, &Array::of1(&JsValue::from_str(script)))?;
    let answer = JsFuture::from(Promise::resolve(&answer)).await?;
    if answer.is_undefined() || answer.is_null() {
        return Err(Error::RustError(format!("no worker named {script}")));
    }
    Ok(Fetcher::unchecked_from_js(answer))
}
