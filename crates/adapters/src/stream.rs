//! Cloudflare Stream, which keeps the studio's videos and plays them.
//!
//! Written from Cloudflare's API description, `cloudflare/api-schemas`, and its guides. Not tried
//! against Stream itself yet: docs/design/13-open-points.md.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use jiff::{SignedDuration, Timestamp};
use openmind_core::cloud::CloudAccess;
use openmind_core::secret::Secret;
use openmind_ports::ambient::Clock;
use openmind_ports::http::{Answer, HeaderText, Method, Request, Url};
use openmind_ports::service::{FaultKind, Resend, Service, ServiceFault, Step, Written};
use openmind_ports::videos::{
    HostedState, HostedVideo, NewUpload, UploadPlace, VideoHost, VideoHosts,
};
use serde::Deserialize;
use serde_json::json;

use crate::client::{Outside, ServiceClient};
use crate::cloudflare::{account, map, profile, request, unwritable};

const LEFT: Step = Step("stream.minutes_left");
const PLACE: Step = Step("stream.make_place");
const LIST: Step = Step("stream.list");
const LOOK: Step = Step("stream.look");
const LOCK: Step = Step("stream.lock");
const REMOVE: Step = Step("stream.remove");
const PASS: Step = Step("stream.make_pass");

/// Where files go and videos play. Nothing else is given to a page.
const HOSTS: [&str; 2] = ["cloudflarestream.com", "videodelivery.net"];
/// A pass lasts so much longer than was asked, so the next one who watches can have the same. Each
/// new one is a call, and Cloudflare allows only so many.
const SHARED_FOR: SignedDuration = SignedDuration::from_mins(30);

type Passes = Rc<RefCell<BTreeMap<String, (Secret, Timestamp)>>>;

pub struct StreamHosts {
    client: ServiceClient,
    clock: Rc<dyn Clock>,
    passes: Passes,
}

impl std::fmt::Debug for StreamHosts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StreamHosts")
    }
}

impl StreamHosts {
    pub fn new(outside: Outside) -> Self {
        Self {
            clock: Rc::clone(&outside.clock),
            client: ServiceClient::new(outside, profile(Service::CloudflareStream)),
            passes: Passes::default(),
        }
    }
}

impl VideoHosts for StreamHosts {
    fn open(&self, access: CloudAccess) -> Rc<dyn VideoHost> {
        Rc::new(Stream {
            client: self.client.clone(),
            clock: Rc::clone(&self.clock),
            passes: Rc::clone(&self.passes),
            access,
        })
    }
}

struct Stream {
    client: ServiceClient,
    clock: Rc<dyn Clock>,
    passes: Passes,
    access: CloudAccess,
}

#[derive(Deserialize)]
struct Told<T> {
    result: T,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Usage {
    total_storage_minutes: f64,
    total_storage_minutes_limit: Option<f64>,
}

#[derive(Deserialize)]
struct Pass {
    token: String,
}

#[derive(Deserialize)]
struct Video {
    uid: String,
    status: Option<Status>,
    #[serde(default, rename = "readyToStream")]
    is_ready: bool,
    /// Below zero while it is not known.
    duration: Option<f64>,
    #[serde(default, rename = "requireSignedURLs")]
    is_locked: bool,
    /// The page of its player.
    preview: Option<String>,
    #[serde(default)]
    meta: BTreeMap<String, serde_json::Value>,
    creator: Option<String>,
    created: Option<Timestamp>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    state: Option<String>,
    /// Such as `"39.000000"`.
    pct_complete: Option<serde_json::Value>,
}

/// Seconds or minutes, without what comes after the point. `None` for less than zero.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "cut to the range first"
)]
fn whole(number: f64) -> Option<u32> {
    (number >= 0.0).then(|| number.min(f64::from(u32::MAX)) as u32)
}

impl Status {
    fn percent(&self) -> u8 {
        let said = match &self.pct_complete {
            Some(serde_json::Value::String(text)) => text.parse().ok(),
            Some(value) => value.as_f64(),
            None => None,
        };
        let percent = said.and_then(whole).unwrap_or(0).min(100);
        u8::try_from(percent).unwrap_or(100)
    }
}

/// The host name of an address of Stream. `None` for any other.
fn host_of(address: &str) -> Option<&str> {
    let host = address.strip_prefix("https://")?.split('/').next()?;
    let of_theirs = HOSTS.iter().any(|end| {
        let rest = host.strip_suffix(end);
        rest.is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    });
    let is_plain = |letter: u8| letter.is_ascii_alphanumeric() || b"-.".contains(&letter);
    (of_theirs && host.bytes().all(is_plain)).then_some(host)
}

impl Video {
    fn read(self) -> HostedVideo {
        let status = self.status.as_ref();
        let state = match status.and_then(|status| status.state.as_deref()) {
            Some("error") => HostedState::Failed,
            _ if self.is_ready => HostedState::Ready,
            Some("pendingupload") => HostedState::Waiting,
            _ => HostedState::Working,
        };
        let name = self.meta.get("name").and_then(serde_json::Value::as_str);
        HostedVideo {
            percent: match state {
                HostedState::Ready => 100,
                HostedState::Waiting | HostedState::Working | HostedState::Failed => {
                    status.map_or(0, Status::percent)
                }
            },
            state,
            seconds: self.duration.and_then(whole).filter(|length| *length > 0),
            is_locked: self.is_locked,
            player: self.preview.as_deref().and_then(host_of).map(str::to_owned),
            name: name.unwrap_or_default().to_owned(),
            company: self.creator.filter(|creator| !creator.is_empty()),
            created_at: self.created.unwrap_or(Timestamp::UNIX_EPOCH),
            host_ref: self.uid,
        }
    }
}

/// What the tus protocol says about a file: names, each with its value in base64 if it has one.
fn about(upload: &NewUpload) -> String {
    let pairs = [
        ("name", upload.name.clone()),
        ("maxDurationSeconds", upload.longest.as_secs().to_string()),
        ("expiry", upload.until.to_string()),
    ];
    let mut text: Vec<_> = pairs
        .iter()
        .map(|(name, value)| format!("{name} {}", STANDARD.encode(value)))
        .collect();
    text.push("requiresignedurls".to_owned());
    text.join(",")
}

fn place(answer: &Answer) -> Option<UploadPlace> {
    let address = answer.header("location")?;
    host_of(address)?;
    Some(UploadPlace {
        host_ref: answer.header("stream-media-id")?.to_owned(),
        address: Secret::new(address.to_owned()),
    })
}

impl Stream {
    fn url(&self) -> Url {
        account(&self.access).step("stream")
    }

    fn request(&self, method: Method, url: Url) -> Request {
        request(&self.access, method, url)
    }

    fn known(&self, host_ref: &str, until: Timestamp) -> Option<Secret> {
        let now = self.clock.now();
        let mut passes = self.passes.borrow_mut();
        passes.retain(|_, (_, over)| *over > now);
        let (pass, over) = passes.get(host_ref)?;
        (*over >= until).then(|| pass.clone())
    }
}

#[async_trait(?Send)]
impl VideoHost for Stream {
    async fn minutes_left(&self) -> Result<Option<u64>, ServiceFault> {
        let request = self.request(Method::Get, self.url().step("storage-usage"));
        let usage: Told<Usage> = self.client.read(LEFT, request).await?;
        let used = whole(usage.result.total_storage_minutes.ceil()).unwrap_or(0);
        let limit = usage.result.total_storage_minutes_limit.and_then(whole);
        Ok(limit.map(|limit| limit.saturating_sub(used).into()))
    }

    async fn make_place(&self, upload: &NewUpload) -> Written<UploadPlace> {
        let plain = |text: String| HeaderText::Plain(text);
        let request = self
            .request(Method::Post, self.url().query("direct_user", "true"))
            .header("tus-resumable", plain("1.0.0".to_owned()))
            .header("upload-length", plain(upload.bytes.to_string()))
            .header("upload-creator", plain(upload.company.clone()))
            .header("upload-metadata", plain(about(upload)));
        // A place that nobody sends anything to goes away by itself.
        let change = (request, Resend::SameResult);
        self.client.write_for(PLACE, change, place).await
    }

    async fn all(&self) -> Result<Vec<HostedVideo>, ServiceFault> {
        let request = self.request(Method::Get, self.url().query("limit", "1000"));
        let videos: Told<Vec<Video>> = self.client.read(LIST, request).await?;
        Ok(videos.result.into_iter().map(Video::read).collect())
    }

    async fn look(&self, host_ref: &str) -> Result<HostedVideo, ServiceFault> {
        let request = self.request(Method::Get, self.url().step(host_ref));
        let video: Told<Video> = self.client.read(LOOK, request).await?;
        Ok(video.result.read())
    }

    async fn lock(&self, host_ref: &str) -> Written<()> {
        let change = json!({ "uid": host_ref, "requireSignedURLs": true });
        let request = self.request(Method::Post, self.url().step(host_ref));
        let Ok(request) = request.json(&change) else {
            return Written::Not(unwritable(Service::CloudflareStream, LOCK));
        };
        let written = self
            .client
            .write::<Told<Video>>(LOCK, request, Resend::SameResult);
        match written.await {
            Written::Done(now) if !now.result.is_locked => Written::Not(ServiceFault {
                kind: FaultKind::ChangedFormat,
                ..unwritable(Service::CloudflareStream, LOCK)
            }),
            written @ (Written::Done(_) | Written::Maybe(_) | Written::Not(_)) => {
                map(written, |_| ())
            }
        }
    }

    async fn remove(&self, host_ref: &str) -> Written<()> {
        let request = self.request(Method::Delete, self.url().step(host_ref));
        let change = (request, Resend::SameResult);
        match self.client.write_for(REMOVE, change, |_| Some(())).await {
            // It is gone, which is what was wanted.
            Written::Not(fault) if fault.kind == FaultKind::NotFound => Written::Done(()),
            written @ (Written::Done(()) | Written::Maybe(_) | Written::Not(_)) => written,
        }
    }

    async fn pass(&self, host_ref: &str, until: Timestamp) -> Result<Secret, ServiceFault> {
        if let Some(pass) = self.known(host_ref, until) {
            return Ok(pass);
        }
        let over = until.saturating_add(SHARED_FOR).unwrap_or(until);
        let request = self.request(Method::Post, self.url().step(host_ref).step("token"));
        let request = request
            .json(&json!({ "exp": over.as_second() }))
            .map_err(|_| unwritable(Service::CloudflareStream, PASS))?;
        let told: Told<Pass> = self.client.read(PASS, request).await?;
        // It becomes a step of an address, so it can be nothing but letters, digits, and `-_.`.
        let is_plain = |letter: u8| letter.is_ascii_alphanumeric() || b"-_.".contains(&letter);
        if told.result.token.is_empty() || !told.result.token.bytes().all(is_plain) {
            return Err(ServiceFault {
                kind: FaultKind::ChangedFormat,
                ..unwritable(Service::CloudflareStream, PASS)
            });
        }
        let pass = Secret::new(told.result.token);
        let kept = (pass.clone(), over);
        self.passes.borrow_mut().insert(host_ref.to_owned(), kept);
        Ok(pass)
    }
}

#[cfg(test)]
mod tests;
