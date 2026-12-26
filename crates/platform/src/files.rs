//! [`Files`] in a bucket of Cloudflare R2.

use async_trait::async_trait;
use openmind_ports::files::{FilePart, Files};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};
use worker::Bucket;

/// Without a bucket nothing can be kept, and everything else still works.
pub struct BucketFiles(pub Option<Bucket>);

impl std::fmt::Debug for BucketFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BucketFiles(..)")
    }
}

fn fault(step: &'static str, kind: FaultKind) -> ServiceFault {
    ServiceFault {
        service: Service::Files,
        step: Step(step),
        kind,
        status: None,
        code: None,
        retry_after: None,
    }
}

impl BucketFiles {
    fn bucket(&self, step: &'static str) -> Result<&Bucket, ServiceFault> {
        // A person has to add the bucket.
        self.0
            .as_ref()
            .ok_or_else(|| fault(step, FaultKind::SignIn))
    }
}

fn name(part: &FilePart) -> String {
    format!("{}/{}", part.file, part.number)
}

const PUT: &str = "files.put";
const GET: &str = "files.get";
const DELETE: &str = "files.delete";

#[async_trait(?Send)]
impl Files for BucketFiles {
    async fn put(&self, part: &FilePart, bytes: Vec<u8>) -> Written<()> {
        let bucket = match self.bucket(PUT) {
            Ok(bucket) => bucket,
            Err(fault) => return Written::Not(fault),
        };
        match bucket.put(name(part), bytes).execute().await {
            Ok(_) => Written::Done(()),
            Err(_) => Written::Maybe(fault(PUT, FaultKind::Down)),
        }
    }

    async fn get(&self, part: &FilePart) -> Result<Option<Vec<u8>>, ServiceFault> {
        let down = |_| fault(GET, FaultKind::Down);
        let found = self.bucket(GET)?.get(name(part)).execute().await;
        let Some(object) = found.map_err(down)? else {
            return Ok(None);
        };
        match object.body() {
            Some(body) => body.bytes().await.map(Some).map_err(down),
            None => Err(fault(GET, FaultKind::ChangedFormat)),
        }
    }

    async fn delete(&self, part: &FilePart) -> Written<()> {
        let bucket = match self.bucket(DELETE) {
            Ok(bucket) => bucket,
            Err(fault) => return Written::Not(fault),
        };
        match bucket.delete(name(part)).await {
            Ok(()) => Written::Done(()),
            Err(_) => Written::Maybe(fault(DELETE, FaultKind::Down)),
        }
    }
}
