//! Buckets, secrets and scripts: making them and removing them again.

use openmind_core::secret::Secret;
use openmind_ports::http::{Method, Request};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{CallFault, Cloudflare, Reply};
use crate::run::{HostFault, Hosted};

#[derive(Serialize)]
struct Named<'a> {
    name: &'a str,
}

#[derive(Serialize)]
struct SecretBody<'a> {
    name: &'a str,
    text: &'a str,
    #[serde(rename = "type")]
    kind: &'static str,
}

#[derive(Serialize)]
struct PrefixDelete {
    #[serde(rename = "jobType")]
    job_type: &'static str,
    prefix: &'static str,
}

#[derive(Deserialize)]
struct BucketJob {
    status: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum JobsAnswer {
    Wrapped {
        #[serde(default)]
        jobs: Vec<BucketJob>,
    },
    Plain(Vec<BucketJob>),
}

fn has_active_job(result: Option<JobsAnswer>) -> bool {
    let Some(JobsAnswer::Wrapped { jobs } | JobsAnswer::Plain(jobs)) = result else {
        return false;
    };
    jobs.iter()
        .any(|job| job.status == "ENQUEUED" || job.status == "RUNNING")
}

impl Cloudflare<'_> {
    pub(super) async fn put_bucket(&self, bucket: &str) -> Hosted<()> {
        let request =
            Self::json_request(Method::Post, self.buckets_url(), &Named { name: bucket })?;
        match self.call::<Value>(request, &self.account.token).await? {
            Reply::Ok { .. } => Ok(()),
            Reply::Conflict => self.find_bucket(bucket).await,
            Reply::NotFound => Err(HostFault::NO),
        }
    }

    async fn find_bucket(&self, bucket: &str) -> Hosted<()> {
        let request = Request::new(Method::Get, self.bucket_url(bucket));
        match self.call::<Value>(request, &self.account.token).await? {
            Reply::Ok { .. } => Ok(()),
            Reply::NotFound | Reply::Conflict => Err(HostFault::NO),
        }
    }

    pub(super) async fn upload_secret(
        &self,
        script: &str,
        name: &str,
        value: &Secret,
    ) -> Hosted<()> {
        let body = SecretBody {
            name,
            text: value.reveal(),
            kind: "secret_text",
        };
        let url = self.script_url(script).step("secrets");
        let request = Self::json_request(Method::Put, url, &body)?;
        match self.call::<Value>(request, &self.account.token).await? {
            Reply::Ok { .. } => Ok(()),
            Reply::NotFound | Reply::Conflict => Err(HostFault::NO),
        }
    }

    pub(super) async fn delete_script(&self, script: &str) -> Hosted<()> {
        let url = self.script_url(script).query("force", "true");
        let request = Request::new(Method::Delete, url);
        match self.call::<Value>(request, &self.account.token).await? {
            Reply::Ok { .. } | Reply::NotFound => Ok(()),
            Reply::Conflict => Err(HostFault::NO),
        }
    }

    pub(super) async fn delete_bucket(&self, bucket: &str) -> Hosted<bool> {
        let request = Request::new(Method::Delete, self.bucket_url(bucket));
        match self.call::<Value>(request, &self.account.token).await? {
            Reply::Ok { .. } | Reply::NotFound => Ok(true),
            Reply::Conflict => self.clear_bucket(bucket).await,
        }
    }

    async fn clear_bucket(&self, bucket: &str) -> Hosted<bool> {
        let jobs_url = self
            .bucket_url(bucket)
            .step("jobs")
            .query("jobType", "prefixDelete");
        let request = Request::new(Method::Get, jobs_url);
        match self
            .call::<JobsAnswer>(request, &self.account.token)
            .await?
        {
            Reply::Ok { result, .. } => {
                if has_active_job(result) {
                    return Ok(false);
                }
            }
            Reply::NotFound | Reply::Conflict => return Err(HostFault::NO),
        }
        let body = PrefixDelete {
            job_type: "prefixDelete",
            prefix: "",
        };
        let url = self.bucket_url(bucket).step("jobs");
        let request = Self::json_request(Method::Post, url, &body)?;
        match self.call::<Value>(request, &self.account.token).await {
            Ok(Reply::Ok { .. }) | Err(CallFault::Busy) => Ok(false),
            Ok(Reply::NotFound | Reply::Conflict) => Err(HostFault::NO),
            Err(other) => Err(other.into()),
        }
    }
}
