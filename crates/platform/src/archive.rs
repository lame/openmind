//! [`Archive`] in an R2 bucket.

use async_trait::async_trait;
use futures_util::StreamExt;
use futures_util::future::{Either, select};
use openmind_ports::backups::{Archive, BucketEntry, BucketObject, BucketObjects, BucketPage};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use std::pin::Pin;
use std::time::Duration;
use worker::{Bucket, Delay, Error};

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

/// For one object of at most a few megabytes. Without an end, a restore would wait for good, and keep
/// the next one out.
const LONGEST: Duration = Duration::from_mins(2);

async fn in_time<T>(
    step: Step,
    work: impl Future<Output = Result<T, Error>>,
) -> Result<T, ServiceFault> {
    match select(Box::pin(work), Delay::from(LONGEST)).await {
        Either::Left((done, _)) => done.map_err(down(step)),
        Either::Right(((), _)) => Err(fault(step, FaultKind::Down)),
    }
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
const DELETE: Step = Step("archive.delete");
const PAGE: Step = Step("archive.page");
const OBJECT: Step = Step("archive.object");

#[async_trait(?Send)]
impl Archive for BucketArchive {
    async fn put(&self, name: &str, bytes: Vec<u8>) -> Result<(), ServiceFault> {
        let put = self.bucket(PUT)?.put(name, bytes).execute();
        in_time(PUT, put).await.map(drop)
    }

    async fn get(&self, name: &str) -> Result<Option<Vec<u8>>, ServiceFault> {
        let bucket = self.bucket(GET)?;
        let got = async {
            let found = bucket.get(name).execute().await?;
            match found.as_ref().and_then(worker::Object::body) {
                Some(body) => body.bytes().await.map(Some),
                None => Ok(None),
            }
        };
        in_time(GET, got).await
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
            let found = in_time(LIST, page.execute()).await?;
            names.extend(found.objects().iter().map(worker::Object::key));
            cursor = found.cursor().filter(|_| found.truncated());
            if cursor.is_none() {
                return Ok(names);
            }
        }
    }

    async fn remove(&self, name: &str) -> Result<(), ServiceFault> {
        let bucket = self.bucket(DELETE)?;
        in_time(DELETE, bucket.delete(name)).await
    }

    async fn remove_all(&self, start: &str) -> Result<(), ServiceFault> {
        let bucket = self.bucket(REMOVE)?;
        loop {
            let found = in_time(REMOVE, bucket.list().prefix(start).execute()).await?;
            let names: Vec<_> = found.objects().iter().map(worker::Object::key).collect();
            if names.is_empty() {
                return Ok(());
            }
            in_time(REMOVE, bucket.delete_multiple(names)).await?;
        }
    }
}

#[async_trait(?Send)]
impl BucketObjects for BucketArchive {
    async fn page(&self, cursor: Option<&str>, at_most: u32) -> Result<BucketPage, ServiceFault> {
        let bucket = self.bucket(PAGE)?;
        let mut list = bucket.list().limit(at_most);
        if let Some(cursor) = cursor {
            list = list.cursor(cursor);
        }
        let found = list.execute().await.map_err(down(PAGE))?;
        let items = found
            .objects()
            .into_iter()
            .map(|object| BucketEntry {
                etag: object.etag(),
                size_bytes: object.size(),
                name: object.key(),
            })
            .collect();
        let cursor = found.cursor().filter(|_| found.truncated());
        Ok(BucketPage { items, cursor })
    }

    async fn object(&self, name: &str) -> Result<Option<BucketObject>, ServiceFault> {
        let bucket = self.bucket(OBJECT)?;
        let found = bucket.get(name).execute().await.map_err(down(OBJECT))?;
        let Some(object) = found else {
            return Ok(None);
        };
        let (etag, size_bytes) = (object.etag(), object.size());
        let body = object
            .body()
            .ok_or_else(|| fault(OBJECT, FaultKind::ChangedFormat))?;
        let stream = body.stream().map_err(down(OBJECT))?;
        let bytes = stream.map(|chunk| chunk.map_err(down(OBJECT)));
        Ok(Some(BucketObject {
            etag,
            size_bytes,
            bytes: Pin::from(Box::new(bytes)),
        }))
    }
}
