//! The real `Host`: Cloudflare's API, the dispatch namespace and the directory over one account.

use std::fmt;
use std::rc::Rc;

use async_trait::async_trait;
use jiff::SignedDuration;
use openmind_core::secret::Secret;
use openmind_ports::ambient::Entropy;
use openmind_ports::http::{Answer, HeaderText, Http, Limits, Method, NoAnswer, Request, Url};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::operation::Release;
use crate::package::Package;
use crate::run::{Door, Health, Host, HostFault, Hosted, Instance, MoveAnswer, MoveAsked};

mod door;
mod multipart;
mod remove;
mod script;
#[cfg(test)]
mod tests;
pub mod tidy;
mod usage;

pub use script::Uploads;

const CALL_DEADLINE: SignedDuration = SignedDuration::from_secs(60);
const CALL_MAX_BYTES: usize = 4_194_304;

/// One Cloudflare account and the Workers for Platforms namespace in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub account_id: String,
    pub namespace: String,
    pub token: Secret,
    pub api: Url,
    /// Where each instance sends its measurements, if anywhere.
    pub monitoring: Option<Monitoring>,
}

/// A receiver of OpenTelemetry, as the two standard variables say it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monitoring {
    pub endpoint: String,
    pub headers: Option<Secret>,
}

/// A signed release package, as the control plane keeps it.
#[async_trait(?Send)]
pub trait Packages {
    async fn open(&self, release: &Release) -> Hosted<Rc<Package>>;
}

/// The directory that sends a host name to one script, with one door.
#[async_trait(?Send)]
pub trait Directory {
    async fn put(&self, hostname: &str, entry: &Entry) -> Hosted<()>;
    async fn remove(&self, hostname: &str) -> Hosted<()>;
    async fn get(&self, hostname: &str) -> Hosted<Found>;
    async fn list(&self) -> Hosted<Vec<String>>;
}

/// What the directory holds for one host name. An unreadable entry differs from everything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Missing,
    Entry(Entry),
    Unreadable,
}

/// Sends a request to one instance by the name of its Worker.
#[async_trait(?Send)]
pub trait Inside {
    async fn send(
        &self,
        script: &str,
        request: &Request,
        limits: Limits,
    ) -> Result<Answer, NoAnswer>;
}

/// What the directory holds for one host name.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub script: String,
    pub door: Door,
}

pub struct Cloudflare<'a> {
    pub account: Account,
    pub http: &'a dyn Http,
    pub inside: &'a dyn Inside,
    pub packages: &'a dyn Packages,
    pub directory: &'a dyn Directory,
    pub entropy: &'a dyn Entropy,
    pub uploads: Uploads,
}

impl fmt::Debug for Cloudflare<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Cloudflare(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CallFault {
    No {
        status: Option<u16>,
        code: Option<i64>,
    },
    Later,
    /// Too many calls; only a few places say what that means for them.
    Busy,
}

impl From<CallFault> for HostFault {
    fn from(fault: CallFault) -> Self {
        match fault {
            CallFault::No { status, code } => Self::No { status, code },
            CallFault::Later | CallFault::Busy => Self::Later,
        }
    }
}

pub(super) enum Reply<T> {
    Ok { result: Option<T> },
    NotFound,
    Conflict,
}

#[derive(Deserialize)]
struct Envelope<T> {
    success: bool,
    result: Option<T>,
    #[serde(default)]
    errors: Vec<ApiError>,
}

#[derive(Deserialize)]
struct ApiError {
    #[serde(default)]
    code: Option<i64>,
}

fn first_error_code(body: &[u8]) -> Option<i64> {
    let parsed: ErrorAnswer = serde_json::from_slice(body).ok()?;
    parsed.errors.first().and_then(|error| error.code)
}

#[derive(Deserialize)]
struct ErrorAnswer {
    #[serde(default)]
    errors: Vec<ApiError>,
}

impl Cloudflare<'_> {
    fn account_url(&self) -> Url {
        self.account
            .api
            .clone()
            .step("accounts")
            .step(&self.account.account_id)
    }

    pub(super) fn buckets_url(&self) -> Url {
        self.account_url().step("r2").step("buckets")
    }

    pub(super) fn bucket_url(&self, bucket: &str) -> Url {
        self.buckets_url().step(bucket)
    }

    pub(super) fn script_url(&self, script: &str) -> Url {
        self.account_url()
            .step("workers")
            .step("dispatch")
            .step("namespaces")
            .step(&self.account.namespace)
            .step("scripts")
            .step(script)
    }

    pub(super) fn upload_url(&self) -> Url {
        self.account_url()
            .step("workers")
            .step("assets")
            .step("upload")
            .query("base64", "true")
    }

    /// Sends one call to Cloudflare and reads its envelope. Cloudflare's own texts are never kept.
    pub(super) async fn call<T: DeserializeOwned>(
        &self,
        request: Request,
        token: &Secret,
    ) -> Result<Reply<T>, CallFault> {
        let authorization = Secret::new(format!("Bearer {}", token.reveal()));
        let request = request.header("authorization", HeaderText::Secret(authorization));
        let limits = Limits {
            deadline: CALL_DEADLINE,
            max_bytes: CALL_MAX_BYTES,
        };
        let answer = self.send_to_cloudflare(&request, limits).await?;
        let status = answer.status;
        if status == 404 {
            return Ok(Reply::NotFound);
        }
        if status == 409 {
            return Ok(Reply::Conflict);
        }
        if status == 408 || (500..=599).contains(&status) {
            return Err(CallFault::Later);
        }
        if status == 429 {
            return Err(CallFault::Busy);
        }
        if (400..500).contains(&status) {
            return Err(CallFault::No {
                status: Some(status),
                code: first_error_code(&answer.body),
            });
        }
        let envelope: Envelope<T> =
            serde_json::from_slice(&answer.body).map_err(|_| CallFault::Later)?;
        if !envelope.success {
            let code = envelope.errors.first().and_then(|error| error.code);
            return Err(CallFault::No {
                status: Some(status),
                code,
            });
        }
        if !(200..300).contains(&status) {
            return Err(CallFault::Later);
        }
        Ok(Reply::Ok {
            result: envelope.result,
        })
    }

    /// Sends one request as it is, for a port that has its own answer shapes.
    pub async fn send_oneshot(
        &self,
        request: &Request,
        limits: Limits,
    ) -> Result<Answer, NoAnswer> {
        self.send_to_cloudflare(request, limits)
            .await
            .map_err(|_| NoAnswer::ConnectionLost)
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the Cloudflare API client sends its own calls"
    )]
    async fn send_to_cloudflare(
        &self,
        request: &Request,
        limits: Limits,
    ) -> Result<Answer, CallFault> {
        self.http
            .send(request, limits)
            .await
            .map_err(|_| CallFault::Later)
    }

    fn json_request(method: Method, url: Url, value: &impl serde::Serialize) -> Hosted<Request> {
        Request::new(method, url)
            .json(value)
            .map_err(|_| HostFault::NO)
    }

    /// Sends a GraphQL question. Any error in its answer is worth another try.
    pub(super) async fn graphql(
        &self,
        query: &str,
        variables: serde_json::Value,
    ) -> Hosted<serde_json::Value> {
        let url = self.account.api.clone().step("graphql");
        let body = serde_json::json!({ "query": query, "variables": variables });
        let request = Self::json_request(Method::Post, url, &body)?;
        let authorization = Secret::new(format!("Bearer {}", self.account.token.reveal()));
        let request = request.header("authorization", HeaderText::Secret(authorization));
        let limits = Limits {
            deadline: CALL_DEADLINE,
            max_bytes: CALL_MAX_BYTES,
        };
        let answer = self.send_to_cloudflare(&request, limits).await?;
        let status = answer.status;
        if status == 408 || (500..=599).contains(&status) || status == 429 {
            return Err(HostFault::Later);
        }
        if (400..500).contains(&status) {
            return Err(HostFault::NO);
        }
        if !(200..300).contains(&status) {
            return Err(HostFault::Later);
        }
        let parsed: GraphAnswer =
            serde_json::from_slice(&answer.body).map_err(|_| HostFault::Later)?;
        if parsed
            .errors
            .as_ref()
            .is_some_and(|errors| !errors.is_empty())
        {
            return Err(HostFault::Later);
        }
        parsed.data.ok_or(HostFault::Later)
    }
}

#[derive(Deserialize)]
struct GraphAnswer {
    #[serde(default)]
    data: Option<serde_json::Value>,
    #[serde(default)]
    errors: Option<Vec<serde_json::Value>>,
}

#[async_trait(?Send)]
impl Host for Cloudflare<'_> {
    async fn ensure_bucket(&self, bucket: &str) -> Hosted<()> {
        self.put_bucket(bucket).await
    }

    async fn put_script(&self, instance: &Instance, release: &Release) -> Hosted<()> {
        self.upload_script(instance, release).await
    }

    async fn put_secret(&self, script: &str, name: &str, value: &Secret) -> Hosted<()> {
        self.upload_secret(script, name, value).await
    }

    async fn publish(&self, hostname: &str, script: &str, door: Door) -> Hosted<()> {
        let entry = Entry {
            script: script.to_owned(),
            door,
        };
        self.directory.put(hostname, &entry).await
    }

    async fn probe(&self, instance: &Instance) -> Hosted<Option<Health>> {
        self.probe_instance(instance).await
    }

    async fn back_up(&self, instance: &Instance, since: jiff::Timestamp) -> Hosted<bool> {
        self.back_up_instance(instance, since).await
    }

    async fn unpublish(&self, hostname: &str) -> Hosted<()> {
        self.directory.remove(hostname).await
    }

    async fn remove_script(&self, script: &str) -> Hosted<()> {
        self.delete_script(script).await
    }

    async fn remove_bucket(&self, bucket: &str) -> Hosted<bool> {
        self.delete_bucket(bucket).await
    }

    async fn move_door(&self, instance: &Instance, asked: MoveAsked) -> Hosted<MoveAnswer> {
        self.move_door_instance(instance, asked).await
    }
}
