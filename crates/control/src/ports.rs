//! The ports of the control plane over the bindings of its Worker.

use std::rc::Rc;

use async_trait::async_trait;
use futures_util::lock::Mutex;
use openmind_cloud::cloudflare::{Directory, Entry, Found, Inside, Packages};
use openmind_cloud::operation::Release;
use openmind_cloud::package::{Package, TrustedKey};
use openmind_cloud::run::{HostFault, Hosted};
use openmind_platform::dispatch;
use openmind_platform::http::BoundHttp;
use openmind_ports::http::{Answer, Limits, NoAnswer, Request};
use worker::{Bucket, Env, KvStore};

#[derive(Debug)]
pub(crate) struct ReleasePackages {
    bucket: Bucket,
    keys: Vec<TrustedKey>,
    kept: Mutex<Option<(Release, Rc<Package>)>>,
}

impl ReleasePackages {
    pub(crate) fn new(bucket: Bucket, keys: Vec<TrustedKey>) -> Self {
        Self {
            bucket,
            keys,
            kept: Mutex::new(None),
        }
    }
}

#[async_trait(?Send)]
impl Packages for ReleasePackages {
    async fn open(&self, release: &Release) -> Hosted<Rc<Package>> {
        let mut kept = self.kept.lock().await;
        if let Some((current, package)) = kept.as_ref()
            && current == release
        {
            return Ok(Rc::clone(package));
        }
        // Drop the one kept before another is read, so only one stands in memory.
        *kept = None;
        let key = format!("packages/{}.tar.gz", release.as_str());
        let object = self
            .bucket
            .get(key)
            .execute()
            .await
            .map_err(|_| HostFault::Later)?
            .ok_or(HostFault::NO)?;
        let body = object.body().ok_or(HostFault::NO)?;
        let bytes = body.bytes().await.map_err(|_| HostFault::Later)?;
        let package = Rc::new(Package::open(&bytes, &self.keys).map_err(|_| HostFault::NO)?);
        *kept = Some((release.clone(), Rc::clone(&package)));
        Ok(package)
    }
}

#[derive(Debug)]
pub(crate) struct KvDirectory {
    kv: KvStore,
}

impl KvDirectory {
    pub(crate) fn new(kv: KvStore) -> Self {
        Self { kv }
    }
}

#[async_trait(?Send)]
impl Directory for KvDirectory {
    async fn put(&self, hostname: &str, entry: &Entry) -> Hosted<()> {
        let text = serde_json::to_string(entry).map_err(|_| HostFault::NO)?;
        self.kv
            .put(hostname, text)
            .map_err(|_| HostFault::Later)?
            .execute()
            .await
            .map_err(|_| HostFault::Later)
    }

    async fn remove(&self, hostname: &str) -> Hosted<()> {
        self.kv.delete(hostname).await.map_err(|_| HostFault::Later)
    }

    async fn get(&self, hostname: &str) -> Hosted<Found> {
        let found = self
            .kv
            .get(hostname)
            .text()
            .await
            .map_err(|_| HostFault::Later)?;
        match found {
            None => Ok(Found::Missing),
            Some(text) => Ok(serde_json::from_str(&text).map_or(Found::Unreadable, Found::Entry)),
        }
    }

    async fn list(&self) -> Hosted<Vec<String>> {
        let mut names = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut list = self.kv.list();
            if let Some(cursor) = &cursor {
                list = list.cursor(cursor.clone());
            }
            let page = list.execute().await.map_err(|_| HostFault::Later)?;
            names.extend(page.keys.into_iter().map(|key| key.name));
            if page.list_complete {
                return Ok(names);
            }
            let next = page.cursor.ok_or(HostFault::Later)?;
            if cursor.as_deref() == Some(next.as_str()) {
                return Err(HostFault::Later);
            }
            cursor = Some(next);
        }
    }
}

#[derive(Debug)]
pub(crate) struct DispatchInside<'a> {
    pub(crate) env: &'a Env,
    pub(crate) binding: &'static str,
}

#[async_trait(?Send)]
impl Inside for DispatchInside<'_> {
    async fn send(
        &self,
        script: &str,
        request: &Request,
        limits: Limits,
    ) -> Result<Answer, NoAnswer> {
        let fetcher = dispatch::named(self.env, self.binding, script)
            .await
            .map_err(|_| NoAnswer::ConnectionLost)?;
        BoundHttp(fetcher).ask(request, limits).await
    }
}
