//! The old instance as the new one sees it: one answer, a clear refusal of ours, or a fault where
//! nobody knows.

use std::rc::Rc;

use async_trait::async_trait;
pub use openmind_contract::moving::{
    MoveGivenOver, MoveNames, MoveOtherAnswer, MoveState, MoveStopped,
};
use openmind_contract::problem::ProblemCode;

pub use openmind_contract::moving::{
    MoveAsksOther, MoveBackup, MoveGiveOver, MoveLetGo, MoveLive, MoveStop,
};
pub use openmind_contract::upkeep::BackupAsked;
use openmind_core::id::{Backup, Id};
use openmind_core::secret::Secret;

use crate::service::{FaultKind, Service, ServiceFault, Step};

/// One object of the old bucket, read whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldObject {
    pub bytes: Vec<u8>,
    pub etag: String,
}

/// A clear refusal in the shape of our problem JSON: the code, and the one word of `reason` if it
/// has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldRefusal {
    pub code: ProblemCode,
    pub reason: Option<String>,
}

impl OldRefusal {
    /// Reads what the adapter kept in a [`crate::service::SafeCode`]: `code`, or `code.reason`.
    pub fn read(text: &str) -> Option<Self> {
        let (code, reason) = match text.split_once('.') {
            Some((code, reason)) => (code, (!reason.is_empty()).then(|| reason.to_owned())),
            None => (text, None),
        };
        let code =
            serde_json::from_value::<ProblemCode>(serde_json::Value::String(code.to_owned()))
                .ok()?;
        Some(Self { code, reason })
    }

    /// The word the refusal stands for, as a fault word is written.
    pub fn word(&self) -> String {
        if let Some(reason) = &self.reason {
            return reason.clone();
        }
        serde_json::to_value(self.code)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_else(|| "refused".to_owned())
    }
}

/// Why a call to the old instance did not bring its answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OldFault {
    /// It said no, and another try will not change that.
    Refused(OldRefusal),
    /// Nobody knows whether it happened.
    Service(ServiceFault),
}

impl From<ServiceFault> for OldFault {
    fn from(fault: ServiceFault) -> Self {
        Self::Service(fault)
    }
}

/// The old side of a move, at one address, with the claim of this new side.
#[async_trait(?Send)]
pub trait OldInstance {
    async fn state(&self) -> Result<MoveState, OldFault>;
    async fn ask_backup(&self) -> Result<BackupAsked, OldFault>;
    async fn names(&self, cursor: Option<&str>) -> Result<MoveNames, OldFault>;
    async fn object(&self, name: &str) -> Result<OldObject, OldFault>;
    async fn stop_work(&self, number: &str) -> Result<MoveStopped, OldFault>;
    async fn let_go(&self, number: &str) -> Result<(), OldFault>;
    async fn give_over(&self, number: &str, backup: &Id<Backup>)
    -> Result<MoveGivenOver, OldFault>;
    async fn live(&self) -> Result<(), OldFault>;
    async fn other(&self, question: &str, from: &str) -> Result<MoveOtherAnswer, OldFault>;
}

/// Makes one [`OldInstance`] for an address and a claim.
pub trait OldInstances {
    fn at(&self, address: &str, claim: &Secret) -> Rc<dyn OldInstance>;
}

/// For an instance that has no talker to another one.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoOldInstances;

struct NoOldInstance;

fn no_one(step: &'static str) -> OldFault {
    OldFault::Service(ServiceFault {
        service: Service::MoveOther,
        step: Step(step),
        kind: FaultKind::Down,
        status: None,
        code: None,
        retry_after: None,
    })
}

#[async_trait(?Send)]
impl OldInstance for NoOldInstance {
    async fn state(&self) -> Result<MoveState, OldFault> {
        Err(no_one("move.state"))
    }

    async fn ask_backup(&self) -> Result<BackupAsked, OldFault> {
        Err(no_one("move.backup"))
    }

    async fn names(&self, _cursor: Option<&str>) -> Result<MoveNames, OldFault> {
        Err(no_one("move.names"))
    }

    async fn object(&self, _name: &str) -> Result<OldObject, OldFault> {
        Err(no_one("move.object"))
    }

    async fn stop_work(&self, _number: &str) -> Result<MoveStopped, OldFault> {
        Err(no_one("move.stop"))
    }

    async fn let_go(&self, _number: &str) -> Result<(), OldFault> {
        Err(no_one("move.let_go"))
    }

    async fn give_over(
        &self,
        _number: &str,
        _backup: &Id<Backup>,
    ) -> Result<MoveGivenOver, OldFault> {
        Err(no_one("move.give_over"))
    }

    async fn live(&self) -> Result<(), OldFault> {
        Err(no_one("move.live"))
    }

    async fn other(&self, _question: &str, _from: &str) -> Result<MoveOtherAnswer, OldFault> {
        Err(no_one("move.other"))
    }
}

impl OldInstances for NoOldInstances {
    fn at(&self, _address: &str, _claim: &Secret) -> Rc<dyn OldInstance> {
        Rc::new(NoOldInstance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_keeps_its_code_and_its_word() {
        let refused = OldRefusal::read("wrong_moment.too_late").unwrap();
        assert_eq!(refused.code, ProblemCode::WrongMoment);
        assert_eq!(refused.reason.as_deref(), Some("too_late"));
        assert_eq!(refused.word(), "too_late");
        let bare = OldRefusal::read("not_found").unwrap();
        assert_eq!(bare.word(), "not_found");
        for not_ours in ["", "x", "success", ".", "wrong_moment."] {
            if not_ours == "wrong_moment." {
                assert_eq!(OldRefusal::read(not_ours).unwrap().reason, None);
            } else {
                assert_eq!(OldRefusal::read(not_ours), None, "{not_ours}");
            }
        }
    }
}
