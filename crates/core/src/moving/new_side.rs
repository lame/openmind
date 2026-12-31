//! The new instance: rehearsing, copying, and arriving.

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::backup::TableSum;
use crate::id::{Backup, Id};
use crate::keys::same;

use super::fault::MoveFault;
use super::old_side::No;

const VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NewState {
    Ready,
    Rehearsing,
    Rehearsed,
    Going,
    Copying,
    Arrived,
}

impl NewState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Rehearsing => "rehearsing",
            Self::Rehearsed => "rehearsed",
            Self::Going => "going",
            Self::Copying => "copying",
            Self::Arrived => "arrived",
        }
    }
}

/// What a rehearsal found, and the numbers of the last trial.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MoveReport {
    /// Each table with its rows and SHA-256, as in a backup.
    pub tables: Vec<TableSum>,
    pub files: u64,
    pub bytes: u64,
    pub backup_seconds: u64,
    pub trial_seconds: u64,
    /// Settings that were made at Cloudflare and do not travel.
    pub settings_not_travelling: Vec<String>,
    /// How many people can sign in only with a passkey.
    pub passkey_only_people: u64,
    /// Whether the last comparison found everything equal.
    pub is_equal: bool,
}

/// When each phase of the move began.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phases {
    pub ready: Option<Timestamp>,
    pub rehearsing: Option<Timestamp>,
    pub rehearsed: Option<Timestamp>,
    pub going: Option<Timestamp>,
    pub copying: Option<Timestamp>,
    pub arrived: Option<Timestamp>,
}

impl Phases {
    fn note(&mut self, state: NewState, now: Timestamp) {
        let field = match state {
            NewState::Ready => &mut self.ready,
            NewState::Rehearsing => &mut self.rehearsing,
            NewState::Rehearsed => &mut self.rehearsed,
            NewState::Going => &mut self.going,
            NewState::Copying => &mut self.copying,
            NewState::Arrived => &mut self.arrived,
        };
        *field = Some(now);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewSide {
    v: u8,
    /// The address of the old instance.
    pub from: String,
    /// This instance's own address.
    pub address: String,
    pub claim_sealed: String,
    pub state: NewState,
    /// Where emails will come from. `None`: this instance sends none.
    pub email_from: Option<String>,
    /// The hash of the code in the test email.
    pub email_code_hash: Option<String>,
    pub is_email_confirmed: bool,
    pub stop_number: Option<String>,
    pub stop_until: Option<Timestamp>,
    pub stopped_at: Option<Timestamp>,
    /// The backup that was copied, or the one the rehearsal used.
    pub backup: Option<Id<Backup>>,
    /// When the old side was asked for that backup.
    pub backup_asked_at: Option<Timestamp>,
    /// Whether the file pass of this state is complete.
    pub is_files_complete: bool,
    /// Whether `let_go` is still owed to the old side.
    pub let_go_owed: bool,
    pub backup_seconds: Option<u64>,
    pub trial_seconds: Option<u64>,
    pub files: u64,
    pub bytes: u64,
    pub phases: Phases,
    pub report: Option<MoveReport>,
    pub fault: Option<MoveFault>,
    pub tries: u32,
    /// Wrong codes typed for the test email of this rehearsal.
    pub email_code_tries: u32,
    /// When the move last showed a sign of life.
    pub last_seen_at: Timestamp,
    /// Goes up when a person or a fault turns the move. Work that began before that can't save over
    /// it.
    pub turn: u32,
}

impl NewSide {
    /// The upkeep door gave it the old address, its own address and the sealed claim.
    pub fn begin(from: String, address: String, claim_sealed: String, now: Timestamp) -> Self {
        let mut phases = Phases::default();
        phases.note(NewState::Ready, now);
        Self {
            v: VERSION,
            from,
            address,
            claim_sealed,
            state: NewState::Ready,
            email_from: None,
            email_code_hash: None,
            is_email_confirmed: false,
            stop_number: None,
            stop_until: None,
            stopped_at: None,
            backup: None,
            backup_asked_at: None,
            is_files_complete: false,
            let_go_owed: false,
            backup_seconds: None,
            trial_seconds: None,
            files: 0,
            bytes: 0,
            phases,
            report: None,
            fault: None,
            tries: 0,
            email_code_tries: 0,
            last_seen_at: now,
            turn: 0,
        }
    }

    pub fn version(&self) -> u8 {
        self.v
    }

    /// Starts a rehearsal. `code_hash` is the hash of what the test email will carry.
    pub fn rehearse(
        &self,
        email_from: Option<String>,
        code_hash: Option<String>,
        now: Timestamp,
    ) -> Result<Self, No> {
        match self.state {
            NewState::Ready | NewState::Rehearsed => {}
            NewState::Rehearsing | NewState::Going | NewState::Copying | NewState::Arrived => {
                return Err(No::Over);
            }
        }
        let mut phases = self.phases.clone();
        phases.note(NewState::Rehearsing, now);
        Ok(Self {
            state: NewState::Rehearsing,
            email_from,
            email_code_hash: code_hash,
            is_email_confirmed: false,
            report: None,
            fault: None,
            backup: None,
            backup_asked_at: None,
            is_files_complete: false,
            backup_seconds: None,
            trial_seconds: None,
            tries: 0,
            email_code_tries: 0,
            phases,
            last_seen_at: now,
            turn: self.turn.saturating_add(1),
            ..self.clone()
        })
    }

    pub fn rehearsed(&self, report: MoveReport, now: Timestamp) -> Result<Self, No> {
        if self.state != NewState::Rehearsing {
            return Err(No::NotThere);
        }
        let mut phases = self.phases.clone();
        phases.note(NewState::Rehearsed, now);
        Ok(Self {
            state: NewState::Rehearsed,
            report: Some(report),
            backup_asked_at: None,
            is_files_complete: false,
            fault: None,
            tries: 0,
            phases,
            last_seen_at: now,
            ..self.clone()
        })
    }

    /// The code in the test email was typed back.
    pub fn confirm_email(&self, code_hash: &str, now: Timestamp) -> Result<Self, No> {
        if !matches!(
            self.state,
            NewState::Ready | NewState::Rehearsing | NewState::Rehearsed
        ) {
            return Err(No::Over);
        }
        let Some(expected) = &self.email_code_hash else {
            return if self.email_from.is_none() {
                Ok(self.clone())
            } else {
                Err(No::WrongPlace)
            };
        };
        if !same(expected.as_bytes(), code_hash.as_bytes()) {
            return Err(No::WrongPlace);
        }
        Ok(Self {
            is_email_confirmed: true,
            last_seen_at: now,
            ..self.clone()
        })
    }

    /// One more wrong code was typed for the test email of this rehearsal.
    #[must_use]
    pub fn note_wrong_email_code(&self, now: Timestamp) -> Self {
        Self {
            email_code_tries: self.email_code_tries.saturating_add(1),
            last_seen_at: now,
            ..self.clone()
        }
    }

    /// Needs a rehearsal that compared equal, and a confirmed email or none.
    pub fn go(&self, number: String, now: Timestamp) -> Result<Self, No> {
        if self.state != NewState::Rehearsed {
            return Err(No::Over);
        }
        if !self.report.as_ref().is_some_and(|report| report.is_equal) {
            return Err(No::NotThere);
        }
        if self.email_from.is_some() && !self.is_email_confirmed {
            return Err(No::WrongPlace);
        }
        let mut phases = self.phases.clone();
        phases.note(NewState::Going, now);
        Ok(Self {
            state: NewState::Going,
            stop_number: Some(number),
            stop_until: None,
            stopped_at: None,
            backup: None,
            backup_asked_at: None,
            is_files_complete: false,
            backup_seconds: None,
            trial_seconds: None,
            fault: None,
            tries: 0,
            phases,
            last_seen_at: now,
            turn: self.turn.saturating_add(1),
            ..self.clone()
        })
    }

    /// The old instance stopped.
    pub fn stopped(&self, now: Timestamp) -> Result<Self, No> {
        if self.state != NewState::Going {
            return Err(No::NotThere);
        }
        let mut phases = self.phases.clone();
        phases.note(NewState::Copying, now);
        Ok(Self {
            state: NewState::Copying,
            backup: None,
            backup_asked_at: None,
            is_files_complete: false,
            backup_seconds: None,
            trial_seconds: None,
            fault: None,
            tries: 0,
            phases,
            last_seen_at: now,
            ..self.clone()
        })
    }

    /// The last backup is restored and compares equal, and the files too.
    pub fn arrived(&self, backup: Id<Backup>, now: Timestamp) -> Result<Self, No> {
        if self.state != NewState::Copying {
            return Err(No::NotThere);
        }
        let mut phases = self.phases.clone();
        phases.note(NewState::Arrived, now);
        Ok(Self {
            state: NewState::Arrived,
            backup: Some(backup),
            backup_asked_at: None,
            is_files_complete: true,
            fault: None,
            tries: 0,
            phases,
            last_seen_at: now,
            ..self.clone()
        })
    }

    /// Whether there is a rehearsal that compared equal.
    pub fn is_good_report(&self) -> bool {
        self.report.as_ref().is_some_and(|report| report.is_equal)
    }

    /// Another try will not mend this. Back to the start or after a good rehearsal.
    pub fn failed(&self, fault: MoveFault, now: Timestamp) -> Result<Self, No> {
        let state = if self.is_good_report() {
            NewState::Rehearsed
        } else {
            NewState::Ready
        };
        Ok(Self {
            state,
            fault: Some(fault),
            tries: self.tries.saturating_add(1),
            stop_number: None,
            stop_until: None,
            stopped_at: None,
            backup: None,
            backup_asked_at: None,
            is_files_complete: false,
            backup_seconds: None,
            trial_seconds: None,
            last_seen_at: now,
            turn: self.turn.saturating_add(1),
            ..self.clone()
        })
    }

    /// Fails, and keeps the stop number and its hour while let-go is still owed. A move that never
    /// had a stop number owes no let-go.
    pub fn failed_owing(&self, fault: MoveFault, now: Timestamp) -> Result<Self, No> {
        let failed = self.failed(fault, now)?;
        if self.stop_number.is_none() {
            return Ok(Self {
                let_go_owed: false,
                ..failed
            });
        }
        Ok(Self {
            stop_number: self.stop_number.clone(),
            stop_until: self.stop_until,
            stopped_at: self.stopped_at,
            ..failed
        }
        .owing())
    }

    /// Whether this one may be saved over what is there now: it is of the same move, and nobody
    /// turned that meanwhile, or this one is the next turn. Each move seals its claim anew.
    pub fn may_follow(&self, stored: &Self) -> bool {
        stored.claim_sealed == self.claim_sealed
            && (stored.turn == self.turn || stored.turn.saturating_add(1) == self.turn)
    }

    /// Marks a sign of life at this time, which ends a row of failed tries.
    #[must_use]
    pub fn touched(&self, now: Timestamp) -> Self {
        Self {
            last_seen_at: now,
            tries: 0,
            ..self.clone()
        }
    }

    /// Says that `let_go` is still owed to the old side, if this move ever had a stop number.
    #[must_use]
    pub fn owing(mut self) -> Self {
        self.let_go_owed = self.stop_number.is_some();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Timestamp {
        "2027-01-05T14:00:00Z".parse().unwrap()
    }

    fn report(is_equal: bool) -> MoveReport {
        MoveReport {
            tables: Vec::new(),
            files: 3,
            bytes: 45,
            backup_seconds: 2,
            trial_seconds: 4,
            settings_not_travelling: vec!["EMAIL_FROM".to_owned()],
            passkey_only_people: 1,
            is_equal,
        }
    }

    fn side(state: NewState) -> NewSide {
        let ready = NewSide::begin(
            "https://old.example.com".to_owned(),
            "https://new.example.com".to_owned(),
            "sealed-claim".to_owned(),
            now(),
        );
        let rehearsing = ready.rehearse(None, None, now()).unwrap();
        let rehearsed = rehearsing.rehearsed(report(true), now()).unwrap();
        let going = rehearsed.go("stop-1".to_owned(), now()).unwrap();
        let copying = going.stopped(now()).unwrap();
        match state {
            NewState::Ready => ready,
            NewState::Rehearsing => rehearsing,
            NewState::Rehearsed => rehearsed,
            NewState::Going => going,
            NewState::Copying => copying,
            NewState::Arrived => copying.arrived(Id::example(1), now()).unwrap(),
        }
    }

    const STATES: [NewState; 6] = [
        NewState::Ready,
        NewState::Rehearsing,
        NewState::Rehearsed,
        NewState::Going,
        NewState::Copying,
        NewState::Arrived,
    ];

    fn all_sides() -> Vec<(NewState, NewSide)> {
        STATES
            .into_iter()
            .map(|state| (state, side(state)))
            .collect()
    }

    fn had_report(state: NewState) -> bool {
        matches!(
            state,
            NewState::Rehearsed | NewState::Going | NewState::Copying | NewState::Arrived
        )
    }

    #[test]
    fn rehearsal_events_work_in_every_state() {
        for (state, one) in all_sides() {
            let rehearse = one.rehearse(None, None, now());
            assert_eq!(
                rehearse.is_ok(),
                matches!(state, NewState::Ready | NewState::Rehearsed),
                "rehearse from {state:?}"
            );
            let rehearsed = one.rehearsed(report(true), now());
            assert_eq!(
                rehearsed.is_ok(),
                state == NewState::Rehearsing,
                "rehearsed from {state:?}"
            );
            let go = one.go("stop-2".to_owned(), now());
            assert_eq!(
                go.is_ok(),
                state == NewState::Rehearsed,
                "go from {state:?}"
            );
        }
    }

    #[test]
    fn moving_and_failing_work_in_every_state() {
        for (state, one) in all_sides() {
            let stopped = one.stopped(now());
            assert_eq!(
                stopped.is_ok(),
                state == NewState::Going,
                "stopped from {state:?}"
            );
            let arrived = one.arrived(Id::example(2), now());
            assert_eq!(
                arrived.is_ok(),
                state == NewState::Copying,
                "arrived from {state:?}"
            );
            let failed = one.failed(MoveFault::Refused, now()).unwrap();
            let expected = if had_report(state) {
                NewState::Rehearsed
            } else {
                NewState::Ready
            };
            assert_eq!(failed.state, expected, "failed from {state:?}");
            assert_eq!(failed.fault, Some(MoveFault::Refused));
            assert_eq!(failed.tries, 1);
        }
    }

    #[test]
    fn go_wants_a_good_rehearsal_and_a_confirmed_email_or_none() {
        let side = side(NewState::Ready);
        let rehearsed = side
            .rehearse(None, None, now())
            .unwrap()
            .rehearsed(report(false), now())
            .unwrap();
        assert_eq!(rehearsed.go("stop-1".to_owned(), now()), Err(No::NotThere));

        let with_email = side
            .rehearse(
                Some("studio@example.com".to_owned()),
                Some("hash".to_owned()),
                now(),
            )
            .unwrap()
            .rehearsed(report(true), now())
            .unwrap();
        assert_eq!(
            with_email.go("stop-1".to_owned(), now()),
            Err(No::WrongPlace)
        );
        assert_eq!(
            with_email.confirm_email("other", now()),
            Err(No::WrongPlace)
        );
        let confirmed = with_email.confirm_email("hash", now()).unwrap();
        assert!(confirmed.is_email_confirmed);
        assert!(confirmed.go("stop-1".to_owned(), now()).is_ok());

        let no_email = side
            .rehearse(None, None, now())
            .unwrap()
            .rehearsed(report(true), now())
            .unwrap();
        let going = no_email.go("stop-1".to_owned(), now()).unwrap();
        assert_eq!(going.stop_number.as_deref(), Some("stop-1"));
    }

    #[test]
    fn the_phases_and_the_version_stand_in_the_json() {
        let ready = side(NewState::Ready);
        assert_eq!(ready.version(), 1);
        let json = serde_json::to_value(&ready).unwrap();
        assert_eq!(json["v"], 1);
        assert!(json["phases"]["ready"].is_string());
        let arrived = side(NewState::Arrived);
        let json = serde_json::to_value(&arrived).unwrap();
        assert!(json["phases"]["arrived"].is_string());
        assert_eq!(json["state"], "arrived");
    }

    #[test]
    fn failing_keeps_the_stop_number_only_while_let_go_is_owed() {
        let going = side(NewState::Going);
        let owing = going.failed_owing(MoveFault::CalledOff, now()).unwrap();
        assert!(owing.let_go_owed);
        assert_eq!(owing.stop_number.as_deref(), Some("stop-1"));
        assert_eq!(owing.stop_until, going.stop_until);
        assert_eq!(
            going
                .failed(MoveFault::CalledOff, now())
                .unwrap()
                .stop_number,
            None
        );
        let never = side(NewState::Ready).owing();
        assert!(!never.let_go_owed);
        assert_eq!(never.stop_number, None);
    }
}
