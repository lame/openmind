//! Mailchimp: signing in to the account of a studio, or a key of it, and its list of people.
//!
//! Written from the descriptions in Mailchimp's own library for Node,
//! `@mailchimp/mailchimp_marketing` 3.0.80, and what others write of its sign-in. Not tried against
//! Mailchimp itself yet: docs/design/13-open-points.md.

use async_trait::async_trait;
use jiff::{SignedDuration, Timestamp};
use md5::{Digest, Md5};
use openmind_core::keys::hex;
use openmind_core::linked::{MemberState, Registration};
use openmind_core::secret::Secret;
use openmind_ports::http::{HeaderText, Method, Request, Url};
use openmind_ports::linked::{
    AccessKey, AppCode, AppKeys, AppSignIn, Audience, Granted, Member, MemberPage, MemberQuery,
    OurAudience, OutsideAccount, Renewed, Said, Seated,
};
use openmind_ports::service::{FaultKind, Resend, Service, ServiceFault, Step, Written};
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};

use crate::client::{Outside, Profile, ServiceClient};

#[cfg(test)]
mod tests;

const TOKEN: &str = "https://login.mailchimp.com/oauth2/token";
const METADATA: &str = "https://login.mailchimp.com/oauth2/metadata";

const EXCHANGE: Step = Step("mailchimp.exchange_code");
const WHERE: Step = Step("mailchimp.read_data_center");
const WHO: Step = Step("mailchimp.read_account");
const FIND: Step = Step("mailchimp.find_audience");
const READ: Step = Step("mailchimp.read_members");
const LOOK: Step = Step("mailchimp.find_member");
const PUT: Step = Step("mailchimp.put_member");
const STOP: Step = Step("mailchimp.stop_member");
const REMOVE: Step = Step("mailchimp.remove_member");
const ERASE: Step = Step("mailchimp.erase_member");

/// How many members come in one answer. Mailchimp gives up to 1000.
const PAGE: u32 = 500;
const PAGE_OVERLAP: u32 = 50;

#[derive(Clone, Debug)]
pub struct Mailchimp(ServiceClient);

#[derive(Deserialize)]
struct Token {
    access_token: String,
}

#[derive(Deserialize)]
struct Metadata {
    dc: String,
}

#[derive(Deserialize)]
struct Account {
    account_id: String,
    #[serde(default)]
    account_name: String,
}

#[derive(Deserialize)]
struct Lists {
    lists: Vec<List>,
}

#[derive(Deserialize)]
struct List {
    id: String,
}

#[derive(Deserialize)]
struct Members {
    members: Vec<Listed>,
}

#[derive(Deserialize)]
struct Listed {
    email_address: String,
    #[serde(default)]
    last_changed: String,
    /// Empty for someone whom nobody asked, such as after an import.
    #[serde(default)]
    timestamp_opt: String,
}

/// What a change of one member answers.
#[derive(Default, Deserialize)]
struct Changed {
    #[serde(default)]
    status: String,
    #[serde(default)]
    last_changed: String,
}

#[derive(Serialize)]
struct Sent<'a> {
    email_address: &'a str,
    /// Only for someone who is new there, so nobody comes back unasked.
    status_if_new: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'static str>,
    language: &'a str,
    merge_fields: Names<'a>,
}

#[derive(Serialize)]
struct Names<'a> {
    #[serde(rename = "FNAME")]
    given: &'a str,
    #[serde(rename = "LNAME")]
    family: &'a str,
}

#[derive(Serialize)]
struct Stopped {
    status: &'static str,
}

/// Each account lives in one data center, such as `us19`, which is part of its address. It comes
/// from outside, so it must look like one: else our requests could be sent anywhere.
fn is_data_center(text: &str) -> bool {
    let letters = text.trim_end_matches(|last: char| last.is_ascii_digit());
    let digits = text.len().saturating_sub(letters.len());
    (2..=3).contains(&letters.len())
        && letters.bytes().all(|byte| byte.is_ascii_lowercase())
        && (1..=3).contains(&digits)
}

fn fault(step: Step, kind: FaultKind) -> ServiceFault {
    ServiceFault {
        service: Service::Mailchimp,
        step,
        kind,
        status: None,
        code: None,
        retry_after: None,
    }
}

/// We keep the data center in front of the key, so one text is enough to open the account.
fn kept(data_center: &str, key: &str) -> Secret {
    Secret::new(format!("{data_center} {key}"))
}

/// An address in the account that this key opens, and the header with the key.
fn door(access: &Secret, step: Step) -> Result<(Url, HeaderText), ServiceFault> {
    let parts = access.reveal().split_once(' ');
    let parts = parts.filter(|(data_center, _)| is_data_center(data_center));
    let (data_center, key) = parts.ok_or_else(|| fault(step, FaultKind::SignIn))?;
    let base = Url::parse(&format!("https://{data_center}.api.mailchimp.com/3.0"));
    let base = base.ok_or_else(|| fault(step, FaultKind::SignIn))?;
    let key = Secret::new(format!("Bearer {key}"));
    Ok((base, HeaderText::Secret(key)))
}

fn request(
    (method, step): (Method, Step),
    access: &Secret,
    to: &dyn Fn(Url) -> Url,
) -> Result<Request, ServiceFault> {
    let (base, key) = door(access, step)?;
    Ok(Request::new(method, to(base)).header("authorization", key))
}

fn members(list: &str, base: Url) -> Url {
    base.step("lists").step(list).step("members")
}

/// Mailchimp's own name for a member: the MD5 of the address in small letters. So no address of a
/// client stands in the address of a request, which ends up in the logs along the way. It protects
/// nothing.
fn md5(address: &str) -> String {
    let digest: [u8; 16] = Md5::digest(address.to_lowercase()).into();
    hex(&digest)
}

fn member(list: OurAudience<'_>, address: &str, base: Url) -> Url {
    members(list.id, base).step(&md5(address))
}

impl Mailchimp {
    pub fn new(outside: Outside) -> Self {
        let profile = Profile {
            // So that a turn with a write that has just begun ends in the time the runner has.
            try_deadline: SignedDuration::from_secs(8),
            total_deadline: SignedDuration::from_secs(12),
            tries: 2,
            ..Profile::of(Service::Mailchimp)
        };
        Self(ServiceClient::new(outside, profile))
    }

    /// The same id for an account whichever way it was opened.
    async fn granted(&self, access: Secret) -> Result<Granted, ServiceFault> {
        let to = |base: Url| base.query("fields", "account_id,account_name");
        let account: Account = self
            .0
            .read(WHO, request((Method::Get, WHO), &access, &to)?)
            .await?;
        if account.account_id.is_empty() {
            return Err(fault(WHO, FaultKind::ChangedFormat));
        }
        Ok(Granted {
            account: OutsideAccount {
                id: account.account_id,
                name: account.account_name,
            },
            keys: Renewed {
                access: AccessKey {
                    key: access,
                    until: None,
                },
                lasting: None,
            },
            rights: Vec::new(),
        })
    }

    async fn change<T: DeserializeOwned>(
        &self,
        step: Step,
        request: Result<Request, ServiceFault>,
    ) -> Written<T> {
        match request {
            Ok(request) => self.0.write(step, request, Resend::SameResult).await,
            Err(fault) => Written::Not(fault),
        }
    }
}

#[async_trait(?Send)]
impl AppSignIn for Mailchimp {
    async fn exchange(&self, code: &AppCode) -> Result<Granted, ServiceFault> {
        let sent = Request::new(Method::Post, Url::fixed(TOKEN)).form(&[
            ("grant_type", "authorization_code"),
            ("client_id", &code.registration.id),
            ("client_secret", code.registration.secret.reveal()),
            ("redirect_uri", &code.return_address),
            ("code", code.code.reveal()),
        ]);
        let token = match self.0.write::<Token>(EXCHANGE, sent, Resend::Never).await {
            Written::Done(token) => token.access_token,
            // Mailchimp says 400 for a code that is wrong or too old. A new visit mends it.
            Written::Maybe(fault) | Written::Not(fault) if fault.status == Some(400) => {
                let kind = FaultKind::SignIn;
                return Err(ServiceFault { kind, ..fault });
            }
            Written::Maybe(fault) | Written::Not(fault) => return Err(fault),
        };
        let key = HeaderText::Secret(Secret::new(format!("OAuth {token}")));
        let ask = Request::new(Method::Get, Url::fixed(METADATA)).header("authorization", key);
        let metadata: Metadata = self.0.read(WHERE, ask).await?;
        if !is_data_center(&metadata.dc) {
            return Err(fault(WHERE, FaultKind::ChangedFormat));
        }
        self.granted(kept(&metadata.dc, &token)).await
    }

    /// Its keys do not end by themselves, so a refused one was ended by a person.
    async fn renew(&self, _: &Registration, _: &Secret) -> Result<Renewed, ServiceFault> {
        Err(fault(EXCHANGE, FaultKind::SignIn))
    }

    /// Mailchimp has no way to do this from outside. The person can do it there, and the page says
    /// so.
    async fn give_back(&self, _: &Secret) -> Written<()> {
        Written::Done(())
    }
}

#[async_trait(?Send)]
impl AppKeys for Mailchimp {
    async fn read(&self, key: &Secret) -> Result<Granted, ServiceFault> {
        let key = key.reveal().trim();
        // A key ends with its data center, such as `0123abc-us19`.
        let parts = key.rsplit_once('-');
        let (_, data_center) = parts.ok_or_else(|| fault(WHO, FaultKind::SignIn))?;
        self.granted(kept(data_center, key)).await
    }
}

/// When someone came or left.
fn said(listed: &Listed, state: MemberState) -> Said {
    let at = match state {
        MemberState::On => &listed.timestamp_opt,
        MemberState::Left => &listed.last_changed,
    };
    Said {
        address: listed.email_address.to_lowercase(),
        at: at.parse().ok(),
    }
}

fn asked(query: MemberQuery, url: Url) -> Url {
    let (status, since) = match query.state {
        MemberState::On => ("subscribed", "since_last_changed"),
        MemberState::Left => ("unsubscribed", "unsubscribed_since"),
    };
    let fields = "members.email_address,members.last_changed,members.timestamp_opt";
    let url = url
        .query("status", status)
        .query("fields", fields)
        // Who drops out while we read moves those behind them forward, so the pages overlap, and what
        // changes meanwhile comes last.
        .query("sort_field", "last_changed")
        .query("sort_dir", "ASC")
        .query("count", &PAGE.to_string())
        .query("offset", &query.from.to_string());
    match query.since {
        // Its own examples have whole seconds.
        Some(at) => url.query(since, &at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()),
        None => url,
    }
}

fn seated(now: &Changed) -> Seated {
    match now.status.as_str() {
        "subscribed" => Seated::On,
        // Our own write changed the time that stands there.
        "unsubscribed" => Seated::Left(None),
        "archived" => Seated::PutAway,
        // Such as `cleaned`, for an address that emails came back from.
        _ => Seated::NotReached,
    }
}

/// Who is not there need not be taken out.
fn fine<T: Default>(written: Written<T>) -> Written<T> {
    match written {
        Written::Done(done) => Written::Done(done),
        Written::Maybe(fault) | Written::Not(fault) if fault.kind == FaultKind::NotFound => {
            Written::Done(T::default())
        }
        Written::Maybe(fault) => Written::Maybe(fault),
        Written::Not(fault) => Written::Not(fault),
    }
}

#[async_trait(?Send)]
impl Audience for Mailchimp {
    async fn first(&self, access: &Secret) -> Result<Option<String>, ServiceFault> {
        let to = |base: Url| {
            base.step("lists")
                .query("fields", "lists.id")
                .query("count", "1")
                .query("sort_field", "date_created")
                .query("sort_dir", "ASC")
        };
        let ask = request((Method::Get, FIND), access, &to)?;
        let lists: Lists = self.0.read(FIND, ask).await?;
        Ok(lists.lists.into_iter().next().map(|list| list.id))
    }

    async fn read(
        &self,
        list: OurAudience<'_>,
        query: MemberQuery,
    ) -> Result<MemberPage, ServiceFault> {
        let to = |base: Url| asked(query, members(list.id, base));
        let ask = request((Method::Get, READ), list.access, &to)?;
        let read: Members = self.0.read(READ, ask).await?;
        let is_full = u32::try_from(read.members.len()).is_ok_and(|len| len >= PAGE);
        let members = read.members.into_iter();
        Ok(MemberPage {
            members: members.map(|one| said(&one, query.state)).collect(),
            next: is_full.then(|| query.from.saturating_add(PAGE - PAGE_OVERLAP)),
        })
    }

    async fn find(
        &self,
        list: OurAudience<'_>,
        address: &str,
    ) -> Result<Option<Seated>, ServiceFault> {
        let to = |base: Url| member(list, address, base).query("fields", "status,last_changed");
        let ask = request((Method::Get, LOOK), list.access, &to)?;
        match self.0.read::<Changed>(LOOK, ask).await {
            Ok(found) => Ok(Some(match seated(&found) {
                Seated::Left(_) => Seated::Left(found.last_changed.parse().ok()),
                other @ (Seated::On | Seated::PutAway | Seated::NotReached | Seated::ListGone) => {
                    other
                }
            })),
            Err(fault) if fault.kind == FaultKind::NotFound => Ok(None),
            Err(fault) => Err(fault),
        }
    }

    async fn put(&self, list: OurAudience<'_>, one: &Member) -> Written<Seated> {
        let sent = Sent {
            email_address: &one.address,
            status_if_new: "subscribed",
            status: one.is_back.then_some("subscribed"),
            language: &one.language,
            merge_fields: Names {
                given: &one.given_name,
                family: &one.family_name,
            },
        };
        // A field that the studio made necessary for its own forms must not keep people out.
        let to =
            |base: Url| member(list, &one.address, base).query("skip_merge_validation", "true");
        let request = request((Method::Put, PUT), list.access, &to);
        let request = request.and_then(|request| {
            let request = request.json(&sent);
            request.map_err(|_| fault(PUT, FaultKind::ChangedFormat))
        });
        match self.change::<Changed>(PUT, request).await {
            Written::Done(now) => Written::Done(seated(&now)),
            Written::Maybe(fault) | Written::Not(fault) if fault.kind == FaultKind::NotFound => {
                Written::Done(Seated::ListGone)
            }
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }

    async fn stop(&self, list: OurAudience<'_>, address: &str) -> Written<Option<Timestamp>> {
        let to = |base: Url| member(list, address, base);
        let request = request((Method::Patch, STOP), list.access, &to).and_then(|request| {
            let request = request.json(&Stopped {
                status: "unsubscribed",
            });
            request.map_err(|_| fault(STOP, FaultKind::ChangedFormat))
        });
        match fine(self.change::<Changed>(STOP, request).await) {
            Written::Done(now) => Written::Done(now.last_changed.parse().ok()),
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }

    async fn remove(&self, list: OurAudience<'_>, address: &str) -> Written<()> {
        let to = |base: Url| member(list, address, base);
        let request = request((Method::Delete, REMOVE), list.access, &to);
        match fine(self.change::<Option<IgnoredAny>>(REMOVE, request).await) {
            Written::Done(_) => Written::Done(()),
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }

    async fn erase(&self, list: OurAudience<'_>, address: &str) -> Written<()> {
        let to = |base: Url| {
            member(list, address, base)
                .step("actions")
                .step("delete-permanent")
        };
        let request = request((Method::Post, ERASE), list.access, &to);
        match fine(self.change::<Option<IgnoredAny>>(ERASE, request).await) {
            Written::Done(_) => Written::Done(()),
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }
}
