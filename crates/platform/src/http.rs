//! [`Http`] over the platform's `fetch`.

use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use futures_util::future::{Either, select};
use jiff::SignedDuration;
use openmind_ports::http::{Answer, Http, Limits, Method, NoAnswer, Pause, Request};
use worker::js_sys::Uint8Array;
use worker::{
    AbortController, Delay, Fetch, Fetcher, Headers, RequestInit, RequestRedirect, Response,
};

#[derive(Clone, Copy, Debug)]
pub struct WorkerHttp;

#[async_trait(?Send)]
impl Http for WorkerHttp {
    async fn send(&self, request: &Request, limits: Limits) -> Result<Answer, NoAnswer> {
        let deadline = Duration::try_from(limits.deadline).map_err(|_| NoAnswer::TimedOut)?;
        let stop = AbortController::default();
        let signal = stop.signal();
        let exchange = async {
            let request = translate(request).map_err(|_| NoAnswer::ConnectionLost)?;
            let response = Fetch::Request(request)
                .send_with_signal(&signal)
                .await
                .map_err(|_| NoAnswer::ConnectionLost)?;
            read(response, limits.max_bytes).await
        };
        match select(Box::pin(exchange), Delay::from(deadline)).await {
            Either::Left((answer, _)) => answer,
            Either::Right(((), _)) => {
                stop.abort();
                Err(NoAnswer::TimedOut)
            }
        }
    }
}

/// [`Http`] to one other Worker, by a service binding. Whatever the address says, only that Worker
/// hears of it, and nothing goes over the internet.
#[derive(Clone, Debug)]
pub struct BoundHttp(pub Fetcher);

impl BoundHttp {
    /// Sends one request through the bound Worker, for a port that wraps this adapter.
    pub async fn ask(&self, request: &Request, limits: Limits) -> Result<Answer, NoAnswer> {
        let deadline = Duration::try_from(limits.deadline).map_err(|_| NoAnswer::TimedOut)?;
        let exchange = async {
            let request = translate(request).map_err(|_| NoAnswer::ConnectionLost)?;
            let response = self.0.fetch_request(request).await;
            read(
                response.map_err(|_| NoAnswer::ConnectionLost)?,
                limits.max_bytes,
            )
            .await
        };
        match select(Box::pin(exchange), Delay::from(deadline)).await {
            Either::Left((answer, _)) => answer,
            Either::Right(((), _)) => Err(NoAnswer::TimedOut),
        }
    }
}

#[async_trait(?Send)]
impl Http for BoundHttp {
    async fn send(&self, request: &Request, limits: Limits) -> Result<Answer, NoAnswer> {
        self.ask(request, limits).await
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WorkerPause;

#[async_trait(?Send)]
impl Pause for WorkerPause {
    async fn pause(&self, time: SignedDuration) {
        Delay::from(Duration::try_from(time).unwrap_or_default()).await;
    }
}

fn translate(request: &Request) -> worker::Result<worker::Request> {
    let headers = Headers::new();
    for (name, text) in &request.headers {
        headers.set(name, text.reveal())?;
    }
    let mut init = RequestInit::new();
    if let Some(body) = &request.body {
        headers.set("content-type", body.content_type.as_ref())?;
        init.with_body(Some(Uint8Array::from(body.bytes.as_slice()).into()));
    }
    init.with_headers(headers)
        .with_method(match request.method {
            Method::Get => worker::Method::Get,
            Method::Post => worker::Method::Post,
            Method::Put => worker::Method::Put,
            Method::Patch => worker::Method::Patch,
            Method::Delete => worker::Method::Delete,
        })
        .with_redirect(RequestRedirect::Manual);
    worker::Request::new_with_init(request.url.as_str(), &init)
}

async fn read(mut response: Response, max_bytes: usize) -> Result<Answer, NoAnswer> {
    let mut body = Vec::new();
    let status = response.status_code();
    // An answer without a body, such as 204, has no stream.
    if let Ok(mut chunks) = response.stream() {
        while let Some(chunk) = chunks.next().await {
            body.extend(chunk.map_err(|_| NoAnswer::ConnectionLost)?);
            if body.len() > max_bytes {
                return Err(NoAnswer::TooLarge { status });
            }
        }
    }
    Ok(Answer {
        status,
        headers: response.headers().entries().collect(),
        body,
    })
}
