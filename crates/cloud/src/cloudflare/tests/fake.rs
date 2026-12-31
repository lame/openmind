use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::keys::hex;
use openmind_ports::http::{Answer, Limits, Method, NoAnswer, Request};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::cloudflare::{Account, Directory, Entry, Found, Inside, Packages};
use crate::operation::Release;
use crate::package::Package;
use crate::run::{HostFault, Hosted};

mod inside;
mod multipart;
mod routes;
mod upload;

use routes::refusal;

const FAR_FUTURE_MS: i64 = 4_102_444_800_000;

#[derive(Clone)]
pub struct Recorded {
    pub request: Request,
    pub authorization: String,
}

pub struct FakeInstance {
    pub release: String,
    pub bucket: String,
    pub is_set_up: Option<bool>,
    pub is_database_ready: bool,
    pub backup_newest_good_at: Option<Timestamp>,
    pub is_running: bool,
    pub moving: Option<Value>,
    pub move_answer: Option<(u16, Value)>,
}

pub struct Script {
    pub tag: Option<String>,
    pub release: String,
    pub bindings: Vec<Value>,
    pub metadata: Value,
    pub files: BTreeMap<String, Vec<u8>>,
    pub assets: BTreeMap<String, Vec<u8>>,
}

pub struct ManifestEntry {
    pub hash: String,
    pub size: u64,
}

pub struct UploadSession {
    pub script: String,
    pub initial_jwt: String,
    pub final_jwt: String,
    pub manifest: BTreeMap<String, ManifestEntry>,
    pub uploaded: BTreeMap<String, Vec<u8>>,
}

pub struct World {
    pub account_id: String,
    pub namespace: String,
    pub token: String,
    pub api: String,
    pub buckets: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    pub scripts: BTreeMap<String, Script>,
    pub secrets: BTreeMap<String, BTreeMap<String, String>>,
    pub directory: BTreeMap<String, Entry>,
    pub packages: BTreeMap<String, Rc<Package>>,
    pub instances: BTreeMap<String, FakeInstance>,
    pub sessions: BTreeMap<String, UploadSession>,
    pub requests: Vec<Recorded>,
    pub inside_requests: Vec<Recorded>,
    pub http_calls: u32,
    pub fail_at: Option<(u32, u16)>,
    pub no_buckets: Cell<bool>,
    pub inside_fails: Cell<bool>,
    pub next_session: u32,
    pub root_secret_puts: u32,
    pub bucket_jobs: BTreeMap<String, u32>,
    pub initial_job_looks: u32,
    pub prefix_delete_jobs_made: u32,
    pub delay_put_script: Cell<bool>,
    pub pending_script: Option<String>,
    pub upload_overlapped: Cell<bool>,
    pub delayed_puts: u32,
}

#[derive(Clone)]
pub struct Fake {
    pub world: Rc<RefCell<World>>,
}

impl Fake {
    pub fn new(account: &Account) -> Self {
        let world = World {
            account_id: account.account_id.clone(),
            namespace: account.namespace.clone(),
            token: account.token.reveal().to_owned(),
            api: account.api.as_str().to_owned(),
            buckets: BTreeMap::new(),
            scripts: BTreeMap::new(),
            secrets: BTreeMap::new(),
            directory: BTreeMap::new(),
            packages: BTreeMap::new(),
            instances: BTreeMap::new(),
            sessions: BTreeMap::new(),
            requests: Vec::new(),
            inside_requests: Vec::new(),
            http_calls: 0,
            fail_at: None,
            no_buckets: Cell::new(false),
            inside_fails: Cell::new(false),
            next_session: 0,
            root_secret_puts: 0,
            bucket_jobs: BTreeMap::new(),
            initial_job_looks: 0,
            prefix_delete_jobs_made: 0,
            delay_put_script: Cell::new(false),
            pending_script: None,
            upload_overlapped: Cell::new(false),
            delayed_puts: 0,
        };
        Self {
            world: Rc::new(RefCell::new(world)),
        }
    }
}

impl World {
    pub fn add_package(&mut self, package: Package) {
        let release = package.manifest.version.as_str().to_owned();
        self.packages.insert(release, Rc::new(package));
    }

    pub fn put_object(&mut self, bucket: &str, key: &str, bytes: &[u8]) {
        let objects = self.buckets.entry(bucket.to_owned()).or_default();
        objects.insert(key.to_owned(), bytes.to_vec());
    }

    pub fn set_up(&mut self, script: &str) {
        if let Some(instance) = self.instances.get_mut(script) {
            instance.is_set_up = Some(true);
        }
    }

    pub fn upkeep_objects(&self) -> Vec<String> {
        self.buckets
            .values()
            .flat_map(|objects| objects.keys())
            .filter(|key| key.starts_with("upkeep/door/"))
            .cloned()
            .collect()
    }
}

fn auth_of(request: &Request) -> String {
    request
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
        .map(|(_, text)| text.reveal().to_owned())
        .unwrap_or_default()
}

fn bearer(auth: &str) -> Option<&str> {
    auth.strip_prefix("Bearer ")
}

fn extension_of(path: &str) -> &str {
    Path::new(path)
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or("")
}

fn asset_hash(bytes: &[u8], extension: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.update(extension.as_bytes());
    let digest = hasher.finalize();
    hex(digest.as_slice()).chars().take(32).collect()
}

struct PendingOnce(bool);

impl Future for PendingOnce {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

fn script_of(request: &Request) -> Option<&str> {
    let (path, _) = request
        .url
        .as_str()
        .split_once('?')
        .unwrap_or((request.url.as_str(), ""));
    let (_, rest) = path.split_once("/scripts/")?;
    let script = rest.split('/').next()?;
    (!script.is_empty()).then_some(script)
}

fn put_script_of(request: &Request) -> Option<&str> {
    if request.method != Method::Put {
        return None;
    }
    let (path, _) = request
        .url
        .as_str()
        .split_once('?')
        .unwrap_or((request.url.as_str(), ""));
    let (_, rest) = path.split_once("/scripts/")?;
    (!rest.is_empty() && !rest.contains('/')).then_some(rest)
}

fn is_hash(text: &str) -> bool {
    text.len() == 32
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[async_trait(?Send)]
impl Packages for Fake {
    async fn open(&self, release: &Release) -> Hosted<Rc<Package>> {
        self.world
            .borrow()
            .packages
            .get(release.as_str())
            .cloned()
            .ok_or(HostFault::NO)
    }
}

#[async_trait(?Send)]
impl Directory for Fake {
    async fn put(&self, hostname: &str, entry: &Entry) -> Hosted<()> {
        self.world
            .borrow_mut()
            .directory
            .insert(hostname.to_owned(), entry.clone());
        Ok(())
    }

    async fn remove(&self, hostname: &str) -> Hosted<()> {
        self.world.borrow_mut().directory.remove(hostname);
        Ok(())
    }

    async fn get(&self, hostname: &str) -> Hosted<Found> {
        Ok(self
            .world
            .borrow()
            .directory
            .get(hostname)
            .cloned()
            .map_or(Found::Missing, Found::Entry))
    }

    async fn list(&self) -> Hosted<Vec<String>> {
        Ok(self.world.borrow().directory.keys().cloned().collect())
    }
}

#[async_trait(?Send)]
impl openmind_ports::http::Http for Fake {
    async fn send(&self, request: &Request, _limits: Limits) -> Result<Answer, NoAnswer> {
        let current = script_of(request).map(str::to_owned);
        let put_script = put_script_of(request).map(str::to_owned);
        let should_wait = {
            let mut world = self.world.borrow_mut();
            let authorization = auth_of(request);
            world.requests.push(Recorded {
                request: request.clone(),
                authorization,
            });
            if let Some(pending) = &world.pending_script
                && current.as_deref() != Some(pending.as_str())
            {
                world.upload_overlapped.set(true);
            }
            let number = world.http_calls;
            world.http_calls = number.saturating_add(1);
            if let Some((at, status)) = world.fail_at
                && at == number
            {
                world.fail_at = None;
                return Ok(refusal(status, "made-up failure"));
            }
            let wait = world.delay_put_script.get() && put_script.is_some();
            if wait {
                world.pending_script = put_script;
                world.delayed_puts = world.delayed_puts.saturating_add(1);
            }
            wait
        };
        if should_wait {
            PendingOnce(false).await;
        }
        let mut world = self.world.borrow_mut();
        let answer = routes::route(&mut world, request);
        if should_wait {
            world.pending_script = None;
        }
        Ok(answer)
    }
}

#[async_trait(?Send)]
impl Inside for Fake {
    async fn send(
        &self,
        script: &str,
        request: &Request,
        _limits: Limits,
    ) -> Result<Answer, NoAnswer> {
        let mut world = self.world.borrow_mut();
        world.inside_requests.push(Recorded {
            request: request.clone(),
            authorization: auth_of(request),
        });
        if world.inside_fails.get() {
            return Err(NoAnswer::ConnectionLost);
        }
        Ok(inside::answer_inside(&mut world, script, request))
    }
}
