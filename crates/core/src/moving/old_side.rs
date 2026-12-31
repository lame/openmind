//! The old instance: where its ticket stands, and what it must be asked to do next.

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{Id, Person};
use crate::keys::same;
use crate::sign_in::after;

/// A ticket that nobody takes ends after this.
pub const TICKET_LASTS: SignedDuration = SignedDuration::from_hours(7 * 24);
/// A claim that was taken and not used ends after this.
pub const CLAIM_LASTS: SignedDuration = SignedDuration::from_hours(30 * 24);
/// The old instance goes on by itself after this without give-over.
pub const STOP_LASTS: SignedDuration = SignedDuration::from_hours(1);
/// How many stop numbers that ended are kept.
pub const MOST_ENDED_STOPS: usize = 20;

const VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OldState {
    Open,
    Taken,
    Stopping,
    Stopped,
    Moved,
}

impl OldState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Taken => "taken",
            Self::Stopping => "stopping",
            Self::Stopped => "stopped",
            Self::Moved => "moved",
        }
    }
}

/// Why the old instance said no.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    /// There is no such ticket, or it is not at the point that was asked for.
    NotThere,
    /// Someone else took it, or another stop has it.
    Taken,
    /// The ticket was ended, or its time is over.
    Over,
    /// Another address took it, or the stop number is not this one.
    WrongPlace,
    /// That stop number already ended.
    StopEnded,
    /// The hour after the stop is over.
    TooLate,
    /// Work has not finished stopping yet.
    NotStopped,
    /// The backup began before the instance stopped.
    BackupTooOld,
    /// It already gave over.
    Moved,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OldSide {
    v: u8,
    pub state: OldState,
    pub take_hash: String,
    /// Gone once the claim was first used.
    pub sealed_root: Option<String>,
    pub made_by: Id<Person>,
    pub made_at: Timestamp,
    /// This instance's own address, for the question that it asks the new side.
    #[serde(default)]
    pub address: String,
    pub taken_by: Option<String>,
    pub claim_hash: Option<String>,
    pub taken_at: Option<Timestamp>,
    pub claim_used: bool,
    pub stop_number: Option<String>,
    pub stop_until: Option<Timestamp>,
    pub stopped_at: Option<Timestamp>,
    pub ended_stops: Vec<String>,
    pub moved_at: Option<Timestamp>,
    /// When this side gave over the "no"s that it kept, and with it the work of passing them on.
    #[serde(default)]
    pub noes_given_at: Option<Timestamp>,
    pub heard_live: bool,
}

fn expiry(at: Timestamp, time: SignedDuration) -> Timestamp {
    after(at, time)
}

fn push_ended(ended: &mut Vec<String>, number: String) {
    ended.retain(|one| *one != number);
    ended.push(number);
    while ended.len() > MOST_ENDED_STOPS {
        ended.remove(0);
    }
}

impl OldSide {
    /// Makes a ticket. One that was open or taken before ends here.
    pub fn make(
        previous: Option<&Self>,
        take_hash: String,
        sealed_root: String,
        made_by: Id<Person>,
        now: Timestamp,
    ) -> Result<Self, No> {
        if let Some(before) = previous {
            match before.state {
                OldState::Open | OldState::Taken => {}
                OldState::Stopping | OldState::Stopped => return Err(No::Over),
                OldState::Moved => return Err(No::Moved),
            }
        }
        Ok(Self {
            v: VERSION,
            state: OldState::Open,
            take_hash,
            sealed_root: Some(sealed_root),
            made_by,
            made_at: now,
            address: String::new(),
            taken_by: None,
            claim_hash: None,
            taken_at: None,
            claim_used: false,
            stop_number: None,
            stop_until: None,
            stopped_at: None,
            ended_stops: Vec::new(),
            moved_at: None,
            noes_given_at: None,
            heard_live: false,
        })
    }

    /// Reads the version that is on disk. A newer one is not ours.
    pub fn version(&self) -> u8 {
        self.v
    }

    fn is_ticket_over(&self, now: Timestamp) -> bool {
        self.state == OldState::Open && now >= expiry(self.made_at, TICKET_LASTS)
    }

    fn is_claim_over(&self, now: Timestamp) -> bool {
        // A stop ends by its own hour, never in the middle of it.
        matches!(self.state, OldState::Open | OldState::Taken)
            && self
                .taken_at
                .is_some_and(|at| now >= expiry(at, CLAIM_LASTS))
    }

    pub fn take(
        &self,
        hash: &str,
        origin: &str,
        claim_hash: &str,
        now: Timestamp,
    ) -> Result<Self, No> {
        if self.is_ticket_over(now) || self.is_claim_over(now) {
            return Err(No::Over);
        }
        match self.state {
            OldState::Open => {
                if !same(hash.as_bytes(), self.take_hash.as_bytes()) {
                    return Err(No::NotThere);
                }
                Ok(Self {
                    state: OldState::Taken,
                    taken_by: Some(origin.to_owned()),
                    claim_hash: Some(claim_hash.to_owned()),
                    taken_at: Some(now),
                    claim_used: false,
                    ..self.clone()
                })
            }
            OldState::Taken => {
                if self.claim_used {
                    return Err(No::Taken);
                }
                if !same(hash.as_bytes(), self.take_hash.as_bytes()) {
                    return Err(No::NotThere);
                }
                if self.taken_by.as_deref() != Some(origin) {
                    return Err(No::WrongPlace);
                }
                Ok(Self {
                    claim_hash: Some(claim_hash.to_owned()),
                    ..self.clone()
                })
            }
            OldState::Stopping | OldState::Stopped => Err(No::Over),
            OldState::Moved => Err(No::Moved),
        }
    }

    /// With the first use the ticket is worth nothing any more, and the sealed key goes.
    pub fn use_claim(&self, _now: Timestamp) -> Result<Self, No> {
        match self.state {
            OldState::Open => Err(No::NotThere),
            OldState::Taken | OldState::Stopping | OldState::Stopped => {
                if self.claim_used {
                    return Ok(self.clone());
                }
                Ok(Self {
                    claim_used: true,
                    sealed_root: None,
                    ..self.clone()
                })
            }
            OldState::Moved => Ok(self.clone()),
        }
    }

    /// The same number again gets the same answer and does not move the hour.
    pub fn stop(&self, number: &str, now: Timestamp) -> Result<Self, No> {
        if self.ended_stops.iter().any(|one| one == number) {
            return Err(No::StopEnded);
        }
        match self.state {
            OldState::Open => Err(No::NotThere),
            OldState::Taken => Ok(Self {
                state: OldState::Stopping,
                stop_number: Some(number.to_owned()),
                stop_until: Some(after(now, STOP_LASTS)),
                stopped_at: None,
                ..self.clone()
            }),
            OldState::Stopping | OldState::Stopped => {
                if self.stop_number.as_deref() == Some(number) {
                    Ok(self.clone())
                } else {
                    Err(No::Taken)
                }
            }
            OldState::Moved => Err(No::Moved),
        }
    }

    /// Nothing runs any more.
    pub fn drained(&self, now: Timestamp) -> Result<Self, No> {
        match self.state {
            OldState::Stopping => Ok(Self {
                state: OldState::Stopped,
                stopped_at: Some(now),
                ..self.clone()
            }),
            OldState::Stopped => Ok(self.clone()),
            OldState::Moved => Err(No::Moved),
            OldState::Open | OldState::Taken => Err(No::NotThere),
        }
    }

    /// Goes on as before. The stop number is ended for good.
    pub fn let_go(&self, number: &str, _now: Timestamp) -> Result<Self, No> {
        let ended = |number: &str| {
            let mut ended = self.ended_stops.clone();
            push_ended(&mut ended, number.to_owned());
            ended
        };
        match self.state {
            OldState::Stopping | OldState::Stopped => {
                let ended = ended(number);
                if self.stop_number.as_deref() == Some(number) {
                    Ok(Self {
                        state: OldState::Taken,
                        stop_number: None,
                        stop_until: None,
                        stopped_at: None,
                        ended_stops: ended,
                        ..self.clone()
                    })
                } else {
                    Ok(Self {
                        ended_stops: ended,
                        ..self.clone()
                    })
                }
            }
            OldState::Taken => Ok(Self {
                ended_stops: ended(number),
                ..self.clone()
            }),
            OldState::Moved => Err(No::Moved),
            OldState::Open => Err(No::NotThere),
        }
    }

    /// The last step. It names this stop and a backup that began after the stop.
    pub fn give_over(
        &self,
        number: &str,
        backup_began_at: Timestamp,
        now: Timestamp,
    ) -> Result<Self, No> {
        if self.state == OldState::Moved {
            return if self.stop_number.as_deref() == Some(number) {
                Ok(self.clone())
            } else {
                Err(No::Moved)
            };
        }
        if self.ended_stops.iter().any(|one| one == number) {
            return Err(No::StopEnded);
        }
        if self.state != OldState::Stopped {
            return Err(if self.state == OldState::Stopping {
                No::NotStopped
            } else {
                No::NotThere
            });
        }
        if self.stop_number.as_deref() != Some(number) {
            return Err(No::WrongPlace);
        }
        if self.stop_until.is_some_and(|until| now >= until) {
            return Err(No::TooLate);
        }
        let Some(stopped_at) = self.stopped_at else {
            return Err(No::NotStopped);
        };
        if backup_began_at < stopped_at {
            return Err(No::BackupTooOld);
        }
        Ok(Self {
            state: OldState::Moved,
            moved_at: Some(now),
            noes_given_at: Some(now),
            heard_live: false,
            ..self.clone()
        })
    }

    /// The hour passed and the new side proved that it works.
    pub fn moved_by_itself(&self, now: Timestamp) -> Result<Self, No> {
        match self.state {
            OldState::Stopping | OldState::Stopped => {
                if self.stop_until.is_none_or(|until| now < until) {
                    return Err(No::NotThere);
                }
                Ok(Self {
                    state: OldState::Moved,
                    moved_at: Some(now),
                    noes_given_at: None,
                    heard_live: false,
                    ..self.clone()
                })
            }
            OldState::Moved => Ok(self.clone()),
            OldState::Open | OldState::Taken => Err(No::NotThere),
        }
    }

    /// The new instance works, so this one may be deleted.
    pub fn heard_live(&self, _now: Timestamp) -> Result<Self, No> {
        match self.state {
            OldState::Moved => Ok(Self {
                heard_live: true,
                ..self.clone()
            }),
            OldState::Open | OldState::Taken | OldState::Stopping | OldState::Stopped => {
                Err(No::NotThere)
            }
        }
    }

    /// The owner ends the ticket, until the old instance stops.
    pub fn end(&self, _now: Timestamp) -> Result<Option<Self>, No> {
        match self.state {
            OldState::Open | OldState::Taken => Ok(None),
            OldState::Stopping | OldState::Stopped => Err(No::Over),
            OldState::Moved => Err(No::Moved),
        }
    }

    /// The passing of time: an untaken ticket, a claim, and the hour after a stop.
    pub fn settle(&self, now: Timestamp) -> Result<Option<Self>, No> {
        if self.state == OldState::Moved {
            return Ok(Some(self.clone()));
        }
        if self.is_ticket_over(now) || self.is_claim_over(now) {
            return Ok(None);
        }
        let hours_passed = matches!(self.state, OldState::Stopping | OldState::Stopped)
            && self.stop_until.is_some_and(|until| now >= until);
        if hours_passed {
            let mut ended = self.ended_stops.clone();
            if let Some(number) = &self.stop_number {
                push_ended(&mut ended, number.clone());
            }
            return Ok(Some(Self {
                state: OldState::Taken,
                stop_number: None,
                stop_until: None,
                stopped_at: None,
                ended_stops: ended,
                ..self.clone()
            }));
        }
        Ok(Some(self.clone()))
    }

    /// Stopping, stopped or moved: the studio does no work.
    pub fn is_shut(&self) -> bool {
        matches!(
            self.state,
            OldState::Stopping | OldState::Stopped | OldState::Moved
        )
    }

    /// Not while it stops, and not after it gave over until the new one said that it works.
    pub fn may_be_deleted(&self) -> bool {
        match self.state {
            OldState::Open | OldState::Taken => true,
            OldState::Stopping | OldState::Stopped => false,
            OldState::Moved => self.heard_live,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Timestamp {
        "2027-01-05T14:00:00Z".parse().unwrap()
    }

    fn after_minutes(time: Timestamp, minutes: i64) -> Timestamp {
        time.checked_add(SignedDuration::from_mins(minutes))
            .unwrap()
    }

    fn open() -> OldSide {
        let side = OldSide::make(
            None,
            "take-hash".to_owned(),
            "sealed".to_owned(),
            Id::example(1),
            now(),
        )
        .unwrap();
        assert_eq!(side.version(), 1);
        side
    }

    fn taken() -> OldSide {
        open()
            .take("take-hash", "https://new.example.com", "claim", now())
            .unwrap()
    }

    fn stopping() -> OldSide {
        taken().stop("stop-1", now()).unwrap()
    }

    fn stopped() -> OldSide {
        stopping().drained(after_minutes(now(), 1)).unwrap()
    }

    fn moved() -> OldSide {
        stopped()
            .give_over("stop-1", after_minutes(now(), 1), after_minutes(now(), 2))
            .unwrap()
    }

    #[test]
    fn the_ticket_json_keeps_its_version_and_unknown_fields_are_refused() {
        let json = serde_json::to_value(open()).unwrap();
        assert_eq!(json.get("v"), Some(&serde_json::json!(1)));
        let mut extra = json.clone();
        extra["more"] = serde_json::json!(true);
        assert!(serde_json::from_value::<OldSide>(extra).is_err());
        let read: OldSide = serde_json::from_value(json).unwrap();
        assert_eq!(read.state, OldState::Open);
    }

    fn all_sides() -> [(OldState, OldSide); 5] {
        [
            (OldState::Open, open()),
            (OldState::Taken, taken()),
            (OldState::Stopping, stopping()),
            (OldState::Stopped, stopped()),
            (OldState::Moved, moved()),
        ]
    }

    #[test]
    fn make_take_and_end_work_in_every_state() {
        for (state, side) in all_sides() {
            let made = OldSide::make(
                Some(&side),
                "other".to_owned(),
                "sealed".to_owned(),
                Id::example(2),
                now(),
            );
            let wants_new = matches!(state, OldState::Open | OldState::Taken);
            assert_eq!(made.is_ok(), wants_new, "make from {state:?}");

            let taken_now = side.take("take-hash", "https://new.example.com", "c2", now());
            assert_eq!(
                taken_now.is_ok(),
                matches!(state, OldState::Open | OldState::Taken),
                "take from {state:?}"
            );

            let used = side.use_claim(now());
            assert_eq!(
                used.is_ok(),
                state != OldState::Open,
                "use_claim from {state:?}"
            );

            let ended = side.end(now());
            assert_eq!(
                ended.is_ok(),
                matches!(state, OldState::Open | OldState::Taken),
                "end from {state:?}"
            );
        }
    }

    #[test]
    fn stopping_draining_and_letting_go_work_in_every_state() {
        for (state, side) in all_sides() {
            let stopped_now = side.stop("stop-1", now());
            assert_eq!(
                stopped_now.is_ok(),
                matches!(
                    state,
                    OldState::Taken | OldState::Stopping | OldState::Stopped
                ),
                "stop from {state:?}"
            );

            let drained_now = side.drained(now());
            assert_eq!(
                drained_now.is_ok(),
                matches!(state, OldState::Stopping | OldState::Stopped),
                "drained from {state:?}"
            );

            let let_go_now = side.let_go("stop-1", now());
            assert_eq!(
                let_go_now.is_ok(),
                matches!(
                    state,
                    OldState::Taken | OldState::Stopping | OldState::Stopped
                ),
                "let_go from {state:?}"
            );
        }
    }

    #[test]
    fn giving_over_hearing_live_and_settling_work_in_every_state() {
        let stopped_at = after_minutes(now(), 1);
        let give_at = after_minutes(now(), 2);
        for (state, side) in all_sides() {
            let gave = side.give_over("stop-1", stopped_at, give_at);
            assert_eq!(
                gave.is_ok(),
                matches!(state, OldState::Stopped | OldState::Moved),
                "give_over from {state:?}"
            );

            let heard = side.heard_live(now());
            assert_eq!(
                heard.is_ok(),
                state == OldState::Moved,
                "heard_live from {state:?}"
            );

            let settled = side.settle(now()).unwrap().unwrap();
            assert_eq!(settled.state, state, "settle from {state:?}");
        }
    }

    #[test]
    fn a_lost_answer_of_give_over_is_answered_again_with_the_same_stop() {
        let side = moved();
        assert_eq!(
            side.give_over("stop-1", after_minutes(now(), 1), after_minutes(now(), 3)),
            Ok(side.clone())
        );
        assert_eq!(
            side.give_over("stop-2", after_minutes(now(), 1), after_minutes(now(), 3)),
            Err(No::Moved)
        );
        assert_eq!(side.use_claim(now()), Ok(side));
    }

    #[test]
    fn the_late_give_over_and_the_hour_are_refused() {
        let side = stopped();
        let stopped_at = after_minutes(now(), 1);
        // Before it stopped nothing is handed over.
        assert_eq!(
            stopping().give_over("stop-1", stopped_at, after_minutes(now(), 2)),
            Err(No::NotStopped)
        );
        // A backup from before it stopped is too old.
        assert_eq!(
            side.give_over("stop-1", now(), after_minutes(now(), 2)),
            Err(No::BackupTooOld)
        );
        // Right at the hour, the old one goes on by itself.
        let hour = after_minutes(now(), 60);
        assert_eq!(side.give_over("stop-1", stopped_at, hour), Err(No::TooLate));
        let gone = side.settle(hour).unwrap().unwrap();
        assert_eq!(gone.state, OldState::Taken);
        assert_eq!(gone.ended_stops, ["stop-1"]);
        // A late give-over of the stop that ended is refused.
        assert_eq!(
            gone.give_over("stop-1", stopped_at, after_minutes(now(), 61)),
            Err(No::StopEnded)
        );
    }

    #[test]
    fn a_stop_number_can_be_repeated_and_an_ended_one_cannot() {
        let first = taken().stop("stop-1", now()).unwrap();
        let again = first.stop("stop-1", after_minutes(now(), 5)).unwrap();
        assert_eq!(again, first);
        assert_eq!(first.stop_until, Some(after_minutes(now(), 60)));
        assert_eq!(first.stop("stop-2", now()), Err(No::Taken));

        let let_go = first.let_go("stop-1", now()).unwrap();
        assert_eq!(let_go.state, OldState::Taken);
        assert_eq!(let_go.ended_stops, ["stop-1"]);
        assert_eq!(let_go.stop("stop-1", now()), Err(No::StopEnded));
        let next = let_go.stop("stop-2", now()).unwrap();
        assert_eq!(next.stop_number.as_deref(), Some("stop-2"));
    }

    #[test]
    fn let_go_for_another_number_only_ends_that_number() {
        let stopping = stopping();
        let other = stopping.let_go("stop-2", now()).unwrap();
        assert_eq!(other.state, OldState::Stopping);
        assert_eq!(other.stop_number.as_deref(), Some("stop-1"));
        assert_eq!(other.ended_stops, ["stop-2"]);
        assert_eq!(other.stop("stop-2", now()), Err(No::StopEnded));

        let stopped = stopped();
        let other = stopped.let_go("stop-2", now()).unwrap();
        assert_eq!(other.state, OldState::Stopped);
        assert_eq!(other.ended_stops, ["stop-2"]);
    }

    #[test]
    fn let_go_ends_the_number_on_a_taken_side_and_refuses_the_others() {
        let taken_now = taken().let_go("stop-1", now()).unwrap();
        assert_eq!(taken_now.state, OldState::Taken);
        assert_eq!(taken_now.ended_stops, ["stop-1"]);
        assert_eq!(taken_now.stop("stop-1", now()), Err(No::StopEnded));

        assert_eq!(open().let_go("stop-1", now()), Err(No::NotThere));
        assert_eq!(moved().let_go("stop-1", now()), Err(No::Moved));
    }

    #[test]
    fn giving_over_keeps_the_noes_given_but_the_hour_gives_none() {
        let gave = moved();
        assert_eq!(gave.noes_given_at, Some(after_minutes(now(), 2)));
        let itself = stopped().moved_by_itself(after_minutes(now(), 60)).unwrap();
        assert_eq!(itself.state, OldState::Moved);
        assert_eq!(itself.noes_given_at, None);
        let again = gave
            .give_over("stop-1", after_minutes(now(), 1), after_minutes(now(), 3))
            .unwrap();
        assert_eq!(again.noes_given_at, gave.noes_given_at);
    }

    #[test]
    fn a_ticket_and_a_claim_end_after_their_days_and_moved_never_ends() {
        let open = open();
        let day6 = after_minutes(now(), 6 * 24 * 60);
        assert!(open.settle(day6).unwrap().is_some());
        assert!(open.settle(after_minutes(day6, 24 * 60)).unwrap().is_none());

        let taken = taken();
        let day29 = after_minutes(now(), 29 * 24 * 60);
        assert!(taken.settle(day29).unwrap().is_some());
        assert!(
            taken
                .settle(after_minutes(day29, 24 * 60))
                .unwrap()
                .is_none()
        );

        let moved = moved();
        let much_later = after_minutes(now(), 400 * 24 * 60);
        assert_eq!(moved.settle(much_later).unwrap(), Some(moved));
    }

    #[test]
    fn the_owner_ends_it_only_until_it_stops() {
        assert_eq!(open().end(now()), Ok(None));
        assert_eq!(taken().end(now()), Ok(None));
        assert_eq!(stopping().end(now()), Err(No::Over));
        assert_eq!(stopped().end(now()), Err(No::Over));
        assert_eq!(moved().end(now()), Err(No::Moved));
    }

    #[test]
    fn the_sealed_key_goes_with_the_first_use_of_the_claim() {
        let before = taken();
        assert!(before.sealed_root.is_some());
        assert_eq!(
            before
                .take("take-hash", "https://new.example.com", "c2", now())
                .unwrap()
                .claim_hash
                .as_deref(),
            Some("c2")
        );
        let used = before.use_claim(now()).unwrap();
        assert_eq!(used.sealed_root, None);
        assert_eq!(
            used.take("take-hash", "https://new.example.com", "c3", now()),
            Err(No::Taken)
        );
        assert_eq!(
            before.take("take-hash", "https://other.example.com", "c3", now()),
            Err(No::WrongPlace)
        );
    }

    #[test]
    fn it_is_shut_while_stopping_and_until_live_is_heard() {
        assert!(!open().is_shut() && open().may_be_deleted());
        assert!(!taken().is_shut() && taken().may_be_deleted());
        assert!(stopping().is_shut() && !stopping().may_be_deleted());
        assert!(stopped().is_shut() && !stopped().may_be_deleted());
        assert!(moved().is_shut() && !moved().may_be_deleted());
        let told = moved().heard_live(now()).unwrap();
        assert!(told.heard_live && told.may_be_deleted());
    }

    #[test]
    fn settle_never_leaves_moved() {
        use proptest::prelude::*;
        proptest!(|(minutes in 0_i64..10_000_000)| {
            let side = moved();
            let at = after_minutes(now(), minutes);
            let settled = side.settle(at).unwrap().unwrap();
            prop_assert_eq!(settled.state, OldState::Moved);
            prop_assert_eq!(settled, side.clone());
        });
    }

    #[test]
    fn only_the_newest_twenty_ended_stops_are_kept() {
        let mut side = taken();
        for number in 0..25 {
            let stop = format!("stop-{number}");
            side = side
                .stop(&stop, now())
                .unwrap()
                .let_go(&stop, now())
                .unwrap();
        }
        assert_eq!(side.ended_stops.len(), MOST_ENDED_STOPS);
        assert_eq!(side.ended_stops[0], "stop-5");
        assert_eq!(side.ended_stops[MOST_ENDED_STOPS - 1], "stop-24");
    }
}
