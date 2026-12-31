//! A made-up platform and companies, for tests of the managed service.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_contract::moving::MoveStanding;
use openmind_core::keys::RootKey;
use openmind_core::moving::{MoveFault, MoveReport, NewState};
use openmind_core::offline::{OfflineKey, SealingKey, Zeroizing};
use openmind_core::secret::Secret;

use crate::operation::Release;
use crate::run::{
    Door, Health, Host, HostFault, Hosted, Instance, MoveAnswer, MoveAsked, Moving, MovingSide,
};

/// A made-up report of a rehearsal that found everything equal.
pub(crate) fn move_report(is_equal: bool) -> MoveReport {
    MoveReport {
        tables: Vec::new(),
        files: 0,
        bytes: 0,
        backup_seconds: 0,
        trial_seconds: 0,
        settings_not_travelling: Vec::new(),
        passkey_only_people: 0,
        is_equal,
    }
}

/// A made-up standing of the new side.
pub(crate) fn move_standing(
    from: &str,
    state: NewState,
    fault: Option<MoveFault>,
    is_equal: bool,
) -> MoveStanding {
    MoveStanding {
        from: from.to_owned(),
        state,
        email_from: None,
        is_email_confirmed: true,
        report: (state == NewState::Rehearsed).then(|| move_report(is_equal)),
        fault,
        tries: 0,
        files: 0,
        bytes: 0,
        backup: None,
        last_seen_at: Timestamp::UNIX_EPOCH,
    }
}

/// A made-up offline key for tests.
pub(crate) fn offline_key() -> OfflineKey {
    OfflineKey::from_seed(Zeroizing::new([7; 64]))
}

/// The public half of the made-up offline key.
pub(crate) fn sealing_key() -> SealingKey {
    offline_key().sealing_key()
}

/// A made-up platform with one company. Its calls can fail one by one.
#[derive(Default)]
pub(crate) struct Platform {
    pub(crate) buckets: RefCell<BTreeSet<String>>,
    pub(crate) scripts: RefCell<BTreeMap<String, Release>>,
    pub(crate) secrets: RefCell<BTreeMap<String, BTreeMap<String, String>>>,
    /// The script and door that each address points at.
    pub(crate) hostnames: RefCell<BTreeMap<String, (String, Door)>>,
    /// Releases that do not come up.
    pub(crate) ill: RefCell<BTreeSet<String>>,
    /// Releases that do not answer at all.
    pub(crate) mute: RefCell<BTreeSet<String>>,
    /// Scripts that do not come up, whatever release they run.
    pub(crate) ill_scripts: RefCell<BTreeSet<String>>,
    /// Scripts whose probe does not answer at all.
    pub(crate) probe_fails: RefCell<BTreeSet<String>>,
    pub(crate) is_set_up: Cell<bool>,
    pub(crate) newest_good_at: Cell<Option<Timestamp>>,
    pub(crate) backups_fail: Cell<bool>,
    pub(crate) roots_given: Cell<u32>,
    pub(crate) root_attempts: Cell<u32>,
    pub(crate) calls: Cell<u32>,
    /// This call fails: before it did anything, or after.
    pub(crate) fails_at: Cell<Option<(u32, bool, HostFault)>>,
    /// What each backup asked for as its start.
    pub(crate) backup_sinces: RefCell<Vec<Timestamp>>,
    /// This many looks say the bucket is still there.
    pub(crate) bucket_looks_left: Cell<u32>,
    /// The probe does not give the root key's name.
    pub(crate) hide_root_key_name: Cell<bool>,
    /// Root secrets are put but arrive only when asked for.
    pub(crate) hold_roots: Cell<bool>,
    pub(crate) held_roots: RefCell<Vec<(String, String)>>,
    /// What the instance says of a move, when it has one.
    pub(crate) moving: RefCell<Option<Moving>>,
    /// What the new side answers to a standing question.
    pub(crate) move_standing: RefCell<Option<MoveStanding>>,
    /// What was asked of the new side, in order.
    pub(crate) move_asks: RefCell<Vec<MoveAsked>>,
    /// Answers that the new side gives before its usual ones.
    pub(crate) move_answers: RefCell<VecDeque<Hosted<MoveAnswer>>>,
}

/// How often it was counted before.
pub(crate) fn counted(count: &Cell<u32>) -> u32 {
    count.replace(count.get().saturating_add(1))
}

impl Platform {
    /// Brings the oldest held root secret for `script` into force.
    pub(crate) fn land_oldest_root(&self, script: &str) {
        let position = self
            .held_roots
            .borrow()
            .iter()
            .position(|(held_for, _)| held_for == script);
        if let Some(position) = position {
            let (_, value) = self.held_roots.borrow_mut().remove(position);
            let mut secrets = self.secrets.borrow_mut();
            let for_script = secrets.entry(script.to_owned()).or_default();
            for_script.insert("ROOT_SECRET".to_owned(), value);
        }
    }

    fn call<T>(&self, work: impl FnOnce() -> T) -> Hosted<T> {
        let number = counted(&self.calls);
        match self.fails_at.get() {
            Some((at, false, fault)) if at == number => Err(fault),
            Some((at, true, fault)) if at == number => {
                work();
                Err(fault)
            }
            _ => Ok(work()),
        }
    }
}

#[async_trait(?Send)]
impl Host for Platform {
    async fn ensure_bucket(&self, bucket: &str) -> Hosted<()> {
        self.call(|| {
            self.buckets.borrow_mut().insert(bucket.to_owned());
        })
    }

    async fn put_script(&self, instance: &Instance, release: &Release) -> Hosted<()> {
        self.call(|| {
            assert!(self.buckets.borrow().contains(&instance.bucket));
            let script = instance.script.clone();
            self.scripts.borrow_mut().insert(script, release.clone());
        })
    }

    async fn put_secret(&self, script: &str, name: &str, value: &Secret) -> Hosted<()> {
        if name == "ROOT_SECRET" {
            counted(&self.root_attempts);
        }
        self.call(|| {
            assert!(self.scripts.borrow().contains_key(script));
            if name == "ROOT_SECRET" {
                assert!(!self.is_set_up.get(), "a second key closes the data");
                counted(&self.roots_given);
            }
            let value = value.reveal().to_owned();
            if name == "ROOT_SECRET" && self.hold_roots.get() {
                self.held_roots
                    .borrow_mut()
                    .push((script.to_owned(), value));
                return;
            }
            let mut secrets = self.secrets.borrow_mut();
            let for_script = secrets.entry(script.to_owned()).or_default();
            for_script.insert(name.to_owned(), value);
        })
    }

    async fn publish(&self, hostname: &str, script: &str, door: Door) -> Hosted<()> {
        self.call(|| {
            let mut hostnames = self.hostnames.borrow_mut();
            hostnames.insert(hostname.to_owned(), (script.to_owned(), door));
        })
    }

    async fn probe(&self, instance: &Instance) -> Hosted<Option<Health>> {
        if self.probe_fails.borrow().contains(instance.script.as_str()) {
            return Err(HostFault::Later);
        }
        self.call(|| {
            let hostnames = self.hostnames.borrow();
            let (script, _) = hostnames.get(&instance.hostname)?;
            let scripts = self.scripts.borrow();
            let release = scripts.get(script)?;
            if self.mute.borrow().contains(release.as_str()) {
                return None;
            }
            let secrets = self.secrets.borrow();
            let for_script = secrets.get(&instance.script);
            let root_name = for_script
                .and_then(|map| map.get("ROOT_SECRET"))
                .and_then(|text| RootKey::read(text).ok())
                .map(|root| root.name());
            let has_root_key = root_name.is_some();
            let root_key = root_name.filter(|_| !self.hide_root_key_name.get());
            Some(Health {
                release: Some(release.clone()),
                is_database_ready: !self.ill.borrow().contains(release.as_str())
                    && !self.ill_scripts.borrow().contains(instance.script.as_str()),
                is_set_up: Some(self.is_set_up.get()),
                has_root_key,
                root_key,
                has_set_up_code: for_script.is_some_and(|map| map.contains_key("SETUP_CODE")),
                newest_good_at: self.newest_good_at.get(),
                moving: self.moving.borrow().clone(),
            })
        })
    }

    async fn back_up(&self, _instance: &Instance, since: Timestamp) -> Hosted<bool> {
        self.call(|| {
            self.backup_sinces.borrow_mut().push(since);
            let is_done = !self.backups_fail.get();
            if is_done {
                self.newest_good_at.set(Some(since));
            }
            is_done
        })
    }

    async fn unpublish(&self, hostname: &str) -> Hosted<()> {
        self.call(|| {
            self.hostnames.borrow_mut().remove(hostname);
        })
    }

    async fn remove_script(&self, script: &str) -> Hosted<()> {
        self.call(|| {
            assert!(self.hostnames.borrow().is_empty());
            self.scripts.borrow_mut().remove(script);
        })
    }

    async fn remove_bucket(&self, bucket: &str) -> Hosted<bool> {
        self.call(|| {
            let left = self.bucket_looks_left.get();
            if left > 0 {
                self.bucket_looks_left.set(left.saturating_sub(1));
                return false;
            }
            self.buckets.borrow_mut().remove(bucket);
            true
        })
    }

    async fn move_door(&self, _instance: &Instance, asked: MoveAsked) -> Hosted<MoveAnswer> {
        if let Some(answer) = self.move_answers.borrow_mut().pop_front() {
            return answer;
        }
        let logged = asked.clone();
        self.call(|| {
            self.move_asks.borrow_mut().push(logged);
            match asked {
                MoveAsked::Standing => match self.move_standing.borrow().clone() {
                    Some(standing) => MoveAnswer::Stands(Box::new(standing)),
                    None => MoveAnswer::NotThere,
                },
                MoveAsked::Begin { from, .. } => {
                    *self.moving.borrow_mut() = Some(Moving {
                        side: MovingSide::New,
                        state: "ready".to_owned(),
                        to: Some(from.clone()),
                        may_be_deleted: false,
                    });
                    let standing = self
                        .move_standing
                        .borrow()
                        .clone()
                        .unwrap_or_else(|| move_standing(&from, NewState::Ready, None, false));
                    MoveAnswer::Stands(Box::new(standing))
                }
                MoveAsked::Rehearse { email_from } => {
                    let Some(standing) = self.move_standing.borrow().clone() else {
                        return MoveAnswer::NotThere;
                    };
                    let mut next = move_standing(&standing.from, NewState::Rehearsing, None, false);
                    next.email_from = email_from;
                    *self.move_standing.borrow_mut() = Some(next.clone());
                    MoveAnswer::Stands(Box::new(next))
                }
                MoveAsked::Go { .. } => {
                    let Some(standing) = self.move_standing.borrow().clone() else {
                        return MoveAnswer::NotThere;
                    };
                    let next = move_standing(&standing.from, NewState::Going, None, false);
                    *self.move_standing.borrow_mut() = Some(next.clone());
                    MoveAnswer::Stands(Box::new(next))
                }
                MoveAsked::CallOff => {
                    let Some(standing) = self.move_standing.borrow().clone() else {
                        return MoveAnswer::NotThere;
                    };
                    let next = move_standing(
                        &standing.from,
                        NewState::Ready,
                        Some(MoveFault::CalledOff),
                        false,
                    );
                    *self.move_standing.borrow_mut() = Some(next.clone());
                    MoveAnswer::Stands(Box::new(next))
                }
            }
        })
    }
}
