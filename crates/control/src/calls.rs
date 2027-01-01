//! What each `Asked` does to the book and the platform.

use jiff::Timestamp;
use openmind_cloud::book::{
    Book, BookFault, InstanceRow, NewAccount, NewInstance, NewOperation, OperationRow, Refusal,
};
use openmind_cloud::cloudflare::{Cloudflare, Directory, Entry, Uploads};
use openmind_cloud::move_in::{self, TicketAsk, TicketPorts};
use openmind_cloud::operation::{Kind, Release, State, Step};
use openmind_cloud::package::Package;
use openmind_cloud::run::{
    Door, Health, Host, HostFault, MoveAnswer, MoveAsked, Moving, MovingSureness,
};
use openmind_core::secret::Secret;
use openmind_platform::ambient::{IDS, WorkerClock, WorkerEntropy};
use openmind_platform::database::DurableDatabase;
use openmind_platform::http::WorkerHttp;
use openmind_ports::ambient::{Clock, IdSource};
use serde::Serialize;
use worker::{Response, Result};

use crate::asked::{AddAccount, AddInstance, Asked};
use crate::code;
use crate::ports::{DispatchInside, HostOldSides, KvDirectory, ReleasePackages};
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
struct MoveStateAnswer {
    state: &'static str,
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
            Asked::Ticket { id, ticket } => self.ticket(call, &id, ticket).await,
            Asked::Rehearse { id, email_from } => self.rehearse(call, &id, email_from).await,
            Asked::Go { id, email_code } => self.go(call, &id, email_code).await,
            Asked::CallOff { id } => self.call_off(call, &id).await,
            Asked::Move { id } => self.move_standing(call, &id).await,
            other @ (Asked::Accounts
            | Asked::AddAccount(_)
            | Asked::Instances
            | Asked::Instance(_)
            | Asked::AddInstance(_)
            | Asked::Upgrade { .. }
            | Asked::RollBack { .. }
            | Asked::Suspend { .. }
            | Asked::Resume { .. }
            | Asked::Delete { .. }
            | Asked::Door { .. }
            | Asked::SetUpCode { .. }
            | Asked::TryAgain { .. }
            | Asked::LetGo { .. }
            | Asked::Releases
            | Asked::PutRelease
            | Asked::Offer { .. }
            | Asked::Withdraw { .. }
            | Asked::Audit { .. }
            | Asked::More(_)) => self.answer_other(call, other, body).await,
        }
    }

    async fn answer_other(&self, call: &Call<'_>, asked: Asked, body: &[u8]) -> Result<Outcome> {
        match asked {
            Asked::Accounts => list_accounts(call),
            Asked::AddAccount(new) => add_account(call, &new),
            Asked::Instances => list_instances(call),
            Asked::Instance(id) => instance(call, &id),
            Asked::AddInstance(new) => add_instance(call, &new),
            Asked::Upgrade { id, release } => {
                self.begin(
                    call,
                    &id,
                    Kind::Upgrade { to: release },
                    MovingSureness::Normal,
                )
                .await
            }
            Asked::RollBack { id, release } => {
                self.begin(
                    call,
                    &id,
                    Kind::RollBack { to: release },
                    MovingSureness::Normal,
                )
                .await
            }
            Asked::Suspend { id } => {
                self.begin(call, &id, Kind::Suspend, MovingSureness::Normal)
                    .await
            }
            Asked::Resume { id } => {
                self.begin(call, &id, Kind::Resume, MovingSureness::Normal)
                    .await
            }
            Asked::Delete { id, name, is_sure } => self.delete(call, &id, &name, is_sure).await,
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
            Asked::Ticket { .. }
            | Asked::Rehearse { .. }
            | Asked::Go { .. }
            | Asked::CallOff { .. }
            | Asked::Move { .. } => reply::unavailable().map(Outcome::quiet),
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
        if let Some(word) = set_up_refusal(&operations) {
            return reply::refusal(word).map(Outcome::quiet);
        }
        let Some(links) = self.links(call.settings) else {
            return reply::unavailable().map(Outcome::quiet);
        };
        let host = links.host(call.settings);
        let instance = instance_of(&row, &call.settings.domain);
        let Ok(Some(health)) = host.probe(&instance).await else {
            return reply::unavailable().map(Outcome::quiet);
        };
        if let Some(word) = set_up_health_refusal(&health) {
            return reply::refusal(word).map(Outcome::quiet);
        }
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

/// What a call to an instance needs, kept while it lasts.
struct Links<'a> {
    packages: ReleasePackages,
    directory: KvDirectory,
    inside: DispatchInside<'a>,
}

impl Links<'_> {
    fn host<'a>(&'a self, settings: &'a Settings) -> Cloudflare<'a> {
        bound_host(settings, &self.packages, &self.directory, &self.inside)
    }
}

impl ControlRoom {
    fn links(&self, settings: &Settings) -> Option<Links<'_>> {
        let bucket = self.env().bucket(RELEASES).ok()?;
        let kv = self.env().kv(DIRECTORY).ok()?;
        Some(Links {
            packages: ReleasePackages::new(bucket, settings.release_keys.clone()),
            directory: KvDirectory::new(kv),
            inside: DispatchInside {
                env: self.env(),
                binding: DISPATCH,
            },
        })
    }
}

struct MoveRequest<'c, 'a> {
    id: &'c str,
    call: &'c Call<'a>,
    instance: &'c openmind_cloud::run::Instance,
    waiting: openmind_cloud::book::WaitingOperation,
    target: Step,
    action: &'c str,
}

impl ControlRoom {
    async fn ticket(
        &self,
        call: &Call<'_>,
        id: &str,
        ticket: openmind_core::secret::Secret,
    ) -> Result<Outcome> {
        let row = match call.book.instance(id) {
            Ok(Some(row)) => row,
            Ok(None) => return reply::not_found().map(Outcome::quiet),
            Err(fault) => return book_trouble(fault),
        };
        let instance = instance_of(&row, &call.settings.domain);
        let Some(links) = self.links(call.settings) else {
            return reply::unavailable().map(Outcome::quiet);
        };
        let host = links.host(call.settings);
        let old_sides = HostOldSides { host: &host };
        let ports = TicketPorts {
            host: &host,
            old_sides: &old_sides,
            book: call.book,
            entropy: &WorkerEntropy,
            sealing: &call.settings.sealing_key,
        };
        let ask = TicketAsk {
            instance: &instance,
            instance_id: id,
            ticket: &ticket,
            now: now(),
        };
        match move_in::give_ticket(ports, &ask).await {
            move_in::FlowOutcome::Begun => {
                if let Err(fault) = record_move(call, "instance.move_ticket", id) {
                    return book_trouble(fault);
                }
                let body = MoveStateAnswer { state: "begun" };
                reply::json(200, &body).map(Outcome::woken)
            }
            move_in::FlowOutcome::KeyOnItsWay => {
                if let Err(fault) = record_move(call, "instance.move_ticket", id) {
                    return book_trouble(fault);
                }
                let body = MoveStateAnswer {
                    state: "key_on_its_way",
                };
                reply::json(202, &body).map(Outcome::quiet)
            }
            move_in::FlowOutcome::Refused(refusal) => {
                reply::refusal(refusal.as_str()).map(Outcome::quiet)
            }
            move_in::FlowOutcome::Unavailable => reply::unavailable().map(Outcome::quiet),
        }
    }

    async fn rehearse(
        &self,
        call: &Call<'_>,
        id: &str,
        email_from: Option<String>,
    ) -> Result<Outcome> {
        let row = match call.book.instance(id) {
            Ok(Some(row)) => row,
            Ok(None) => return reply::not_found().map(Outcome::quiet),
            Err(fault) => return book_trouble(fault),
        };
        let waiting = match call.book.waiting_at(id, Step::WaitForWord) {
            Ok(Some(waiting)) => waiting,
            Ok(None) => return reply::refusal("not_waiting").map(Outcome::quiet),
            Err(fault) => return book_trouble(fault),
        };
        let instance = instance_of(&row, &call.settings.domain);
        let Some(links) = self.links(call.settings) else {
            return reply::unavailable().map(Outcome::quiet);
        };
        let host = links.host(call.settings);
        let answer = host
            .move_door(&instance, MoveAsked::Rehearse { email_from })
            .await;
        let request = MoveRequest {
            id,
            call,
            instance: &instance,
            waiting,
            target: Step::Rehearse,
            action: "instance.move_rehearse",
        };
        self.finish_move(&host, request, answer).await
    }

    async fn go(&self, call: &Call<'_>, id: &str, email_code: Option<String>) -> Result<Outcome> {
        let row = match call.book.instance(id) {
            Ok(Some(row)) => row,
            Ok(None) => return reply::not_found().map(Outcome::quiet),
            Err(fault) => return book_trouble(fault),
        };
        let waiting = match call.book.waiting_at(id, Step::WaitForWord) {
            Ok(Some(waiting)) => waiting,
            Ok(None) => return reply::refusal("not_waiting").map(Outcome::quiet),
            Err(fault) => return book_trouble(fault),
        };
        let instance = instance_of(&row, &call.settings.domain);
        let Some(links) = self.links(call.settings) else {
            return reply::unavailable().map(Outcome::quiet);
        };
        let host = links.host(call.settings);
        let answer = host
            .move_door(&instance, MoveAsked::Go { email_code })
            .await;
        let request = MoveRequest {
            id,
            call,
            instance: &instance,
            waiting,
            target: Step::MoveOver,
            action: "instance.move_go",
        };
        self.finish_move(&host, request, answer).await
    }

    async fn call_off(&self, call: &Call<'_>, id: &str) -> Result<Outcome> {
        let row = match call.book.instance(id) {
            Ok(Some(row)) => row,
            Ok(None) => return reply::not_found().map(Outcome::quiet),
            Err(fault) => return book_trouble(fault),
        };
        let operation = match call.book.move_operation_at(id) {
            Ok(Some(operation)) => operation,
            Ok(None) => return reply::refusal("not_waiting").map(Outcome::quiet),
            Err(fault) => return book_trouble(fault),
        };
        let instance = instance_of(&row, &call.settings.domain);
        let Some(links) = self.links(call.settings) else {
            return reply::unavailable().map(Outcome::quiet);
        };
        let host = links.host(call.settings);
        match host.move_door(&instance, MoveAsked::CallOff).await {
            Ok(MoveAnswer::Stands(standing)) => {
                let step = if operation.step == Step::WaitForWord {
                    Step::MoveOver
                } else {
                    operation.step
                };
                if call
                    .book
                    .resume_after_call_off(&operation.operation_id, operation.revision, step, now())
                    .is_err()
                {
                    return reply::unavailable().map(Outcome::quiet);
                }
                if let Err(fault) = record_move(call, "instance.move_call_off", id) {
                    return book_trouble(fault);
                }
                reply::json(200, standing.as_ref()).map(Outcome::woken)
            }
            Ok(MoveAnswer::NotThere) => {
                reply::refusal(Refusal::NotThere.as_str()).map(Outcome::quiet)
            }
            Ok(MoveAnswer::Refused { code, reason }) => {
                let refusal = Refusal::from_instance_answer(&code, &reason);
                reply::refusal(refusal.as_str()).map(Outcome::quiet)
            }
            Err(_) => reply::unavailable().map(Outcome::quiet),
        }
    }

    async fn move_standing(&self, call: &Call<'_>, id: &str) -> Result<Outcome> {
        let row = match call.book.instance(id) {
            Ok(Some(row)) => row,
            Ok(None) => return reply::not_found().map(Outcome::quiet),
            Err(fault) => return book_trouble(fault),
        };
        let instance = instance_of(&row, &call.settings.domain);
        let Some(links) = self.links(call.settings) else {
            return reply::unavailable().map(Outcome::quiet);
        };
        let host = links.host(call.settings);
        match host.move_door(&instance, MoveAsked::Standing).await {
            Ok(MoveAnswer::Stands(standing)) => {
                reply::json(200, standing.as_ref()).map(Outcome::quiet)
            }
            Ok(MoveAnswer::NotThere) => reply::not_found().map(Outcome::quiet),
            Ok(MoveAnswer::Refused { code, reason }) => {
                let refusal = Refusal::from_instance_answer(&code, &reason);
                reply::refusal(refusal.as_str()).map(Outcome::quiet)
            }
            Err(_) => reply::unavailable().map(Outcome::quiet),
        }
    }

    async fn finish_move(
        &self,
        host: &Cloudflare<'_>,
        request: MoveRequest<'_, '_>,
        answer: Result<MoveAnswer, HostFault>,
    ) -> Result<Outcome> {
        match answer {
            Ok(MoveAnswer::Stands(standing)) => {
                let waiting = &request.waiting;
                if request
                    .call
                    .book
                    .move_on(
                        &waiting.operation_id,
                        waiting.revision,
                        request.target,
                        now(),
                    )
                    .is_err()
                {
                    return reply::unavailable().map(Outcome::quiet);
                }
                if let Err(fault) = record_move(request.call, request.action, request.id) {
                    return book_trouble(fault);
                }
                reply::json(200, standing.as_ref()).map(Outcome::woken)
            }
            // It may be over already, when the answer to the word was lost.
            Ok(MoveAnswer::NotThere) => match self.try_recover_over(host, request).await? {
                Some(outcome) => Ok(outcome),
                None => reply::refusal(Refusal::NotThere.as_str()).map(Outcome::quiet),
            },
            Ok(MoveAnswer::Refused { code, reason }) => {
                let refusal = Refusal::from_instance_answer(&code, &reason);
                if code != "over" && reason != "over" {
                    return reply::refusal(refusal.as_str()).map(Outcome::quiet);
                }
                if let Some(outcome) = self.try_recover_over(host, request).await? {
                    return Ok(outcome);
                }
                reply::refusal(refusal.as_str()).map(Outcome::quiet)
            }
            Err(_) => reply::unavailable().map(Outcome::quiet),
        }
    }

    async fn try_recover_over(
        &self,
        host: &Cloudflare<'_>,
        request: MoveRequest<'_, '_>,
    ) -> Result<Option<Outcome>> {
        let answer = host.move_door(request.instance, MoveAsked::Standing).await;
        let mut step = None;
        let mut standing = None;
        match answer {
            Ok(MoveAnswer::Stands(found)) => match found.state.as_str() {
                "rehearsing" => {
                    step = Some(Step::Rehearse);
                    standing = Some(found);
                }
                "going" | "copying" | "arrived" => {
                    step = Some(Step::MoveOver);
                    standing = Some(found);
                }
                _ => {}
            },
            Ok(MoveAnswer::NotThere) => {
                let health = host.probe(request.instance).await.unwrap_or(None);
                if health.is_some_and(|health| health.is_set_up == Some(true)) {
                    step = Some(Step::MoveOver);
                }
            }
            Ok(MoveAnswer::Refused { .. }) | Err(_) => {}
        }
        let Some(step) = step else {
            return Ok(None);
        };
        let waiting = &request.waiting;
        if request
            .call
            .book
            .move_on(&waiting.operation_id, waiting.revision, step, now())
            .is_err()
        {
            return reply::unavailable().map(Outcome::quiet).map(Some);
        }
        if let Err(fault) = record_move(request.call, request.action, request.id) {
            return book_trouble(fault).map(Some);
        }
        let outcome = match standing {
            Some(standing) => reply::json(200, standing.as_ref()).map(Outcome::woken)?,
            None => reply::empty().map(Outcome::woken)?,
        };
        Ok(Some(outcome))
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
    operations.iter().any(|row| {
        matches!(
            row.operation.state,
            State::Running | State::NeedsPerson | State::Waiting
        )
    })
}

fn set_up_refusal(operations: &[OperationRow]) -> Option<&'static str> {
    if has_move_in_not_done(operations) {
        Some("moving")
    } else if has_busy_operation(operations) {
        Some("busy")
    } else {
        None
    }
}

fn record_move(call: &Call<'_>, action: &str, subject: &str) -> Result<(), BookFault> {
    call.book
        .record(call.operator, action, Some(subject), now())
}

fn set_up_health_refusal(health: &Health) -> Option<&'static str> {
    if health.moving.is_some() {
        Some("moving")
    } else {
        None
    }
}

fn has_move_in_not_done(operations: &[OperationRow]) -> bool {
    operations.iter().any(|row| {
        matches!(&row.operation.kind, Kind::MoveIn) && row.operation.state != State::Done
    })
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
            monitoring: settings.monitoring.clone(),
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
    let made = if new.moves_in {
        call.book.make_move_in(&IDS, &row, call.operator, now())
    } else {
        call.book.make_instance(&IDS, &row, call.operator, now())
    };
    let id = match made {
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

struct BeginFacts<'a> {
    row: &'a InstanceRow,
    probe: Option<&'a Health>,
    moving: Option<&'a Moving>,
    ticket_used: bool,
    sureness: MovingSureness,
}

impl ControlRoom {
    async fn begin(
        &self,
        call: &Call<'_>,
        id: &str,
        kind: Kind,
        sureness: MovingSureness,
    ) -> Result<Outcome> {
        if matches!(
            &kind,
            Kind::Upgrade { .. } | Kind::RollBack { .. } | Kind::Delete
        ) {
            let row = match call.book.instance(id) {
                Ok(Some(row)) => row,
                Ok(None) => return reply::not_found().map(Outcome::quiet),
                Err(fault) => return book_trouble(fault),
            };
            let Ok(probe) = self.probe_row(call, &row).await else {
                return reply::unavailable().map(Outcome::quiet);
            };
            let recorded = if probe.is_none() {
                match call.book.health_of(id) {
                    Ok(found) => found,
                    Err(fault) => return book_trouble(fault),
                }
            } else {
                None
            };
            let moving = probe
                .as_ref()
                .and_then(|health| health.moving.as_ref())
                .cloned()
                .or_else(|| recorded.and_then(|row| row.moving));
            let ticket_used = match &kind {
                Kind::Delete => match call.book.move_in_ticket_used(id) {
                    Ok(used) => used,
                    Err(fault) => return book_trouble(fault),
                },
                Kind::Upgrade { .. }
                | Kind::RollBack { .. }
                | Kind::Suspend
                | Kind::Resume
                | Kind::Create
                | Kind::MoveIn => false,
            };
            let facts = BeginFacts {
                row: &row,
                probe: probe.as_ref(),
                moving: moving.as_ref(),
                ticket_used,
                sureness,
            };
            if let Some(refusal) = begin_move_refusal(&kind, &facts) {
                return reply::refusal(refusal.as_str()).map(Outcome::quiet);
            }
        }
        let new = NewOperation {
            instance_id: id.to_owned(),
            kind,
            sureness,
        };
        let operation_id = match call.book.begin(&IDS, &new, call.operator, now()) {
            Ok(operation_id) => operation_id,
            Err(fault) => return book_trouble(fault),
        };
        reply::json(200, &OperationStarted { operation_id }).map(Outcome::woken)
    }

    async fn delete(
        &self,
        call: &Call<'_>,
        id: &str,
        name: &str,
        is_sure: bool,
    ) -> Result<Outcome> {
        let row = match call.book.instance(id) {
            Ok(Some(row)) => row,
            Ok(None) => return reply::not_found().map(Outcome::quiet),
            Err(fault) => return book_trouble(fault),
        };
        if row.name != name {
            return reply::refusal("name_differs").map(Outcome::quiet);
        }
        self.begin(call, id, Kind::Delete, MovingSureness::of(is_sure))
            .await
    }

    async fn probe_row(&self, call: &Call<'_>, row: &InstanceRow) -> Result<Option<Health>, ()> {
        let links = self.links(call.settings).ok_or(())?;
        let host = links.host(call.settings);
        let instance = instance_of(row, &call.settings.domain);
        Ok(host.probe(&instance).await.unwrap_or(None))
    }
}

fn begin_move_refusal(kind: &Kind, facts: &BeginFacts<'_>) -> Option<Refusal> {
    match kind {
        Kind::Upgrade { .. } | Kind::RollBack { .. } => {
            let is_refused =
                facts.row.moved_at.is_some() || facts.moving.is_some_and(Moving::is_held_still);
            is_refused.then_some(Refusal::Moving)
        }
        Kind::Delete => delete_refusal(facts),
        Kind::Create | Kind::MoveIn | Kind::Suspend | Kind::Resume => None,
    }
}

fn delete_refusal(facts: &BeginFacts<'_>) -> Option<Refusal> {
    let is_making = facts.row.state == openmind_cloud::book::InstanceState::Making;
    let is_set_up = facts
        .probe
        .is_some_and(|health| health.is_set_up == Some(true));
    if is_making && is_set_up {
        return Some(Refusal::Moving);
    }
    if is_making && facts.probe.is_none() && facts.ticket_used && !facts.sureness.is_sure() {
        return Some(Refusal::DoesNotAnswer);
    }
    facts
        .moving
        .is_some_and(|moving| moving.refuses_delete(facts.sureness))
        .then_some(Refusal::Moving)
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

#[cfg(test)]
mod tests {
    use openmind_cloud::book::InstanceState;
    use openmind_cloud::operation::Operation;
    use openmind_cloud::run::MovingSide;

    use super::*;

    const NOW: Timestamp = Timestamp::UNIX_EPOCH;

    fn operation_row(kind: Kind, state: State) -> OperationRow {
        let mut operation = Operation::begin(kind, NOW);
        operation.state = state;
        OperationRow {
            operation_id: "opr_1".to_owned(),
            instance_id: "ins_1".to_owned(),
            operation,
            asked_by: "ops@example.com".to_owned(),
            due_at: None,
            ended_at: None,
        }
    }

    fn instance_row(state: InstanceState) -> InstanceRow {
        InstanceRow {
            instance_id: "ins_1".to_owned(),
            account_id: "acc_1".to_owned(),
            number: 1,
            name: "harbour-yoga".to_owned(),
            release: Release::parse("1.0.0"),
            ring: 1,
            door: Door::Closed,
            state,
            created_at: NOW,
            moved_at: None,
            moved_to: None,
            operation: None,
        }
    }

    fn health(is_set_up: Option<bool>, moving: Option<Moving>) -> Health {
        Health {
            release: Release::parse("1.0.0"),
            is_database_ready: true,
            is_set_up,
            has_root_key: false,
            root_key: None,
            has_set_up_code: false,
            newest_good_at: None,
            moving,
        }
    }

    fn moving(side: MovingSide, state: &str, may_be_deleted: bool) -> Moving {
        Moving {
            side,
            state: state.to_owned(),
            to: None,
            may_be_deleted,
        }
    }

    fn facts<'a>(
        row: &'a InstanceRow,
        probe: Option<&'a Health>,
        moving: Option<&'a Moving>,
        ticket_used: bool,
        sureness: MovingSureness,
    ) -> BeginFacts<'a> {
        BeginFacts {
            row,
            probe,
            moving,
            ticket_used,
            sureness,
        }
    }

    #[test]
    fn a_move_in_not_done_or_a_moving_instance_refuses_the_set_up_code() {
        let done = operation_row(Kind::Create, State::Done);
        assert_eq!(set_up_refusal(&[done]), None);
        let waiting = operation_row(Kind::MoveIn, State::Waiting);
        assert_eq!(set_up_refusal(&[waiting]), Some("moving"));
        let running = operation_row(Kind::Suspend, State::Running);
        assert_eq!(set_up_refusal(&[running]), Some("busy"));
        let has_moving = health(None, Some(moving(MovingSide::Old, "taken", false)));
        assert_eq!(set_up_health_refusal(&has_moving), Some("moving"));
        let empty = health(None, None);
        assert_eq!(set_up_health_refusal(&empty), None);
    }

    fn delete_refuses(
        row: &InstanceRow,
        probe: Option<&Health>,
        moving: Option<&Moving>,
        ticket_used: bool,
        sureness: MovingSureness,
    ) -> Option<Refusal> {
        begin_move_refusal(
            &Kind::Delete,
            &facts(row, probe, moving, ticket_used, sureness),
        )
    }

    #[test]
    fn delete_and_upgrade_are_refused_with_moving_in_the_right_cases() {
        let running = instance_row(InstanceState::Running);
        let upgrade = Kind::Upgrade {
            to: Release::parse("2.0.0").unwrap(),
        };
        let stopping = moving(MovingSide::Old, "stopping", false);
        let normal = MovingSureness::Normal;
        assert_eq!(
            delete_refuses(&running, None, Some(&stopping), false, normal),
            Some(Refusal::Moving)
        );
        assert_eq!(
            begin_move_refusal(
                &upgrade,
                &facts(&running, None, Some(&stopping), false, normal)
            ),
            Some(Refusal::Moving)
        );
        let moved = moving(MovingSide::Old, "moved", false);
        assert_eq!(
            delete_refuses(&running, None, Some(&moved), false, normal),
            Some(Refusal::Moving)
        );
        let may_delete = moving(MovingSide::Old, "moved", true);
        assert_eq!(
            delete_refuses(&running, None, Some(&may_delete), false, normal),
            None
        );
    }

    #[test]
    fn a_sure_delete_lets_only_a_gone_old_side_go() {
        let running = instance_row(InstanceState::Running);
        let normal = MovingSureness::Normal;
        let sure = MovingSureness::Sure;
        let stopping = moving(MovingSide::Old, "stopping", false);
        assert_eq!(
            delete_refuses(&running, None, Some(&stopping), false, sure),
            Some(Refusal::Moving)
        );
        let moved = moving(MovingSide::Old, "moved", false);
        assert_eq!(
            delete_refuses(&running, None, Some(&moved), false, sure),
            None
        );
        let going = moving(MovingSide::New, "going", false);
        assert_eq!(
            delete_refuses(&running, None, Some(&going), false, sure),
            Some(Refusal::Moving)
        );
        let owed = moving(MovingSide::New, "rehearsed", false);
        assert_eq!(
            delete_refuses(&running, None, Some(&owed), false, sure),
            Some(Refusal::Moving)
        );
        assert_eq!(
            delete_refuses(&running, None, Some(&moved), false, normal),
            Some(Refusal::Moving)
        );
    }

    #[test]
    fn a_making_delete_needs_an_answer_unless_sure() {
        let making = instance_row(InstanceState::Making);
        let normal = MovingSureness::Normal;
        let sure = MovingSureness::Sure;
        let set_up = health(Some(true), None);
        assert_eq!(
            delete_refuses(&making, Some(&set_up), None, true, sure),
            Some(Refusal::Moving)
        );
        assert_eq!(
            delete_refuses(&making, None, None, true, normal),
            Some(Refusal::DoesNotAnswer)
        );
        assert_eq!(delete_refuses(&making, None, None, true, sure), None);
        assert_eq!(delete_refuses(&making, None, None, false, normal), None);
        let answered = health(Some(false), None);
        assert_eq!(
            delete_refuses(&making, Some(&answered), None, true, normal),
            None
        );
    }
}
