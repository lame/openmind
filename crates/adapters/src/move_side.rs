//! The old side of a move, as the new one talks to it over `/api/move/`.

use std::collections::BTreeMap;
use std::rc::Rc;

use async_trait::async_trait;
use jiff::SignedDuration;
use openmind_core::id::{Backup, Id};
use openmind_core::media::LARGEST_FILE_PART;
use openmind_core::secret::Secret;
use openmind_ports::http::{HeaderText, Method, Request, Url};
use openmind_ports::moving::{
    BackupAsked, MoveAsksOther, MoveBackup, MoveGiveOver, MoveGivenOver, MoveLetGo, MoveLive,
    MoveNames, MoveOtherAnswer, MoveState, MoveStop, MoveStopped, OldFault, OldInstance,
    OldInstances, OldObject, OldRefusal,
};
use openmind_ports::service::{FaultKind, SafeCode, Service, ServiceFault, Step};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::client::{Outside, Profile, ServiceClient, kind_of};

const STATE: Step = Step("move.state");
const BACKUP: Step = Step("move.backup");
const NAMES: Step = Step("move.names");
const OBJECT: Step = Step("move.object");
const STOP: Step = Step("move.stop_work");
const LET_GO: Step = Step("move.let_go");
const GIVE_OVER: Step = Step("move.give_over");
const LIVE: Step = Step("move.live");
const OTHER: Step = Step("move.other");
const LONGEST_ASK: SignedDuration = SignedDuration::from_secs(5);
const LONGEST_WAIT: SignedDuration = SignedDuration::from_secs(25);
/// A part of a clip or a backup has many megabytes.
const LONGEST_COPY: SignedDuration = SignedDuration::from_secs(120);

#[derive(Deserialize)]
struct ProblemBody {
    code: String,
    status: u16,
    reference: String,
    #[serde(default)]
    params: BTreeMap<String, serde_json::Value>,
}

/// Only what another try would not change. A fault of its database, or too many calls, is none.
fn refusal_of(answer: &openmind_ports::http::Answer) -> Option<OldRefusal> {
    if answer.status >= 500 || matches!(answer.status, 408 | 429) {
        return None;
    }
    let body: ProblemBody = serde_json::from_slice(&answer.body).ok()?;
    if body.status != answer.status || !body.reference.starts_with("ref_") {
        return None;
    }
    let reason = body
        .params
        .get("reason")
        .and_then(serde_json::Value::as_str);
    let encoded = match reason {
        Some(reason) => format!("{}.{reason}", body.code),
        None => body.code,
    };
    OldRefusal::read(&encoded)
}

fn read_kind(answer: &openmind_ports::http::Answer) -> FaultKind {
    if refusal_of(answer).is_some() {
        FaultKind::Refused
    } else {
        kind_of(answer.status)
    }
}

fn read_code(answer: &openmind_ports::http::Answer) -> Option<SafeCode> {
    let body: ProblemBody = serde_json::from_slice(&answer.body).ok()?;
    if body.status != answer.status || !body.reference.starts_with("ref_") {
        return None;
    }
    let reason = body
        .params
        .get("reason")
        .and_then(serde_json::Value::as_str);
    let encoded = match reason {
        Some(reason) => format!("{}.{reason}", body.code),
        None => body.code,
    };
    SafeCode::read(&encoded)
}

fn profile() -> Profile {
    Profile {
        try_deadline: SignedDuration::from_secs(10),
        total_deadline: LONGEST_WAIT,
        tries: 3,
        max_answer_bytes: LARGEST_FILE_PART,
        read_kind,
        read_code,
        ..Profile::of(Service::MoveOther)
    }
}

/// A visitor may wait for the answer, and who asks for something serious asks again by itself.
fn asking() -> Profile {
    Profile {
        try_deadline: LONGEST_ASK,
        total_deadline: LONGEST_ASK,
        tries: 1,
        max_answer_bytes: 4_096,
        ..profile()
    }
}

fn copying() -> Profile {
    Profile {
        try_deadline: SignedDuration::from_secs(60),
        total_deadline: LONGEST_COPY,
        ..profile()
    }
}

/// One client per old address and claim, made by [`MoveSide`].
#[derive(Clone, Debug)]
pub struct MoveClient {
    client: ServiceClient,
    copier: ServiceClient,
    asker: ServiceClient,
    base: String,
    claim: Secret,
}

/// The factory for the clients of a move, from the one place that calls out.
#[derive(Clone, Debug)]
pub struct MoveSide {
    outside: Outside,
}

impl MoveSide {
    pub fn new(outside: Outside) -> Self {
        Self { outside }
    }

    pub fn at_client(&self, address: &str, claim: &Secret) -> MoveClient {
        MoveClient {
            client: ServiceClient::new(self.outside.clone(), profile()),
            copier: ServiceClient::new(self.outside.clone(), copying()),
            asker: ServiceClient::new(self.outside.clone(), asking()),
            base: address.trim_end_matches('/').to_owned(),
            claim: claim.clone(),
        }
    }
}

impl OldInstances for MoveSide {
    fn at(&self, address: &str, claim: &Secret) -> Rc<dyn OldInstance> {
        Rc::new(self.at_client(address, claim))
    }
}

fn fault(step: Step, kind: FaultKind) -> OldFault {
    OldFault::Service(ServiceFault {
        service: Service::MoveOther,
        step,
        kind,
        status: None,
        code: None,
        retry_after: None,
    })
}

impl MoveClient {
    fn url(&self, step: Step, path: &str) -> Result<Url, OldFault> {
        Url::parse(&format!("{}/api/move/{path}", self.base))
            .ok_or_else(|| fault(step, FaultKind::Refused))
    }

    fn bearer(&self, request: Request) -> Request {
        let value = Secret::new(format!("Bearer {}", self.claim.reveal()));
        request.header("authorization", HeaderText::Secret(value))
    }

    fn post<T: serde::Serialize>(
        &self,
        step: Step,
        path: &str,
        body: &T,
    ) -> Result<Request, OldFault> {
        let url = self.url(step, path)?;
        let request = Request::new(Method::Post, url)
            .json(body)
            .map_err(|_| fault(step, FaultKind::Refused))?;
        Ok(self.bearer(request))
    }

    fn refused(fault: ServiceFault) -> OldFault {
        if fault.kind == FaultKind::Refused
            && let Some(code) = &fault.code
            && let Some(refusal) = OldRefusal::read(code.as_str())
        {
            return OldFault::Refused(refusal);
        }
        OldFault::Service(fault)
    }

    async fn read<T: DeserializeOwned>(&self, step: Step, request: Request) -> Result<T, OldFault> {
        self.client
            .read::<T>(step, request)
            .await
            .map_err(Self::refused)
    }
}

#[async_trait(?Send)]
impl OldInstance for MoveClient {
    async fn state(&self) -> Result<MoveState, OldFault> {
        let request = self.bearer(Request::new(Method::Get, self.url(STATE, "state")?));
        self.read(STATE, request).await
    }

    async fn ask_backup(&self) -> Result<BackupAsked, OldFault> {
        let request = self.post(BACKUP, "backup", &MoveBackup {})?;
        self.read(BACKUP, request).await
    }

    async fn names(&self, cursor: Option<&str>) -> Result<MoveNames, OldFault> {
        let mut url = self.url(NAMES, "names")?;
        if let Some(cursor) = cursor {
            url = url.query("cursor", cursor);
        }
        let request = self.bearer(Request::new(Method::Get, url));
        self.read(NAMES, request).await
    }

    async fn object(&self, name: &str) -> Result<OldObject, OldFault> {
        let url = self.url(OBJECT, "object")?.query("name", name);
        let request = self.bearer(Request::new(Method::Get, url));
        let answer = self
            .copier
            .read_answer(OBJECT, request)
            .await
            .map_err(Self::refused)?;
        let etag = answer
            .header("etag")
            .ok_or_else(|| fault(OBJECT, FaultKind::ChangedFormat))?
            .to_owned();
        Ok(OldObject {
            bytes: answer.body,
            etag,
        })
    }

    async fn stop_work(&self, number: &str) -> Result<MoveStopped, OldFault> {
        let body = MoveStop {
            number: number.to_owned(),
        };
        let request = self.post(STOP, "stop-work", &body)?;
        self.read(STOP, request).await
    }

    async fn let_go(&self, number: &str) -> Result<(), OldFault> {
        let body = MoveLetGo {
            number: number.to_owned(),
        };
        let request = self.post(LET_GO, "let-go", &body)?;
        self.read::<serde_json::Value>(LET_GO, request)
            .await
            .map(drop)
    }

    async fn give_over(
        &self,
        number: &str,
        backup: &Id<Backup>,
    ) -> Result<MoveGivenOver, OldFault> {
        let body = MoveGiveOver {
            number: number.to_owned(),
            backup_id: backup.clone(),
        };
        let request = self.post(GIVE_OVER, "give-over", &body)?;
        self.read(GIVE_OVER, request).await
    }

    async fn live(&self) -> Result<(), OldFault> {
        let request = self.post(LIVE, "live", &MoveLive {})?;
        self.read::<serde_json::Value>(LIVE, request)
            .await
            .map(drop)
    }

    async fn other(&self, question: &str, from: &str) -> Result<MoveOtherAnswer, OldFault> {
        let body = MoveAsksOther {
            question: question.to_owned(),
            from: from.to_owned(),
        };
        let url = self.url(OTHER, "other")?;
        let request = Request::new(Method::Post, url)
            .json(&body)
            .map_err(|_| fault(OTHER, FaultKind::Refused))?;
        self.asker.read(OTHER, request).await.map_err(Self::refused)
    }
}

#[cfg(test)]
mod tests;
