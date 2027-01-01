//! Notices when cards, emails or texts do not work, because the service behind them gives no good
//! answer. Then it is left alone for a while, people are told, and all that waited goes at once when
//! it works again: docs/design/34-outages.md.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::outages::{Outage, Outages, Stopped};
use openmind_core::access::{Actor, ApiScope, Need, OwnWork};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{EffectResult, Lanes, TroubleRow};
use openmind_ports::repos::{DomainEvent, Repos};
use openmind_ports::service::{FaultKind, ServiceFault};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Facts, Query, Stop};

/// One can be chance. From so many in a row on, people are told.
const FAULTS: u32 = 2;
const FIRST_REST: SignedDuration = SignedDuration::from_secs(10);
/// What waits is tried again at least so often, so that we hear soon when the service is back.
pub const LONGEST_REST: SignedDuration = SignedDuration::from_mins(1);
/// Nothing was sent for so long, so nobody knows whether it still does not work.
const SAYS_NOTHING_AFTER: SignedDuration = SignedDuration::from_mins(15);

/// What a try tells of the service behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Says {
    Works,
    Fails,
    /// It was not asked, or it is about us and not about the service.
    Nothing,
}

/// A lost answer about a marketing email can cost someone that email, so those wait longer each time.
pub fn may_hurry(lanes: Lanes) -> bool {
    lanes.is_one_service() && lanes != Lanes::Marketing
}

/// No good answer, or none at all. A clear no tells nothing: it can be our own, for want of a key.
pub fn fails(fault: &ServiceFault) -> bool {
    match fault.kind {
        FaultKind::Down | FaultKind::RateLimited => !fault.is_about_one(),
        FaultKind::SignIn | FaultKind::Refused | FaultKind::NotFound | FaultKind::ChangedFormat => {
            false
        }
    }
}

impl Says {
    pub fn of(result: &EffectResult) -> Self {
        match result {
            EffectResult::Done => Self::Works,
            EffectResult::Dropped => Self::Nothing,
            EffectResult::TryAgain { fault, .. }
            | EffectResult::Replaced(fault)
            | EffectResult::NeedsPerson(fault)
            | EffectResult::Failed(fault) => {
                if fails(fault) {
                    Self::Fails
                } else {
                    Self::Nothing
                }
            }
        }
    }

    /// Of several at once. One that went well is enough to know that it works.
    pub fn of_all(all: &[Self]) -> Self {
        [Self::Works, Self::Fails]
            .into_iter()
            .find(|says| all.contains(says))
            .unwrap_or(Self::Nothing)
    }
}

fn rest(faults: u32) -> SignedDuration {
    let Some(more) = faults.checked_sub(FAULTS) else {
        return SignedDuration::ZERO;
    };
    let times = 1_i32.checked_shl(more.min(8)).unwrap_or(1);
    FIRST_REST.saturating_mul(times).min(LONGEST_REST)
}

/// Keeps what the last tries told.
pub fn note(
    (lanes, says): (Lanes, Says),
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<(), DbFault> {
    if !lanes.is_one_service() || says == Says::Nothing {
        return Ok(());
    }
    let before = repos.effects().trouble(lanes)?;
    if says == Says::Works {
        if lanes == Lanes::Mail {
            repos.effects().mail_works(now)?;
        }
        let Some(before) = before else {
            return Ok(());
        };
        repos.effects().set_trouble(lanes, None)?;
        if before.faults_in_a_row >= FAULTS {
            if may_hurry(lanes) {
                repos.effects().hurry_lanes(lanes, now)?;
            }
            tell(lanes, true, repos, now)?;
        }
        return Ok(());
    }
    // What was last tried so long ago is another outage.
    let before = before.filter(|before| is_fresh(before, now));
    let faults = before.map_or(0, |before| before.faults_in_a_row);
    let faults_in_a_row = faults.saturating_add(1);
    let trouble = TroubleRow {
        since: before.map_or(now, |before| before.since),
        last_at: now,
        faults_in_a_row,
        rests_until: after(now, rest(faults_in_a_row)),
    };
    repos.effects().set_trouble(lanes, Some(&trouble))?;
    if faults_in_a_row == FAULTS {
        tell(lanes, false, repos, now)?;
    }
    Ok(())
}

/// Whoever works here sees it on the screen that is open.
fn tell(lanes: Lanes, is_over: bool, repos: &dyn Repos, now: Timestamp) -> Result<(), DbFault> {
    let event = DomainEvent::OutageChanged {
        lanes: lanes.as_str(),
        is_over,
    };
    repos
        .events()
        .add(&event, &Actor::Job(OwnWork::TimedJobs), now)
}

fn is_fresh(row: &TroubleRow, now: Timestamp) -> bool {
    now < after(row.last_at, SAYS_NOTHING_AFTER)
}

/// Since when people are to be told, if they are.
fn down_since(
    lanes: Lanes,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<Timestamp>, DbFault> {
    let trouble = repos.effects().trouble(lanes)?;
    let is_now = |row: &TroubleRow| row.faults_in_a_row >= FAULTS && is_fresh(row, now);
    Ok(trouble.filter(is_now).map(|row| row.since))
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetOutages {}

impl Query for GetOutages {
    type Answer = Outages;
    const FACTS: Facts = Facts {
        name: "get_outages",
        path: "/api/v1/outages",
        title: "What does not work now",
        description: "Which of cards, emails and texts do not work at the moment, because the service behind them gives no good answer, and since when. Empty when all is well. Booking, and paying with a pass or credit, go on. What was to be sent goes out by itself once the service is back.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Outages, Stop> {
        let mut items = Vec::new();
        for (what, lanes) in [
            (Stopped::Cards, Lanes::Cards),
            (Stopped::Emails, Lanes::Mail),
            (Stopped::Texts, Lanes::Texts),
        ] {
            if let Some(since) = down_since(lanes, repos, ask.now)? {
                items.push(Outage { what, since });
            }
        }
        Ok(Outages { items })
    }
}
