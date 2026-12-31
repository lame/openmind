//! The upkeep door: a short-lived key in the instance's bucket, used through its Worker.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jiff::{SignedDuration, Timestamp};
use openmind_contract::moving::{MoveBegin, MoveGo, MoveRehearse, MoveStanding};
use openmind_core::keys::token_hash;
use openmind_core::secret::Secret;
use openmind_ports::ambient::Entropy;
use openmind_ports::http::{Answer, HeaderText, Limits, Method, NoAnswer, Request, Url};
use serde::Deserialize;
use serde_json::Value;

use super::{Cloudflare, Reply};
use crate::operation::Release;
use crate::run::{Health, HostFault, Hosted, Instance, MoveAnswer, MoveAsked, Moving, MovingSide};

const INSIDE_LIMITS: Limits = Limits {
    deadline: SignedDuration::from_secs(60),
    max_bytes: 4_194_304,
};
const LONGEST_NAME: usize = 64;

#[derive(Deserialize)]
struct UpkeepState {
    #[serde(default)]
    release: Option<String>,
    database: DatabaseWord,
    #[serde(default)]
    is_set_up: Option<bool>,
    has_root_key: bool,
    #[serde(default)]
    root_key: Option<String>,
    has_set_up_code: bool,
    #[serde(default)]
    backup: Option<UpkeepBackup>,
    /// A move's state, when there is one. Releases before moves say nothing of it.
    #[serde(default)]
    moving: Option<UpkeepMoving>,
}

#[derive(Deserialize)]
struct UpkeepMoving {
    #[serde(default)]
    side: Option<String>,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    other: Option<String>,
    #[serde(default)]
    may_be_deleted: bool,
}

impl UpkeepMoving {
    fn moving(&self) -> Option<Moving> {
        let side = MovingSide::read(self.side.as_deref()?)?;
        let state = self.state.clone()?;
        Some(Moving {
            side,
            state,
            to: self.other.clone(),
            may_be_deleted: self.may_be_deleted,
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum DatabaseWord {
    Ready,
    Refused,
}

#[derive(Deserialize)]
struct UpkeepBackup {
    #[serde(default)]
    newest_good_at: Option<Timestamp>,
    #[serde(default)]
    is_running: bool,
}

impl UpkeepState {
    fn health(&self) -> Health {
        Health {
            release: self.release.as_deref().and_then(Release::parse),
            is_database_ready: matches!(self.database, DatabaseWord::Ready),
            is_set_up: self.is_set_up,
            has_root_key: self.has_root_key,
            root_key: self
                .root_key
                .as_ref()
                .filter(|name| name.chars().count() <= LONGEST_NAME)
                .cloned(),
            has_set_up_code: self.has_set_up_code,
            newest_good_at: self
                .backup
                .as_ref()
                .and_then(|backup| backup.newest_good_at),
            moving: self.moving.as_ref().and_then(UpkeepMoving::moving),
        }
    }
}

fn new_door_key(entropy: &dyn Entropy) -> String {
    let mut bytes = [0u8; 32];
    entropy.fill(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn upkeep_url(instance: &Instance, path: &str) -> Hosted<Url> {
    let base = Url::parse(&format!("https://{}", instance.hostname)).ok_or(HostFault::NO)?;
    Ok(base.step("api").step("upkeep").step(path))
}

fn move_url(instance: &Instance, path: &str) -> Hosted<Url> {
    let base = upkeep_url(instance, "move")?;
    Ok(base.step(path))
}

#[derive(Deserialize)]
struct RefusedProblem {
    #[serde(default)]
    code: String,
    #[serde(default)]
    params: std::collections::BTreeMap<String, Value>,
}

fn move_call(asked: MoveAsked) -> Hosted<(Method, &'static str, Option<Value>)> {
    match asked {
        MoveAsked::Begin {
            from,
            address,
            claim,
        } => {
            let value = serde_json::to_value(MoveBegin {
                from,
                address,
                claim: openmind_contract::sign_in::Token(claim),
            })
            .map_err(|_| HostFault::Later)?;
            Ok((Method::Post, "begin", Some(value)))
        }
        MoveAsked::Rehearse { email_from } => {
            let value =
                serde_json::to_value(MoveRehearse { email_from }).map_err(|_| HostFault::Later)?;
            Ok((Method::Post, "rehearse", Some(value)))
        }
        MoveAsked::Go { email_code } => {
            let value =
                serde_json::to_value(MoveGo { email_code }).map_err(|_| HostFault::Later)?;
            Ok((Method::Post, "go", Some(value)))
        }
        MoveAsked::Standing => Ok((Method::Get, "standing", None)),
        MoveAsked::CallOff => Ok((Method::Post, "call-off", None)),
    }
}

fn refused_of(body: &[u8]) -> Hosted<MoveAnswer> {
    let Ok(problem) = serde_json::from_slice::<RefusedProblem>(body) else {
        return Err(HostFault::Later);
    };
    let reason = problem
        .params
        .get("reason")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    Ok(MoveAnswer::Refused {
        code: problem.code,
        reason,
    })
}

impl Cloudflare<'_> {
    pub(super) async fn probe_instance(&self, instance: &Instance) -> Hosted<Option<Health>> {
        let key = new_door_key(self.entropy);
        let hash = token_hash(&key);
        self.open_door(instance, &hash).await?;
        let outcome = self.probe_through(instance, &key).await;
        // A key that could not be removed stops working by itself within an hour.
        let _is_closed = self.close_door(instance, &hash).await.is_ok();
        outcome
    }

    pub(super) async fn move_door_instance(
        &self,
        instance: &Instance,
        asked: MoveAsked,
    ) -> Hosted<MoveAnswer> {
        let key = new_door_key(self.entropy);
        let hash = token_hash(&key);
        self.open_door(instance, &hash).await?;
        let outcome = self.move_through(instance, &key, asked).await;
        let _is_closed = self.close_door(instance, &hash).await.is_ok();
        outcome
    }

    async fn move_through(
        &self,
        instance: &Instance,
        key: &str,
        asked: MoveAsked,
    ) -> Hosted<MoveAnswer> {
        let (method, path, value) = move_call(asked)?;
        let url = move_url(instance, path)?;
        let request = Request::new(method, url);
        let request = match value {
            Some(value) => request.json(&value).map_err(|_| HostFault::Later)?,
            None => request,
        };
        let Ok(answer) = self.ask(instance, key, request).await else {
            return Err(HostFault::Later);
        };
        if answer.status == 200 {
            let standing = serde_json::from_slice::<MoveStanding>(&answer.body)
                .map_err(|_| HostFault::Later)?;
            return Ok(MoveAnswer::Stands(Box::new(standing)));
        }
        if answer.status == 404 {
            return Ok(MoveAnswer::NotThere);
        }
        if answer.status == 503 || answer.status == 408 || answer.status >= 500 {
            return Err(HostFault::Later);
        }
        if (400..500).contains(&answer.status) {
            return refused_of(&answer.body);
        }
        Err(HostFault::Later)
    }

    pub(super) async fn back_up_instance(
        &self,
        instance: &Instance,
        since: Timestamp,
    ) -> Hosted<bool> {
        let key = new_door_key(self.entropy);
        let hash = token_hash(&key);
        self.open_door(instance, &hash).await?;
        let outcome = self.back_up_through(instance, &key, since).await;
        // A key that could not be removed stops working by itself within an hour.
        let _is_closed = self.close_door(instance, &hash).await.is_ok();
        outcome
    }

    fn door_object_url(&self, instance: &Instance, hash: &str) -> Url {
        self.bucket_url(&instance.bucket)
            .step("objects")
            .step("upkeep")
            .step("door")
            .step(hash)
    }

    async fn open_door(&self, instance: &Instance, hash: &str) -> Hosted<()> {
        let request = Request::new(Method::Put, self.door_object_url(instance, hash));
        match self.call::<Value>(request, &self.account.token).await? {
            Reply::Ok { .. } => Ok(()),
            Reply::NotFound | Reply::Conflict => Err(HostFault::NO),
        }
    }

    async fn close_door(&self, instance: &Instance, hash: &str) -> Hosted<()> {
        let request = Request::new(Method::Delete, self.door_object_url(instance, hash));
        let _reply = self.call::<Value>(request, &self.account.token).await?;
        Ok(())
    }

    async fn ask(
        &self,
        instance: &Instance,
        key: &str,
        request: Request,
    ) -> Result<Answer, NoAnswer> {
        let authorization = HeaderText::Secret(Secret::new(format!("Bearer {key}")));
        let request = request.header("authorization", authorization);
        self.inside
            .send(&instance.script, &request, INSIDE_LIMITS)
            .await
    }

    async fn probe_through(&self, instance: &Instance, key: &str) -> Hosted<Option<Health>> {
        let url = upkeep_url(instance, "state")?;
        let request = Request::new(Method::Get, url);
        let Ok(answer) = self.ask(instance, key, request).await else {
            return Ok(None);
        };
        if answer.status != 200 {
            return Ok(None);
        }
        let Ok(state) = serde_json::from_slice::<UpkeepState>(&answer.body) else {
            return Ok(None);
        };
        Ok(Some(state.health()))
    }

    async fn state_through(&self, instance: &Instance, key: &str) -> Hosted<UpkeepState> {
        let url = upkeep_url(instance, "state")?;
        let request = Request::new(Method::Get, url);
        let answer = self
            .ask(instance, key, request)
            .await
            .map_err(|_| HostFault::Later)?;
        if answer.status != 200 {
            return Err(HostFault::Later);
        }
        serde_json::from_slice(&answer.body).map_err(|_| HostFault::Later)
    }

    async fn back_up_through(
        &self,
        instance: &Instance,
        key: &str,
        since: Timestamp,
    ) -> Hosted<bool> {
        let state = self.state_through(instance, key).await?;
        let backup = state.backup;
        let newest = backup.as_ref().and_then(|facts| facts.newest_good_at);
        // newest_good_at is when the backup began (BackupInfo.made_at is started_at), and
        // this operation began before it changed anything, so a backup that began at or
        // after `since` holds all that was there.
        if newest.is_some_and(|made| made >= since) {
            return Ok(true);
        }
        if backup.as_ref().is_some_and(|facts| facts.is_running) {
            return Ok(false);
        }
        self.ask_backup(instance, key).await?;
        Ok(false)
    }

    async fn ask_backup(&self, instance: &Instance, key: &str) -> Hosted<()> {
        let url = upkeep_url(instance, "backup")?;
        let request = Request::new(Method::Post, url);
        let answer = self
            .ask(instance, key, request)
            .await
            .map_err(|_| HostFault::Later)?;
        if answer.status == 202 {
            Ok(())
        } else {
            Err(HostFault::Later)
        }
    }
}
