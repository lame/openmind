//! [`Archive`] in an R2 bucket.

use async_trait::async_trait;
use openmind_ports::backups::Archive;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use worker::{Bucket, Error};

/// `None`: the instance has no bucket, so it makes no backups.
pub struct BucketArchive {
    pub bucket: Option<Bucket>,
}

impl std::fmt::Debug for BucketArchive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BucketArchive(..)")
    }
}

fn fault(step: Step, kind: FaultKind) -> ServiceFault {
    ServiceFault {
        service: Service::Archive,
        step,
        kind,
        status: None,
        code: None,
        retry_after: None,
    }
}

/// What the bucket says may hold the name of an object, so only the step is kept.
fn down(step: Step) -> impl Fn(Error) -> ServiceFault {
    move |_| fault(step, FaultKind::Down)
}

impl BucketArchive {
    fn bucket(&self, step: Step) -> Result<&Bucket, ServiceFault> {
        let missing = || fault(step, FaultKind::SignIn);
        self.bucket.as_ref().ok_or_else(missing)
    }
}

const PUT: Step = Step("archive.put");
const GET: Step = Step("archive.get");
const LIST: Step = Step("archive.list");
const REMOVE: Step = Step("archive.remove");

#[async_trait(?Send)]
impl Archive for BucketArchive {
    async fn put(&self, name: &str, bytes: Vec<u8>) -> Result<(), ServiceFault> {
        let put = self.bucket(PUT)?.put(name, bytes).execute();
        put.await.map(drop).map_err(down(PUT))
    }

    async fn get(&self, name: &str) -> Result<Option<Vec<u8>>, ServiceFault> {
        let found = self.bucket(GET)?.get(name).execute().await;
        let found = found.map_err(down(GET))?;
        match found.as_ref().and_then(worker::Object::body) {
            Some(body) => body.bytes().await.map(Some).map_err(down(GET)),
            None => Ok(None),
        }
    }

    async fn names(&self, start: &str) -> Result<Vec<String>, ServiceFault> {
        let bucket = self.bucket(LIST)?;
        let mut names = Vec::new();
        let mut cursor = None;
        loop {
            let page = bucket.list().prefix(start);
            let page = match cursor {
                Some(cursor) => page.cursor(cursor),
                None => page,
            };
            let found = page.execute().await.map_err(down(LIST))?;
            names.extend(found.objects().iter().map(worker::Object::key));
            cursor = found.cursor().filter(|_| found.truncated());
            if cursor.is_none() {
                return Ok(names);
            }
        }
    }

    async fn remove_all(&self, start: &str) -> Result<(), ServiceFault> {
        let bucket = self.bucket(REMOVE)?;
        loop {
            let found = bucket.list().prefix(start).execute().await;
            let found = found.map_err(down(REMOVE))?;
            let names: Vec<_> = found.objects().iter().map(worker::Object::key).collect();
            if names.is_empty() {
                return Ok(());
            }
            let removed = bucket.delete_multiple(names).await;
            removed.map_err(down(REMOVE))?;
        }
    }
}
