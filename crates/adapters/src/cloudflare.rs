//! What the services of Cloudflare that we call have in common: the address, the key, and how they say
//! what went wrong.

use openmind_core::cloud::CloudAccess;
use openmind_core::secret::Secret;
use openmind_ports::http::{Answer, HeaderText, Method, Request, Url};
use openmind_ports::service::{SafeCode, Service, ServiceFault, Step, Written};
use serde::Deserialize;

use crate::client::Profile;

const ACCOUNTS: &str = "https://api.cloudflare.com/client/v4/accounts";

#[derive(Deserialize)]
struct Refusal {
    #[serde(default)]
    errors: Vec<Reason>,
}

#[derive(Deserialize)]
struct Reason {
    code: Option<u32>,
}

fn code(answer: &Answer) -> Option<SafeCode> {
    let refusal: Refusal = serde_json::from_slice(&answer.body).ok()?;
    SafeCode::read(&refusal.errors.first()?.code?.to_string())
}

pub fn profile(service: Service) -> Profile {
    Profile {
        read_code: code,
        // A list of all videos of a studio is long.
        max_answer_bytes: 8_000_000,
        ..Profile::of(service)
    }
}

pub fn account(access: &CloudAccess) -> Url {
    Url::fixed(ACCOUNTS).step(&access.account)
}

pub fn request(access: &CloudAccess, method: Method, url: Url) -> Request {
    let token = Secret::new(format!("Bearer {}", access.token.reveal()));
    Request::new(method, url).header("authorization", HeaderText::Secret(token))
}

/// For a type of ours that JSON can always hold, so this never happens.
pub fn unwritable(service: Service, step: Step) -> ServiceFault {
    ServiceFault {
        service,
        step,
        kind: openmind_ports::service::FaultKind::Refused,
        status: None,
        code: None,
        retry_after: None,
    }
}

pub fn map<T, U>(written: Written<T>, change: impl FnOnce(T) -> U) -> Written<U> {
    match written {
        Written::Done(value) => Written::Done(change(value)),
        Written::Maybe(fault) => Written::Maybe(fault),
        Written::Not(fault) => Written::Not(fault),
    }
}
