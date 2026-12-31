//! What each `Asked` does to the book and the platform.

use jiff::Timestamp;
use openmind_cloud::book::{
    Book, BookFault, InstanceRow, NewAccount, NewInstance, NewOperation, OperationRow, Refusal,
};
use openmind_cloud::cloudflare::{Cloudflare, Directory, Entry, Uploads};
use openmind_cloud::operation::{Kind, Release, State};
use openmind_cloud::package::Package;
use openmind_cloud::run::{Door, Health, Host};
use openmind_core::secret::Secret;
use openmind_platform::ambient::{IDS, WorkerClock, WorkerEntropy};
use openmind_platform::database::DurableDatabase;
use openmind_platform::http::WorkerHttp;
use openmind_ports::ambient::{Clock, IdSource};
use serde::Serialize;
use worker::{Response, Result};

use crate::asked::{AddAccount, AddInstance, Asked};
use crate::code;
use crate::ports::{DispatchInside, KvDirectory, ReleasePackages};
use crate::reply;
use crate::room::ControlRoom;
use crate::settings::Settings;
use crate::{DIRECTORY, DISPATCH, RELEASES};

pub(crate) struct Call<'a> {
    pub(crate) book: &'a Book<DurableDatabase>,
    pub(crate) settings: &'a Settings,
    pub(crate) operator: &'a str,
}

pub(crate) struct Outcome {
    pub(crate) response: Response,
    pub(crate) wakes: bool,
}

impl Outcome {
    pub(crate) fn quiet(response: Response) -> Self {
        Self {
            response,
            wakes: false,
        }
    }

    pub(crate) fn woken(response: Response) -> Self {
        Self {
            response,
            wakes: true,
        }
    }
}

#[derive(Serialize)]
struct OperationStarted {
    operation_id: String,
}

#[derive(Serialize)]
struct DoorPublished {
    is_published: bool,
}

#[derive(Serialize)]
struct CodeGiven {
    code: String,
    address: String,
}

#[derive(Serialize)]
struct InstanceDetail {
    #[serde(flatten)]
    instance: InstanceRow,
    operations: Vec<OperationRow>,
}

impl ControlRoom {
    pub(crate) async fn answer(
        &self,
        call: &Call<'_>,
        asked: Asked,
        body: &[u8],
    ) -> Result<Outcome> {
        match asked {
            Asked::Accounts => list_accounts(call),
            Asked::AddAccount(new) => add_account(call, &new),
            Asked::Instances => list_instances(call),
            Asked::Instance(id) => instance(call, &id),
            Asked::AddInstance(new) => add_instance(call, &new),
            Asked::Upgrade { id, release } => begin(call, &id, Kind::Upgrade { to: release }),
            Asked::RollBack { id, release } => begin(call, &id, Kind::RollBack { to: release }),
            Asked::Suspend { id } => begin(call, &id, Kind::Suspend),
            Asked::Resume { id } => begin(call, &id, Kind::Resume),
            Asked::Delete { id, name } => delete(call, &id, &name),
            Asked::Door { id, door } => self.set_door(call, &id, door).await,
            Asked::SetUpCode { id } => self.set_up_code(call, &id).await,
            Asked::TryAgain { id } => try_again(call, &id),
            Asked::LetGo { id } => let_go(call, &id),
            Asked::Releases => list_releases(call),
            Asked::PutRelease => self.write_release(call, body).await,
            Asked::Offer { release } => change_release(call, &release, true),
            Asked::Withdraw { release } => change_release(call, &release, false),
            Asked::Audit { at_most } => audit(call, at_most),
            Asked::More(more) => crate::extra::answer_more(call, more),
        }
    }

    async fn set_door(&self, call: &Call<'_>, id: &str, door: Door) -> Result<Outcome> {
        if let Err(fault) = call.book.set_door(id, door, call.operator, now()) {
            return book_trouble(fault);
        }
        let row = match call.book.instance(id) {
            Ok(Some(row)) => row,
            Ok(None) => return reply::not_found().map(Outcome::quiet),
            Err(fault) => return book_trouble(fault),
        };
        let hostname = format!("{}.{}", row.name, call.settings.domain);
        let entry = Entry {
            script: row.name,
            door,
        };
        let Ok(kv) = self.env().kv(DIRECTORY) else {
            return reply::unavailable().map(Outcome::quiet);
        };
        let directory = KvDirectory::new(kv);
        let is_published = directory.put(&hostname, &entry).await.is_ok();
        if !is_published {
            worker::console_error!("{hostname}: the directory was not written");
        }
        reply::json(200, &DoorPublished { is_published }).map(Outcome::quiet)
    }

    async fn set_up_code(&self, call: &Call<'_>, id: &str) -> Result<Outcome> {
        let row = match call.book.instance(id) {
            Ok(Some(row)) => row,
            Ok(None) => return reply::not_found().map(Outcome::quiet),
            Err(fault) => return book_trouble(fault),
        };
        let operations = match call.book.operations(id) {
            Ok(operations) => operations,
            Err(fault) => return book_trouble(fault),
        };
        if has_busy_operation(&operations) {
            return reply::refusal("busy").map(Outcome::quiet);
        }
        let Ok(bucket) = self.env().bucket(RELEASES) else {
            return reply::unavailable().map(Outcome::quiet);
        };
        let Ok(kv) = self.env().kv(DIRECTORY) else {
            return reply::unavailable().map(Outcome::quiet);
        };
        let packages = ReleasePackages::new(bucket, call.settings.release_keys.clone());
        let directory = KvDirectory::new(kv);
        let inside = DispatchInside {
            env: self.env(),
            binding: DISPATCH,
        };
        let host = bound_host(call.settings, &packages, &directory, &inside);
        let instance = instance_of(&row, &call.settings.domain);
        let Ok(Some(health)) = host.probe(&instance).await else {
            return reply::unavailable().map(Outcome::quiet);
        };
        match health.is_set_up {
            Some(false) => {}
            Some(true) => return reply::refusal("already_set_up").map(Outcome::quiet),
            None => return reply::unavailable().map(Outcome::quiet),
        }
        let has_copy = match has_root_key_copy(call, id, &health) {
            Ok(has_copy) => has_copy,
            Err(fault) => return book_trouble(fault),
        };
        if !has_copy {
            return reply::refusal("no_sealed_key").map(Outcome::quiet);
        }
        give_set_up_code(call, id, &host, &row.name, &instance.hostname).await
    }

    async fn write_release(&self, call: &Call<'_>, body: &[u8]) -> Result<Outcome> {
        let package = match Package::open(body, &call.settings.release_keys) {
            Ok(package) => package,
            Err(broken) => {
                return reply::reason(400, broken.to_string()).map(Outcome::quiet);
            }
        };
        let info = package.info();
        drop(package);
        let release = info.release.clone();
        let existing = match call.book.release_row(&release) {
            Ok(existing) => existing,
            Err(fault) => return book_trouble(fault),
        };
        let sha = info.archive_sha256.clone();
        if existing
            .as_ref()
            .is_some_and(|row| row.archive_sha256 != sha)
        {
            let word = Refusal::ReleaseDiffers.as_str();
            return reply::refusal(word).map(Outcome::quiet);
        }
        let Ok(bucket) = self.env().bucket(RELEASES) else {
            return reply::unavailable().map(Outcome::quiet);
        };
        let key = format!("packages/{}.tar.gz", release.as_str());
        if bucket.put(key, body.to_vec()).execute().await.is_err() {
            return reply::unavailable().map(Outcome::quiet);
        }
        if let Err(fault) = call.book.add_release(&info, call.operator, now()) {
            return book_trouble(fault);
        }
        let row = match call.book.release_row(&release) {
            Ok(Some(row)) => row,
            Ok(None) => return reply::unavailable().map(Outcome::quiet),
            Err(fault) => return book_trouble(fault),
        };
        reply::json(200, &row).map(Outcome::quiet)
    }
}

fn has_root_key_copy(call: &Call<'_>, id: &str, health: &Health) -> Result<bool, BookFault> {
    let root_key = if health.has_root_key {
        health.root_key.as_deref()
    } else {
        None
    };
    let Some(root_key) = root_key else {
        return Ok(false);
    };
    call.book.has_sealed_key(id, root_key, now())
}

async fn give_set_up_code(
    call: &Call<'_>,
    id: &str,
    host: &Cloudflare<'_>,
    script: &str,
    hostname: &str,
) -> Result<Outcome> {
    let value = code::make(&WorkerEntropy);
    let secret = Secret::new(value.clone());
    let is_put = host.put_secret(script, "SETUP_CODE", &secret).await.is_ok();
    if !is_put {
        return reply::unavailable().map(Outcome::quiet);
    }
    let action = "instance.set_up_code";
    if let Err(fault) = call.book.record(call.operator, action, Some(id), now()) {
        return book_trouble(fault);
    }
    let address = format!("https://{hostname}/set-up");
    reply::json(
        200,
        &CodeGiven {
            code: value,
            address,
        },
    )
    .map(Outcome::quiet)
}

fn has_busy_operation(operations: &[OperationRow]) -> bool {
    operations
        .iter()
        .any(|row| matches!(row.operation.state, State::Running | State::NeedsPerson))
}

pub(crate) fn now() -> Timestamp {
    WorkerClock.now()
}

pub(crate) fn book_trouble(fault: BookFault) -> Result<Outcome> {
    trouble(fault).map(Outcome::quiet)
}

pub(crate) fn trouble(fault: BookFault) -> Result<Response> {
    match fault {
        BookFault::Refused(refusal) => reply::refusal(refusal.as_str()),
        BookFault::NotThere => reply::not_found(),
        BookFault::Database(fault) => {
            worker::console_error!("control database: {fault}");
            reply::unavailable()
        }
    }
}

pub(crate) fn bound_host<'a>(
    settings: &'a Settings,
    packages: &'a ReleasePackages,
    directory: &'a KvDirectory,
    inside: &'a DispatchInside<'a>,
) -> Cloudflare<'a> {
    Cloudflare {
        account: openmind_cloud::cloudflare::Account {
            account_id: settings.account_id.clone(),
            namespace: settings.namespace.clone(),
            token: settings.token.clone(),
            api: settings.cloudflare_api.clone(),
        },
        http: &WorkerHttp,
        inside,
        packages,
        directory,
        entropy: &WorkerEntropy,
        uploads: Uploads::default(),
    }
}

fn instance_of(row: &InstanceRow, domain: &str) -> openmind_cloud::run::Instance {
    openmind_cloud::run::Instance {
        script: row.name.clone(),
        bucket: format!("instance-{}", row.name),
        hostname: format!("{}.{}", row.name, domain),
        release: row.release.clone(),
        door: row.door,
        number: row.number,
    }
}

fn list_accounts(call: &Call<'_>) -> Result<Outcome> {
    let today = openmind_cloud::month::today_utc(now());
    match call.book.accounts_on(today) {
        Ok(rows) => reply::json(200, &rows).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn add_account(call: &Call<'_>, new: &AddAccount) -> Result<Outcome> {
    let account_id = IDS.next("acc");
    let row = NewAccount {
        account_id: account_id.clone(),
        company_name: new.company_name.clone(),
        owner_email: new.owner_email.clone(),
        is_ours: new.is_ours,
    };
    if let Err(fault) = call.book.add_account(&row, call.operator, now()) {
        return book_trouble(fault);
    }
    let found = match call.book.accounts() {
        Ok(rows) => rows,
        Err(fault) => return book_trouble(fault),
    };
    match found.into_iter().find(|row| row.account_id == account_id) {
        Some(row) => reply::json(200, &row).map(Outcome::quiet),
        None => reply::unavailable().map(Outcome::quiet),
    }
}

fn list_instances(call: &Call<'_>) -> Result<Outcome> {
    match call.book.instances() {
        Ok(rows) => reply::json(200, &rows).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn instance(call: &Call<'_>, id: &str) -> Result<Outcome> {
    instance_detail(call.book, id).map(Outcome::quiet)
}

fn add_instance(call: &Call<'_>, new: &AddInstance) -> Result<Outcome> {
    let row = NewInstance {
        account_id: new.account_id.clone(),
        name: new.name.clone(),
        ring: new.ring,
        release: new.release.clone(),
    };
    let id = match call.book.make_instance(&IDS, &row, call.operator, now()) {
        Ok(id) => id,
        Err(fault) => return book_trouble(fault),
    };
    instance_detail(call.book, &id).map(Outcome::woken)
}

fn instance_detail(book: &Book<DurableDatabase>, id: &str) -> Result<Response> {
    let row = match book.instance(id) {
        Ok(Some(row)) => row,
        Ok(None) => return reply::not_found(),
        Err(fault) => return trouble(fault),
    };
    let operations = match book.operations(id) {
        Ok(operations) => operations,
        Err(fault) => return trouble(fault),
    };
    reply::json(
        200,
        &InstanceDetail {
            instance: row,
            operations,
        },
    )
}

fn begin(call: &Call<'_>, id: &str, kind: Kind) -> Result<Outcome> {
    let new = NewOperation {
        instance_id: id.to_owned(),
        kind,
    };
    let operation_id = match call.book.begin(&IDS, &new, call.operator, now()) {
        Ok(operation_id) => operation_id,
        Err(fault) => return book_trouble(fault),
    };
    reply::json(200, &OperationStarted { operation_id }).map(Outcome::woken)
}

fn delete(call: &Call<'_>, id: &str, name: &str) -> Result<Outcome> {
    let row = match call.book.instance(id) {
        Ok(Some(row)) => row,
        Ok(None) => return reply::not_found().map(Outcome::quiet),
        Err(fault) => return book_trouble(fault),
    };
    if row.name != name {
        return reply::refusal("name_differs").map(Outcome::quiet);
    }
    begin(call, id, Kind::Delete)
}

fn try_again(call: &Call<'_>, id: &str) -> Result<Outcome> {
    match call.book.try_again(id, call.operator, now()) {
        Ok(()) => reply::empty().map(Outcome::woken),
        Err(fault) => book_trouble(fault),
    }
}

fn let_go(call: &Call<'_>, id: &str) -> Result<Outcome> {
    match call.book.let_go(id, call.operator, now()) {
        Ok(()) => reply::empty().map(Outcome::woken),
        Err(fault) => book_trouble(fault),
    }
}

fn list_releases(call: &Call<'_>) -> Result<Outcome> {
    match call.book.releases() {
        Ok(rows) => reply::json(200, &rows).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn change_release(call: &Call<'_>, release: &Release, is_offered: bool) -> Result<Outcome> {
    let changed = if is_offered {
        call.book.offer(release, call.operator, now())
    } else {
        call.book.withdraw(release, call.operator, now())
    };
    if let Err(fault) = changed {
        return book_trouble(fault);
    }
    match call.book.release_row(release) {
        Ok(Some(row)) => reply::json(200, &row).map(Outcome::quiet),
        Ok(None) => reply::not_found().map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn audit(call: &Call<'_>, at_most: u32) -> Result<Outcome> {
    match call.book.audit(at_most) {
        Ok(rows) => reply::json(200, &rows).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}
