//! Amazon S3, and whoever speaks its language, for the ledger of every change.
//!
//! Written from what Amazon's own libraries know of its interface (`botocore`), and not tried
//! against Amazon itself yet: docs/design/13-open-points.md. Our key there can add a file with a
//! lock, read, and mark a name as replaced. It can never remove what is in a file.

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use jiff::{SignedDuration, Timestamp};
use openmind_core::secret::Secret;
use openmind_core::signed::{digest, digest_hex};
use openmind_core::variable::is_region;
use openmind_ports::http::{Answer, Body, HeaderText, Method, Request, Url};
use openmind_ports::ledger::{Added, Ledger, Writing};
use openmind_ports::service::{FaultKind, Resend, SafeCode, Service, ServiceFault, Step, Written};

use super::signing::Signer;
use crate::client::{Outside, Profile, ServiceClient, kind_of};

const ADD: Step = Step("ledger.add");
const GET: Step = Step("ledger.get");
const LIST: Step = Step("ledger.list");
const MARK: Step = Step("ledger.mark");
const LOCK: Step = Step("ledger.lock");
/// What a body that we write begins with.
const XML: &str = "http://s3.amazonaws.com/doc/2006-03-01/";
/// A file is at most a few megabytes.
const MOST_BYTES: usize = 20_000_000;

/// The bucket of the ledger, and our key there.
#[derive(Clone, Debug)]
pub struct StorageAccount {
    key_id: Secret,
    key: Secret,
    region: String,
    /// With the name of the bucket in it.
    address: Url,
}

impl StorageAccount {
    /// `endpoint`: where another company takes the same requests, such as `https://s3.example.com`.
    /// `None` if the region or the name of the bucket can't be right, because the key is used at the
    /// address that they make.
    pub fn read(
        (key_id, key): (Secret, Secret),
        (region, bucket): (&str, &str),
        endpoint: Option<&str>,
    ) -> Option<Self> {
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        let is_name = (3..=63).contains(&bucket.len())
            && bucket.bytes().all(plain)
            && !bucket.starts_with('-')
            && !bucket.ends_with('-');
        let address = match endpoint {
            Some(endpoint) => Url::parse(endpoint)?.step(bucket),
            None if is_region(region) => {
                Url::parse(&format!("https://{bucket}.s3.{region}.amazonaws.com"))?
            }
            None => return None,
        };
        let is_plain = !region.is_empty() && region.bytes().all(plain);
        (is_name && is_plain).then(|| Self {
            key_id,
            key,
            region: region.to_owned(),
            address,
        })
    }
}

#[derive(Clone, Debug)]
pub struct AmazonS3 {
    client: ServiceClient,
    outside: Outside,
    account: StorageAccount,
}

/// Their answers are XML, and what we look for in them never has anything that XML would change.
fn inside<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(&format!("<{tag}>"))?;
    rest.split_once(&format!("</{tag}>"))
        .map(|(found, _)| found)
}

/// Such as `AccessDenied`.
fn code(answer: &Answer) -> Option<SafeCode> {
    let text = std::str::from_utf8(&answer.body).ok()?;
    SafeCode::read(inside(text, "Code")?)
}

fn kind(answer: &Answer) -> FaultKind {
    match answer.status {
        // Two at once wrote the same name. Amazon says to send it again.
        409 => FaultKind::Down,
        status => kind_of(status),
    }
}

fn fault(step: Step, kind: FaultKind) -> ServiceFault {
    ServiceFault {
        service: Service::AmazonS3,
        step,
        kind,
        status: None,
        code: None,
        retry_after: None,
    }
}

impl AmazonS3 {
    pub fn new(outside: Outside, account: StorageAccount) -> Self {
        let profile = Profile {
            try_deadline: SignedDuration::from_secs(20),
            total_deadline: SignedDuration::from_secs(45),
            max_answer_bytes: MOST_BYTES,
            read_kind: kind,
            read_code: code,
            ..Profile::of(Service::AmazonS3)
        };
        Self {
            client: ServiceClient::new(outside.clone(), profile),
            outside,
            account,
        }
    }

    fn at(&self, name: &str) -> Url {
        let steps = name.split('/');
        steps.fold(self.account.address.clone(), Url::step)
    }

    /// A change that is the same when it is made twice. `read` tells whether the answer is a yes.
    async fn changes(
        &self,
        step: Step,
        (method, url): (Method, Url),
        body: String,
        read: fn(&str) -> bool,
    ) -> Result<(), ServiceFault> {
        let plain = |text: &str| HeaderText::Plain(text.to_owned());
        let sum = STANDARD.encode(digest(body.as_bytes()));
        let mut request = Request::new(method, url)
            .header("x-amz-checksum-sha256", plain(&sum))
            .header("x-amz-sdk-checksum-algorithm", plain("SHA256"));
        request.body = Some(Body {
            content_type: "application/xml".into(),
            bytes: body.into_bytes(),
        });
        let request = self.signed(step, request)?;
        let yes = |answer: &Answer| {
            let text = std::str::from_utf8(&answer.body).ok()?;
            read(text).then_some(())
        };
        let change = (request, Resend::SameResult);
        match self.client.write_for(step, change, yes).await {
            Written::Done(()) => Ok(()),
            Written::Maybe(fault) | Written::Not(fault) => Err(fault),
        }
    }

    async fn page_of_writings(
        &self,
        start: &str,
        from: Option<&(String, Option<String>)>,
    ) -> Result<Page, ServiceFault> {
        let url = self.account.address.clone().step("");
        let url = match from {
            Some((name, _)) => url.query("key-marker", name),
            None => url,
        };
        let url = url.query("prefix", start);
        let url = match from {
            Some((_, Some(version))) => url.query("version-id-marker", version),
            _ => url,
        };
        let request = Request::new(Method::Get, url.query("versions", ""));
        let request = self.signed(LIST, request)?;
        let answer = self.client.read_answer(LIST, request).await?;
        page(&answer).ok_or_else(|| fault(LIST, FaultKind::ChangedFormat))
    }

    fn signed(&self, step: Step, request: Request) -> Result<Request, ServiceFault> {
        let body = request.body.as_ref().map(|body| body.bytes.as_slice());
        let digest = digest_hex(body.unwrap_or_default());
        let request = request.header("x-amz-content-sha256", HeaderText::Plain(digest));
        let signer = Signer {
            key_id: &self.account.key_id,
            key: &self.account.key,
            region: &self.account.region,
            service: "s3",
        };
        let ready = signer.sign(request, self.outside.clock.now());
        ready.ok_or_else(|| fault(step, FaultKind::SignIn))
    }
}

/// A page of a list of writings. Most of it can be marks, or even all.
struct Page {
    found: Vec<Writing>,
    /// The name and the version where it was cut. That name can go on in the next page.
    cut: Option<(String, Option<String>)>,
}

/// `None` if it is no list.
fn page(answer: &Answer) -> Option<Page> {
    let text = std::str::from_utf8(&answer.body).ok()?;
    if !text.contains("<ListVersionsResult") {
        return None;
    }
    let found = text.split("<Version>").skip(1);
    let found = found.map(|one| {
        // What comes after it can be a mark, which has a name and a version too.
        let (one, _) = one.split_once("</Version>")?;
        Some(Writing {
            name: inside(one, "Key")?.to_owned(),
            version: inside(one, "VersionId")?.to_owned(),
            at: inside(one, "LastModified")?.parse().ok()?,
        })
    });
    let found = found.collect::<Option<Vec<_>>>()?;
    let cut = if inside(text, "IsTruncated") == Some("true") {
        let version = inside(text, "NextVersionIdMarker").map(str::to_owned);
        Some((inside(text, "NextKeyMarker")?.to_owned(), version))
    } else {
        None
    };
    Some(Page { found, cut })
}

/// The names in one page of a list. `None` if it is no list.
fn names(answer: &Answer) -> Option<Vec<String>> {
    let text = std::str::from_utf8(&answer.body).ok()?;
    if !text.contains("<ListBucketResult") {
        return None;
    }
    let found = text.split("<Contents>").skip(1);
    found
        .map(|one| inside(one, "Key").map(str::to_owned))
        .collect()
}

#[async_trait(?Send)]
impl Ledger for AmazonS3 {
    fn place(&self) -> &str {
        self.account.address.as_str()
    }

    async fn add(
        &self,
        name: &str,
        bytes: &[u8],
        locked_until: Timestamp,
    ) -> Result<Added, ServiceFault> {
        let plain = |text: &str| HeaderText::Plain(text.to_owned());
        let sum = STANDARD.encode(digest(bytes));
        let until = locked_until.strftime("%Y-%m-%dT%H:%M:%SZ").to_string();
        let mut request = Request::new(Method::Put, self.at(name))
            .header("if-none-match", plain("*"))
            // With a lock, Amazon wants to be told what the bytes sum up to.
            .header("x-amz-checksum-sha256", plain(&sum))
            .header("x-amz-sdk-checksum-algorithm", plain("SHA256"))
            .header("x-amz-object-lock-mode", plain("COMPLIANCE"))
            .header("x-amz-object-lock-retain-until-date", plain(&until));
        request.body = Some(Body {
            content_type: "application/octet-stream".into(),
            bytes: bytes.to_vec(),
        });
        let request = self.signed(ADD, request)?;
        let added = self
            .client
            .write_for(ADD, (request, Resend::SameResult), |_| Some(()));
        match added.await {
            Written::Done(()) => Ok(Added::Now),
            Written::Maybe(fault) | Written::Not(fault) if fault.status == Some(412) => {
                let there = self.get(name).await?;
                let is_same = there.is_some_and(|there| there == bytes);
                Ok(if is_same { Added::Before } else { Added::Taken })
            }
            Written::Maybe(fault) | Written::Not(fault) => Err(fault),
        }
    }

    async fn get(&self, name: &str) -> Result<Option<Vec<u8>>, ServiceFault> {
        let request = self.signed(GET, Request::new(Method::Get, self.at(name)))?;
        match self.client.read_answer(GET, request).await {
            Ok(answer) => Ok(Some(answer.body)),
            Err(fault) if fault.kind == FaultKind::NotFound => Ok(None),
            Err(fault) => Err(fault),
        }
    }

    async fn names_after(
        &self,
        start: &str,
        after: Option<&str>,
    ) -> Result<Vec<String>, ServiceFault> {
        // In the order of the alphabet, as they are signed.
        let url = self.account.address.clone().step("");
        let url = url.query("list-type", "2").query("prefix", start);
        let url = match after {
            Some(after) => url.query("start-after", after),
            None => url,
        };
        let request = self.signed(LIST, Request::new(Method::Get, url))?;
        let answer = self.client.read_answer(LIST, request).await?;
        names(&answer).ok_or_else(|| fault(LIST, FaultKind::ChangedFormat))
    }

    async fn writings_after(
        &self,
        start: &str,
        after: Option<&str>,
    ) -> Result<Vec<Writing>, ServiceFault> {
        let mut from = after.map(|after| (after.to_owned(), None));
        let mut all = Vec::new();
        // What was replaced long ago leaves its marks, so whole pages can have no writing. An empty
        // answer has to mean the end.
        loop {
            let page = self.page_of_writings(start, from.as_ref()).await?;
            all.extend(page.found);
            let Some((name, version)) = page.cut else {
                break;
            };
            if all.iter().any(|one| one.name != name) {
                all.retain(|one| one.name != name);
                break;
            }
            let next = Some((name, version));
            if next == from {
                return Err(fault(LIST, FaultKind::ChangedFormat));
            }
            from = next;
        }
        // They list the newest of a name first.
        all.reverse();
        all.sort_by(|one, other| (&one.name, one.at).cmp(&(&other.name, other.at)));
        Ok(all)
    }

    async fn read_writing(&self, writing: &Writing) -> Result<Option<Vec<u8>>, ServiceFault> {
        let url = self.at(&writing.name).query("versionId", &writing.version);
        let request = self.signed(GET, Request::new(Method::Get, url))?;
        match self.client.read_answer(GET, request).await {
            Ok(answer) => Ok(Some(answer.body)),
            Err(fault) if fault.kind == FaultKind::NotFound => Ok(None),
            Err(fault) => Err(fault),
        }
    }

    /// Without the version of a file this only marks it. Our key may not do more.
    async fn replaced(&self, names: &[String]) -> Result<(), ServiceFault> {
        if names.is_empty() {
            return Ok(());
        }
        let objects = names.iter();
        let objects = objects.map(|name| format!("<Object><Key>{name}</Key></Object>"));
        let objects: String = objects.collect();
        let body = format!("<Delete xmlns=\"{XML}\">{objects}<Quiet>true</Quiet></Delete>");
        let url = self.account.address.clone().step("").query("delete", "");
        // It answers 200 also if some could not be marked, and then names them.
        let read = |text: &str| text.contains("<DeleteResult") && !text.contains("<Error>");
        self.changes(MARK, (Method::Post, url), body, read).await
    }

    async fn lock(&self, name: &str, until: Timestamp) -> Result<(), ServiceFault> {
        let until = until.strftime("%Y-%m-%dT%H:%M:%SZ");
        let body = format!(
            "<Retention xmlns=\"{XML}\"><Mode>COMPLIANCE</Mode>\
             <RetainUntilDate>{until}</RetainUntilDate></Retention>"
        );
        let url = self.at(name).query("retention", "");
        self.changes(LOCK, (Method::Put, url), body, |_| true).await
    }
}

mod trying;

#[cfg(test)]
mod tests;
