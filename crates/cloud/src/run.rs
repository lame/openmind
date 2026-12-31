//! Carries an operation out, one step at a time. Each step can be repeated safely, and where it
//! stands is saved after each. So it does not matter where a crash comes.

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jiff::{SignedDuration, Timestamp};
use openmind_contract::moving::MoveStanding;
use openmind_core::keys::RootKey;
use openmind_core::offline::{SealingKey, Zeroizing};
use openmind_core::secret::Secret;
use openmind_ports::ambient::Entropy;
use serde::{Deserialize, Serialize};

use crate::operation::{Kind, Operation, Release, State, Step, next};
use crate::words::words;

/// Between two looks at an instance that is not ready.
const BETWEEN: SignedDuration = SignedDuration::from_secs(15);
/// Five minutes. A backup of a large studio takes longer.
const LOOKS: u32 = 20;
const LOOKS_FOR_A_BACKUP: u32 = 80;
/// A rehearsal may copy a large studio.
const LOOKS_FOR_REHEARSAL: u32 = 280;
/// Moving over copies the rest and checks it.
const LOOKS_FOR_MOVING_OVER: u32 = 360;
/// Tries of a step that the platform does not carry out.
const TRIES: u32 = 10;
const LONGEST_WAIT: SignedDuration = SignedDuration::from_mins(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Door {
    /// The front door lets nobody in but an owner who exports the data.
    Closed,
    /// Staff can look and export, and clients keep all they have.
    ReadOnly,
    Open,
}

words! {
    Door {
        Closed = "closed",
        ReadOnly = "read_only",
        Open = "open",
    }; read
}

/// What the control database knows of an instance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Instance {
    pub script: String,
    pub bucket: String,
    pub hostname: String,
    /// The one that works. While another is tried, still the one before.
    pub release: Option<Release>,
    pub door: Door,
    pub number: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovingSide {
    Old,
    New,
}

words! {
    MovingSide {
        Old = "old",
        New = "new",
    }; read
}

/// What the last look heard of a move on this instance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Moving {
    pub side: MovingSide,
    pub state: String,
    pub to: Option<String>,
    pub may_be_deleted: bool,
}

/// Whether an operator said for sure that an instance may go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MovingSureness {
    Normal,
    Sure,
}

impl MovingSureness {
    pub fn of(is_sure: bool) -> Self {
        if is_sure { Self::Sure } else { Self::Normal }
    }

    pub fn is_sure(self) -> bool {
        matches!(self, Self::Sure)
    }
}

impl Moving {
    /// The studio works somewhere else now, and this instance only passes requests on.
    pub fn has_moved_away(&self) -> bool {
        self.side == MovingSide::Old && self.state == "moved"
    }

    /// A stop began here, so nothing may change this instance.
    pub fn is_held_still(&self) -> bool {
        self.side == MovingSide::Old
            && matches!(self.state.as_str(), "stopping" | "stopped" | "moved")
    }

    /// Whether what is here may be the only good copy, or soon become it.
    pub fn is_needed(&self) -> bool {
        match self.side {
            MovingSide::Old => {
                self.is_held_still() && !(self.has_moved_away() && self.may_be_deleted)
            }
            MovingSide::New => !self.may_be_deleted,
        }
    }

    /// Whether a delete must still be refused, with sureness only letting a gone old side go.
    pub fn refuses_delete(&self, sureness: MovingSureness) -> bool {
        let may_let_go = sureness.is_sure() && self.has_moved_away() && !self.may_be_deleted;
        self.is_needed() && !may_let_go
    }
}

/// How an instance says it is, through its upkeep door.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Health {
    pub release: Option<Release>,
    pub is_database_ready: bool,
    /// `None` if the database was refused.
    pub is_set_up: Option<bool>,
    pub has_root_key: bool,
    /// The name of its root key, when it gives one.
    pub root_key: Option<String>,
    pub has_set_up_code: bool,
    /// When the newest good backup began, if there is one.
    pub newest_good_at: Option<Timestamp>,
    /// Where a move stands, if there is one.
    pub moving: Option<Moving>,
}

/// What is asked of the new side through its upkeep door for a move in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoveAsked {
    Begin {
        from: String,
        address: String,
        claim: Secret,
    },
    Rehearse {
        email_from: Option<String>,
    },
    Go {
        email_code: Option<String>,
    },
    Standing,
    CallOff,
}

/// What the new side answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoveAnswer {
    Stands(Box<MoveStanding>),
    NotThere,
    Refused { code: String, reason: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostFault {
    /// No answer, or too many calls. Another try may do.
    Later,
    /// A clear no. Another try would not change it.
    No {
        status: Option<u16>,
        code: Option<i64>,
    },
}

impl HostFault {
    pub const NO: Self = Self::No {
        status: None,
        code: None,
    };

    /// A short word for the record, without any text from outside.
    pub fn word(self) -> String {
        match self {
            Self::Later => "later".to_owned(),
            Self::No { status, code } => match (status, code) {
                (Some(status), Some(code)) => format!("no:{status}:{code}"),
                (Some(status), None) => format!("no:{status}"),
                (None, _) => "no".to_owned(),
            },
        }
    }
}

pub type Hosted<T> = Result<T, HostFault>;

/// What is asked of the hosting platform. Every call can be repeated safely, and removing what is
/// not there is fine.
#[async_trait(?Send)]
pub trait Host {
    async fn ensure_bucket(&self, bucket: &str) -> Hosted<()>;
    async fn put_script(&self, instance: &Instance, release: &Release) -> Hosted<()>;
    async fn put_secret(&self, script: &str, name: &str, value: &Secret) -> Hosted<()>;
    async fn publish(&self, hostname: &str, script: &str, door: Door) -> Hosted<()>;
    /// `None` if it does not answer.
    async fn probe(&self, instance: &Instance) -> Hosted<Option<Health>>;
    /// Asks for a backup if none is under way. Whether there is a new one that began after `since`.
    async fn back_up(&self, instance: &Instance, since: Timestamp) -> Hosted<bool>;
    async fn unpublish(&self, hostname: &str) -> Hosted<()>;
    async fn remove_script(&self, script: &str) -> Hosted<()>;
    /// Whether the bucket is gone.
    async fn remove_bucket(&self, bucket: &str) -> Hosted<bool>;
    /// One request of a move to the new side, through its upkeep door.
    async fn move_door(&self, instance: &Instance, asked: MoveAsked) -> Hosted<MoveAnswer>;
}

/// The control database was not there. Nothing was saved, so the same step comes again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotSaved;

/// A sealed copy of a root key, as the control database keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedKey {
    pub root_key: String,
    pub offline_key: String,
    pub sealed: String,
}

/// What the book says of the copy with a root key's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SealedState {
    NoCopy,
    Newest,
    Older,
}

/// Where operations are kept.
#[async_trait(?Send)]
pub trait Desk {
    /// Both together, or neither.
    async fn keep(&self, instance: &Instance, operation: &Operation) -> Result<(), NotSaved>;
    /// Keeps a copy of a root key before it is given. Only while the operation still runs at the
    /// revision it was read with.
    async fn keep_sealed(&self, copy: &SealedKey) -> Result<(), NotSaved>;
    /// Whether the newest copy of this instance is younger than two minutes.
    async fn is_key_on_its_way(&self) -> Result<bool, NotSaved>;
    /// What the copy with this name is; if there is one, marks it as seen.
    async fn has_sealed(&self, root_key: &str) -> Result<SealedState, NotSaved>;
    /// The newest offered release that is newer than `current` and whose `upgrades_from` allows
    /// the one that runs now.
    async fn newer_release(&self, current: &Release) -> Result<Option<Release>, NotSaved>;
}

#[derive(Clone, Copy)]
pub struct Tools<'a> {
    pub host: &'a dyn Host,
    pub desk: &'a dyn Desk,
    pub entropy: &'a dyn Entropy,
    pub sealing: &'a SealingKey,
}

impl std::fmt::Debug for Tools<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Tools(..)")
    }
}

enum Went {
    Well,
    /// There is nothing to do but to look again.
    NotYet,
    /// Only a person can say what is right, shown by a short word.
    Unclear(&'static str),
    /// The step sends the operation to another step that is not the next one.
    GoTo(Step),
    /// The step sends it back to wait for an operator, with a word to show.
    BackToWait(&'static str),
}

/// What stopped a step: the platform, or the control database.
enum StepFault {
    Host(HostFault),
    Desk(NotSaved),
}

impl From<HostFault> for StepFault {
    fn from(fault: HostFault) -> Self {
        Self::Host(fault)
    }
}

impl From<NotSaved> for StepFault {
    fn from(fault: NotSaved) -> Self {
        Self::Desk(fault)
    }
}

/// Does the next step and saves what came of it. Answers how long to wait before the one after it,
/// or `None` when there is none.
pub async fn advance(
    tools: Tools<'_>,
    instance: &mut Instance,
    operation: &mut Operation,
) -> Result<Option<SignedDuration>, NotSaved> {
    if operation.state != State::Running {
        return Ok(None);
    }
    let mut then = (instance.clone(), operation.clone());
    let wait = match carry_out(tools, &mut then.0, &mut then.1).await {
        Ok(Went::Well) => {
            settle(&mut then.0, &mut then.1);
            then.1.last_fault =
                (operation.step == Step::LookNewer).then(|| "rehearse_again".to_owned());
            SignedDuration::ZERO
        }
        Ok(Went::NotYet) => {
            look_again(&mut then.1, then.0.release.as_ref());
            then.1.last_fault = Some("not_well".to_owned());
            BETWEEN
        }
        Ok(Went::Unclear(word)) => {
            then.1.state = State::NeedsPerson;
            then.1.last_fault = Some(word.to_owned());
            SignedDuration::ZERO
        }
        Ok(Went::GoTo(step)) => {
            then.1.go_to(Some(step));
            then.1.last_fault = None;
            SignedDuration::ZERO
        }
        Ok(Went::BackToWait(word)) => {
            then.1.go_to(Some(Step::WaitForWord));
            then.1.last_fault = Some(word.to_owned());
            SignedDuration::ZERO
        }
        Err(StepFault::Desk(NotSaved)) => return Err(NotSaved),
        Err(StepFault::Host(fault)) => {
            then.1.last_fault = Some(fault.word());
            after_host_fault(&fault, &mut then.1, then.0.release.as_ref())
        }
    };
    tools.desk.keep(&then.0, &then.1).await?;
    (*instance, *operation) = then;
    Ok((operation.state == State::Running).then_some(wait))
}

fn after_host_fault(
    fault: &HostFault,
    operation: &mut Operation,
    release: Option<&Release>,
) -> SignedDuration {
    match fault {
        HostFault::No { .. } => {
            operation.state = State::NeedsPerson;
            SignedDuration::ZERO
        }
        HostFault::Later => {
            try_again(operation, release);
            pause(operation.faults)
        }
    }
}

/// Twice as long after each try.
fn pause(attempt: u32) -> SignedDuration {
    let times = 1_i32.checked_shl(attempt.min(10)).unwrap_or(i32::MAX);
    let long = BETWEEN.checked_mul(times).unwrap_or(LONGEST_WAIT);
    long.min(LONGEST_WAIT)
}

fn try_again(operation: &mut Operation, release: Option<&Release>) {
    operation.faults = operation.faults.saturating_add(1);
    if operation.faults >= TRIES {
        give_up(operation, release);
    }
}

fn look_again(operation: &mut Operation, release: Option<&Release>) {
    operation.looks = operation.looks.saturating_add(1);
    let most = match operation.step {
        Step::BackUp | Step::RemoveBucket => LOOKS_FOR_A_BACKUP,
        Step::Rehearse => LOOKS_FOR_REHEARSAL,
        Step::MoveOver => LOOKS_FOR_MOVING_OVER,
        Step::MakeBucket
        | Step::PutScript
        | Step::GiveAddress
        | Step::GiveKeys
        | Step::WaitForTicket
        | Step::Look
        | Step::PutBack
        | Step::LookAgain
        | Step::CloseDoor
        | Step::OpenDoor
        | Step::TakeAddress
        | Step::RemoveScript
        | Step::PutNewer
        | Step::LookNewer
        | Step::WaitForWord => LOOKS,
    };
    if operation.looks >= most {
        give_up(operation, release);
    }
}

fn give_up(operation: &mut Operation, release: Option<&Release>) {
    match (&operation.kind, operation.step) {
        // Nothing was changed yet.
        (_, Step::BackUp) => operation.state = State::Failed,
        (Kind::Upgrade { .. }, Step::Look) => operation.go_to(Some(Step::PutBack)),
        (Kind::RollBack { to }, Step::Look) => {
            if release == Some(to) {
                operation.state = State::NeedsPerson;
            } else {
                operation.go_to(Some(Step::PutBack));
            }
        }
        _ => operation.state = State::NeedsPerson,
    }
}

/// What is true after a step that went well.
fn settle(instance: &mut Instance, operation: &mut Operation) {
    match (&operation.kind, operation.step) {
        (Kind::Upgrade { to } | Kind::RollBack { to }, Step::Look) => {
            instance.release = Some(to.clone());
        }
        (_, Step::OpenDoor) => instance.door = Door::Open,
        (_, Step::CloseDoor) => instance.door = Door::Closed,
        (_, Step::RemoveScript) => instance.release = None,
        (_, Step::LookAgain) => {
            operation.state = State::Failed;
            return;
        }
        _ => {}
    }
    let step = next(&operation.kind, operation.step);
    operation.go_to(step);
}

async fn carry_out(
    tools: Tools<'_>,
    instance: &mut Instance,
    operation: &mut Operation,
) -> Result<Went, StepFault> {
    let host = tools.host;
    match operation.step {
        Step::MakeBucket => host.ensure_bucket(&instance.bucket).await?,
        Step::GiveAddress => {
            let script = &instance.script;
            let door = instance.door;
            host.publish(&instance.hostname, script, door).await?;
        }
        Step::TakeAddress => host.unpublish(&instance.hostname).await?,
        Step::RemoveScript => host.remove_script(&instance.script).await?,
        Step::RemoveBucket => {
            if !host.remove_bucket(&instance.bucket).await? {
                return Ok(Went::NotYet);
            }
        }
        Step::OpenDoor => {
            let script = &instance.script;
            host.publish(&instance.hostname, script, Door::Open).await?;
        }
        Step::CloseDoor => {
            let script = &instance.script;
            host.publish(&instance.hostname, script, Door::Closed)
                .await?;
        }
        Step::PutScript => return put_script_step(host, instance, operation).await,
        Step::PutBack => {
            let Some(release) = &instance.release else {
                return Ok(Went::Unclear("no_release"));
            };
            host.put_script(instance, release).await?;
        }
        Step::GiveKeys => return give_keys(tools, instance).await,
        Step::BackUp => {
            return back_up(host, instance, operation.begun_at)
                .await
                .map_err(StepFault::from);
        }
        Step::Look => {
            return look(host, instance, wanted(instance, operation))
                .await
                .map_err(StepFault::from);
        }
        Step::LookAgain | Step::LookNewer => {
            return look(host, instance, instance.release.as_ref())
                .await
                .map_err(StepFault::from);
        }
        Step::WaitForTicket | Step::WaitForWord => return Ok(Went::NotYet),
        Step::PutNewer => return put_newer(tools, instance).await,
        Step::Rehearse => return rehearse_over(tools, instance).await,
        Step::MoveOver => return move_over(tools, instance).await,
    }
    Ok(Went::Well)
}

async fn put_script_step(
    host: &dyn Host,
    instance: &Instance,
    operation: &Operation,
) -> Result<Went, StepFault> {
    let Some(release) = wanted(instance, operation).cloned() else {
        return Ok(Went::Unclear("no_release"));
    };
    let is_exchange = matches!(operation.kind, Kind::Upgrade { .. } | Kind::RollBack { .. });
    if is_exchange {
        // One that does not answer may need just this release.
        let health = host.probe(instance).await.unwrap_or(None);
        if health.is_some_and(|health| health.moving.is_some_and(|moving| moving.is_held_still())) {
            return Ok(Went::NotYet);
        }
    }
    host.put_script(instance, &release).await?;
    Ok(Went::Well)
}

async fn put_newer(tools: Tools<'_>, instance: &mut Instance) -> Result<Went, StepFault> {
    let Some(current) = instance.release.clone() else {
        return Ok(Went::Unclear("no_release"));
    };
    let Some(newer) = tools.desk.newer_release(&current).await? else {
        return Ok(Went::Unclear("needs_newer_release"));
    };
    tools.host.put_script(instance, &newer).await?;
    instance.release = Some(newer);
    Ok(Went::Well)
}

async fn rehearse_over(tools: Tools<'_>, instance: &Instance) -> Result<Went, StepFault> {
    let answer = tools.host.move_door(instance, MoveAsked::Standing).await?;
    let standing = match answer {
        MoveAnswer::Stands(standing) => standing,
        MoveAnswer::NotThere => return Ok(Went::Unclear("no_move")),
        MoveAnswer::Refused { .. } => return Ok(Went::Unclear("refused")),
    };
    match standing.state.as_str() {
        "rehearsing" => Ok(Went::NotYet),
        "rehearsed"
            if standing.fault.is_none()
                && standing
                    .report
                    .as_ref()
                    .is_some_and(|report| report.is_equal) =>
        {
            Ok(Went::Well)
        }
        _ => {
            let Some(fault) = standing.fault else {
                return Ok(Went::NotYet);
            };
            let word = fault.as_str();
            if word == "needs_newer_release" {
                Ok(Went::GoTo(Step::PutNewer))
            } else {
                Ok(Went::BackToWait(word))
            }
        }
    }
}

async fn move_over(tools: Tools<'_>, instance: &Instance) -> Result<Went, StepFault> {
    let answer = tools.host.move_door(instance, MoveAsked::Standing).await?;
    let standing = match answer {
        MoveAnswer::Stands(standing) => standing,
        MoveAnswer::NotThere => {
            let health = tools.host.probe(instance).await?;
            return Ok(
                if health
                    .is_some_and(|health| health.is_set_up == Some(true) && health.moving.is_none())
                {
                    Went::Well
                } else {
                    Went::NotYet
                },
            );
        }
        MoveAnswer::Refused { .. } => return Ok(Went::Unclear("no_move")),
    };
    match standing.state.as_str() {
        "ready" | "rehearsed" => {
            let word = standing.fault.map_or("refused", |fault| fault.as_str());
            Ok(Went::BackToWait(word))
        }
        _ => Ok(Went::NotYet),
    }
}

/// One that nobody has set up has no data, and makes no backup.
async fn back_up(host: &dyn Host, instance: &Instance, since: Timestamp) -> Hosted<Went> {
    let health = host.probe(instance).await?;
    if health.is_some_and(|health| health.is_set_up == Some(false)) {
        return Ok(Went::Well);
    }
    Ok(done(host.back_up(instance, since).await?))
}

fn done(is_done: bool) -> Went {
    if is_done { Went::Well } else { Went::NotYet }
}

/// The release that has to run after this. A new instance is made with the one it was given.
fn wanted<'a>(instance: &'a Instance, operation: &'a Operation) -> Option<&'a Release> {
    match &operation.kind {
        Kind::Upgrade { to } | Kind::RollBack { to } => Some(to),
        Kind::Create | Kind::Suspend | Kind::Resume | Kind::Delete | Kind::MoveIn => {
            instance.release.as_ref()
        }
    }
}

async fn look(host: &dyn Host, instance: &Instance, wanted: Option<&Release>) -> Hosted<Went> {
    let health = host.probe(instance).await?;
    Ok(done(health.is_some_and(|health| {
        health.is_database_ready && health.release.as_ref() == wanted
    })))
}

/// A second root key would close all that the first one sealed. So it is given only to an instance
/// that says it has none, and that has no data.
enum KeyCover {
    InForce,
    Waiting,
    Unclear(&'static str),
}

async fn give_keys(tools: Tools<'_>, instance: &Instance) -> Result<Went, StepFault> {
    let Some(health) = tools.host.probe(instance).await? else {
        return Ok(Went::NotYet);
    };
    let script = &instance.script;
    let cover = if health.has_root_key {
        key_cover(tools, &health).await?
    } else {
        match give_root(tools, script, &health).await? {
            Some(word) => return Ok(Went::Unclear(word)),
            None => KeyCover::Waiting,
        }
    };
    if let KeyCover::Unclear(word) = cover {
        return Ok(Went::Unclear(word));
    }
    if !health.has_set_up_code {
        let code = new_key(tools.entropy);
        tools.host.put_secret(script, "SETUP_CODE", &code).await?;
    }
    // A secret takes a moment to arrive, so it goes on only when the instance has both.
    let is_in_force = matches!(cover, KeyCover::InForce);
    Ok(done(
        health.has_root_key && health.has_set_up_code && is_in_force,
    ))
}

async fn key_cover(tools: Tools<'_>, health: &Health) -> Result<KeyCover, StepFault> {
    let Some(name) = health.root_key.as_deref() else {
        return Ok(KeyCover::Unclear("root_key_not_named"));
    };
    match tools.desk.has_sealed(name).await? {
        SealedState::NoCopy => Ok(KeyCover::Unclear("no_sealed_key")),
        SealedState::Newest => Ok(KeyCover::InForce),
        SealedState::Older => {
            if tools.desk.is_key_on_its_way().await? {
                Ok(KeyCover::Waiting)
            } else {
                Ok(KeyCover::InForce)
            }
        }
    }
}

async fn give_root(
    tools: Tools<'_>,
    script: &str,
    health: &Health,
) -> Result<Option<&'static str>, StepFault> {
    if health.is_set_up != Some(false) {
        return Ok(Some("no_root_key"));
    }
    if tools.desk.is_key_on_its_way().await? {
        return Ok(None);
    }
    let Some(root) = new_root(tools.entropy) else {
        return Ok(Some("no_root_key"));
    };
    let chance = random_bytes::<32>(tools.entropy);
    let Ok(sealed) = tools.sealing.seal(script, &root, chance) else {
        return Ok(Some("not_sealed"));
    };
    let copy = SealedKey {
        root_key: root.name(),
        offline_key: tools.sealing.name(),
        sealed,
    };
    tools.desk.keep_sealed(&copy).await?;
    let secret = root.text();
    tools
        .host
        .put_secret(script, "ROOT_SECRET", &secret)
        .await?;
    Ok(None)
}

fn new_key(entropy: &dyn Entropy) -> Secret {
    Secret::new(URL_SAFE_NO_PAD.encode(random_bytes::<32>(entropy).as_slice()))
}

fn new_root(entropy: &dyn Entropy) -> Option<RootKey> {
    let secret = new_key(entropy);
    RootKey::read(secret.reveal()).ok()
}

fn random_bytes<const N: usize>(entropy: &dyn Entropy) -> Zeroizing<[u8; N]> {
    let mut bytes = Zeroizing::new([0; N]);
    entropy.fill(&mut *bytes);
    bytes
}

#[cfg(test)]
mod tests;
