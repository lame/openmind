//! Calls an address with the real `Http`, and says how it went.

use jiff::SignedDuration;
use openmind_platform::http::WorkerHttp;
use openmind_ports::http::{Body, HeaderText, Http, Limits, Method, Request, Url};
use worker::{Response, Result};

/// `/call?to=<address>&ms=<deadline>&max=<bytes>&method=<GET or POST>`
#[expect(clippy::disallowed_methods, reason = "this tests the port itself")]
pub async fn call(request: &worker::Request) -> Result<Response> {
    let url = request.url()?;
    let asked = |name: &str| {
        url.query_pairs()
            .find_map(|(other, value)| (other == name).then(|| value.into_owned()))
    };
    let number = |name: &str, usual: u32| {
        asked(name)
            .and_then(|text| text.parse().ok())
            .unwrap_or(usual)
    };
    let Some(to) = asked("to").and_then(|to| Url::parse(&to)) else {
        return Response::error("no address", 400);
    };
    let mut call =
        Request::new(Method::Get, to).header("x-test", HeaderText::Plain("one".to_owned()));
    if asked("method").as_deref() == Some("POST") {
        call.method = Method::Post;
        call.body = Some(Body {
            content_type: "text/plain".into(),
            bytes: b"hello".to_vec(),
        });
    }
    let limits = Limits {
        deadline: SignedDuration::from_millis(i64::from(number("ms", 5_000))),
        max_bytes: usize::try_from(number("max", 1_000)).unwrap_or(usize::MAX),
    };
    match WorkerHttp.send(&call, limits).await {
        Ok(answer) => Response::ok(format!(
            "{} {} {}",
            answer.status,
            answer.header("x-answer").unwrap_or("-"),
            String::from_utf8_lossy(&answer.body)
        )),
        Err(reason) => Response::ok(format!("{reason:?}")),
    }
}
