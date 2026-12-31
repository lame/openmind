//! In which order companies get a release: our own test company, then rings 1 to 3.

use jiff::{SignedDuration, Timestamp};
use serde::Serialize;

use crate::book::{Candidate, Channel, InstanceState, Standing, may_begin};
use crate::operation::{Kind, Release};
use crate::run::Door;
use crate::words::words;

/// Healthy numbers for this long let the next ring begin.
const WATCHED_FOR: SignedDuration = SignedDuration::from_hours(24);
const LAST_RING: u8 = 3;
const MAX_AT_ONCE: u32 = 6;

/// How the companies of a ring are with the release.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ring {
    pub companies: u32,
    /// Run it, and are healthy.
    pub well: u32,
    /// Went back, or are not healthy.
    pub ill: u32,
    /// When the last of them got it.
    pub since: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Its companies may get it now.
    Ring(u8),
    Wait,
    /// Nobody else gets it until a person has looked.
    Stop,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RolloutState {
    Running,
    Stopped,
    Done,
}

words! {
    RolloutState {
        Running = "running",
        Stopped = "stopped",
        Done = "done",
    }; read
}

/// What is known of a running rollout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rollout {
    pub release: Release,
    pub ring: u8,
    pub state: RolloutState,
    pub begun_at: Timestamp,
    pub counts_from: Timestamp,
    pub is_security: bool,
    pub upgrades_from: Release,
    pub running_operations: u32,
}

/// What is known of its health when a rollout looks at a company.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HealthView {
    pub is_well: bool,
    pub looked_at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Made,
    Upgraded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holding {
    None,
    RolledBack,
    LeftOut,
}

/// One company, as the rollout sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Company {
    pub instance_id: String,
    pub number: u32,
    pub ring: u8,
    pub state: InstanceState,
    pub door: Door,
    pub release: Option<Release>,
    pub is_busy: bool,
    pub health: Option<HealthView>,
    pub bring_end: Option<Timestamp>,
    pub origin: Origin,
    pub failed_to_release: bool,
    pub holding: Holding,
    /// The old side of a move is stopping or stopped, so it is not upgraded now.
    pub is_stopping: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LeftBehindReason {
    TooOld,
    RolledBack,
    LeftOut,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HeldBack {
    pub instance_id: String,
    pub reason: LeftBehindReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub next: Next,
    pub ring: Ring,
    pub upgrades: Vec<String>,
    pub left_behind: Vec<HeldBack>,
}

fn held_back(company: &Company, rollout: &Rollout) -> Option<LeftBehindReason> {
    if company.state != InstanceState::Running {
        return None;
    }
    let release = company.release.as_ref()?;
    if company.holding == Holding::LeftOut {
        return Some(LeftBehindReason::LeftOut);
    }
    if release >= &rollout.release {
        return None;
    }
    if release < &rollout.upgrades_from {
        return Some(LeftBehindReason::TooOld);
    }
    if company.holding == Holding::RolledBack {
        return Some(LeftBehindReason::RolledBack);
    }
    None
}

/// The running companies the rollout leaves out, with why.
pub fn left_behind(rollout: &Rollout, companies: &[Company]) -> Vec<HeldBack> {
    companies
        .iter()
        .filter_map(|company| {
            held_back(company, rollout).map(|reason| HeldBack {
                instance_id: company.instance_id.clone(),
                reason,
            })
        })
        .collect()
}

fn look_after_bring(company: &Company) -> Option<HealthView> {
    let end = company.bring_end?;
    company.health.filter(|health| health.looked_at > end)
}

fn is_well_on_release(company: &Company, rollout: &Rollout) -> bool {
    let Some(release) = &company.release else {
        return false;
    };
    if release < &rollout.release {
        return false;
    }
    if company.origin == Origin::Made {
        return true;
    }
    look_after_bring(company).is_some_and(|health| health.is_well)
}

fn is_ill_on_release(company: &Company, rollout: &Rollout) -> bool {
    if company.failed_to_release {
        return true;
    }
    let is_on_release = company.release.as_ref() == Some(&rollout.release);
    is_on_release && look_after_bring(company).is_some_and(|health| !health.is_well)
}

fn counts_for_ring(company: &Company, rollout: &Rollout) -> bool {
    company.state == InstanceState::Running
        && company.release.is_some()
        && held_back(company, rollout).is_none()
}

fn count_company(ring: &mut Ring, company: &Company, rollout: &Rollout) {
    let is_ill = is_ill_on_release(company, rollout);
    if company.ring <= rollout.ring && is_ill {
        ring.ill = ring.ill.saturating_add(1);
    }
    if company.ring != rollout.ring {
        return;
    }
    ring.companies = ring.companies.saturating_add(1);
    if !is_ill && is_well_on_release(company, rollout) {
        ring.well = ring.well.saturating_add(1);
    }
}

fn ring_since(companies: &[Company], rollout: &Rollout) -> Option<Timestamp> {
    let mut upgraded: Option<Timestamp> = None;
    let mut made: Option<Timestamp> = None;
    for company in companies
        .iter()
        .filter(|company| counts_for_ring(company, rollout) && company.ring == rollout.ring)
    {
        let is_on_or_newer = company
            .release
            .as_ref()
            .is_some_and(|release| release >= &rollout.release);
        if !is_on_or_newer {
            continue;
        }
        let Some(end) = company.bring_end else {
            continue;
        };
        match company.origin {
            Origin::Upgraded => upgraded = Some(upgraded.map_or(end, |old| old.max(end))),
            Origin::Made => made = Some(made.map_or(end, |old| old.min(end))),
        }
    }
    upgraded.or(made)
}

fn fill_ring(rollout: &Rollout, companies: &[Company]) -> (Ring, Vec<HeldBack>) {
    let left_behind = companies
        .iter()
        .filter_map(|company| {
            held_back(company, rollout).map(|reason| HeldBack {
                instance_id: company.instance_id.clone(),
                reason,
            })
        })
        .collect();
    let mut ring = Ring::default();
    for company in companies
        .iter()
        .filter(|company| counts_for_ring(company, rollout))
    {
        count_company(&mut ring, company, rollout);
    }
    ring.since = ring_since(companies, rollout);
    (ring, left_behind)
}

fn may_upgrade(company: &Company, rollout: &Rollout) -> bool {
    let Some(release) = &company.release else {
        return false;
    };
    if release >= &rollout.release || release < &rollout.upgrades_from {
        return false;
    }
    if company.failed_to_release || company.holding != Holding::None || company.is_stopping {
        return false;
    }
    let standing = Standing {
        state: company.state,
        door: company.door,
        release: company.release.clone(),
        is_busy: company.is_busy,
        moved_at: None,
        moving: None,
    };
    let candidate = Candidate {
        channel: Channel::Offered,
        upgrades_from: rollout.upgrades_from.clone(),
    };
    let kind = Kind::Upgrade {
        to: rollout.release.clone(),
    };
    may_begin(
        &kind,
        &standing,
        Some(&candidate),
        crate::run::MovingSureness::Normal,
    )
    .is_ok()
}

fn choose_upgrades(rollout: &Rollout, companies: &[Company], ring: u8) -> Vec<String> {
    let mut ordered: Vec<&Company> = companies
        .iter()
        .filter(|company| company.state == InstanceState::Running && company.ring <= ring)
        .collect();
    ordered.sort_by_key(|company| (company.number, company.instance_id.clone()));
    let mut left = MAX_AT_ONCE.saturating_sub(rollout.running_operations);
    let mut upgrades = Vec::new();
    for company in ordered {
        if left == 0 {
            break;
        }
        if may_upgrade(company, rollout) {
            upgrades.push(company.instance_id.clone());
            left = left.saturating_sub(1);
        }
    }
    upgrades
}

/// Chooses what a running rollout does now. It never waits for a day for a security release.
pub fn plan(rollout: &Rollout, companies: &[Company], now: Timestamp) -> Plan {
    let (ring, left_behind) = fill_ring(rollout, companies);
    let next = after(rollout.ring, &ring, rollout.is_security, now);
    let upgrades = if matches!(rollout.state, RolloutState::Running) {
        match next {
            Next::Ring(next_ring) => choose_upgrades(rollout, companies, next_ring),
            Next::Wait => choose_upgrades(rollout, companies, rollout.ring),
            Next::Stop | Next::Done => Vec::new(),
        }
    } else {
        Vec::new()
    };
    Plan {
        next,
        ring,
        upgrades,
        left_behind,
    }
}

/// What comes after `ring`. A security release does not wait for a day, but it also stops where one
/// company is ill.
pub fn after(ring: u8, how: &Ring, is_security: bool, now: Timestamp) -> Next {
    if how.ill > 0 {
        return Next::Stop;
    }
    let was_watched = how
        .since
        .is_some_and(|since| is_security || now.duration_since(since) >= WATCHED_FOR);
    if how.companies > 0 && (how.well < how.companies || !was_watched) {
        return Next::Wait;
    }
    if ring >= LAST_RING {
        return Next::Done;
    }
    Next::Ring(ring.saturating_add(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Timestamp = Timestamp::UNIX_EPOCH;

    fn ring(well: u32, ill: u32, hours: i64) -> Ring {
        let ago = SignedDuration::from_hours(hours);
        Ring {
            companies: 3,
            well,
            ill,
            since: NOW.checked_sub(ago).ok(),
        }
    }

    #[test]
    fn the_next_ring_waits_for_a_healthy_day() {
        assert_eq!(after(1, &ring(3, 0, 23), false, NOW), Next::Wait);
        assert_eq!(after(1, &ring(3, 0, 24), false, NOW), Next::Ring(2));
        assert_eq!(after(1, &ring(2, 0, 48), false, NOW), Next::Wait);
        assert_eq!(after(3, &ring(3, 0, 24), false, NOW), Next::Done);
    }

    #[test]
    fn one_ill_company_stops_it_for_all_also_when_it_is_urgent() {
        assert_eq!(after(0, &ring(2, 1, 48), false, NOW), Next::Stop);
        assert_eq!(after(0, &ring(2, 1, 0), true, NOW), Next::Stop);
        assert_eq!(after(0, &ring(3, 0, 0), true, NOW), Next::Ring(1));
    }

    #[test]
    fn a_ring_without_companies_holds_nobody_up() {
        assert_eq!(after(2, &Ring::default(), false, NOW), Next::Ring(3));
    }

    fn release(text: &str) -> Release {
        Release::parse(text).unwrap()
    }

    fn rollout(ring: u8, is_security: bool) -> Rollout {
        Rollout {
            release: release("2.0.0"),
            ring,
            state: RolloutState::Running,
            begun_at: NOW.checked_sub(SignedDuration::from_hours(1)).unwrap(),
            counts_from: NOW.checked_sub(SignedDuration::from_hours(1)).unwrap(),
            is_security,
            upgrades_from: release("1.0.0"),
            running_operations: 0,
        }
    }

    fn company(id: &str, ring: u8, version: &str) -> Company {
        Company {
            instance_id: id.to_owned(),
            number: 1,
            ring,
            state: InstanceState::Running,
            door: Door::Open,
            release: Some(release(version)),
            is_busy: false,
            health: Some(HealthView {
                is_well: true,
                looked_at: NOW.checked_sub(SignedDuration::from_mins(30)).unwrap(),
            }),
            bring_end: Some(NOW.checked_sub(SignedDuration::from_hours(23)).unwrap()),
            origin: Origin::Upgraded,
            failed_to_release: false,
            holding: Holding::None,
            is_stopping: false,
        }
    }

    #[test]
    fn one_ill_company_in_ring_one_stops_ring_two() {
        let mut ill = company("ins_b", 1, "2.0.0");
        ill.health = Some(HealthView {
            is_well: false,
            looked_at: NOW,
        });
        let companies = [company("ins_a", 1, "2.0.0"), ill];
        let plan = plan(&rollout(1, false), &companies, NOW);
        assert_eq!(plan.next, Next::Stop);
    }

    #[test]
    fn a_security_release_does_not_wait_a_day() {
        let mut only = company("ins_a", 2, "2.0.0");
        only.bring_end = Some(NOW.checked_sub(SignedDuration::from_mins(1)).unwrap());
        only.health = Some(HealthView {
            is_well: true,
            looked_at: NOW,
        });
        let plan = plan(&rollout(2, true), &[only], NOW);
        assert_eq!(plan.next, Next::Ring(3));
    }

    #[test]
    fn an_ill_company_in_an_earlier_ring_still_stops_it() {
        let mut earlier = company("ins_a", 0, "2.0.0");
        earlier.failed_to_release = true;
        let current = company("ins_b", 1, "2.0.0");
        let plan = plan(&rollout(1, false), &[earlier, current], NOW);
        assert_eq!(plan.next, Next::Stop);
        assert_eq!(plan.ring.companies, 1);
        assert_eq!(plan.ring.ill, 1);
    }

    #[test]
    fn new_companies_use_the_earliest_creation_and_upgrades_use_the_latest() {
        let mut first = company("ins_a", 0, "2.0.0");
        first.origin = Origin::Made;
        first.bring_end = Some(NOW.checked_sub(SignedDuration::from_hours(30)).unwrap());
        let mut second = company("ins_b", 0, "2.0.0");
        second.origin = Origin::Made;
        second.bring_end = Some(NOW.checked_sub(SignedDuration::from_hours(2)).unwrap());
        let made_only = plan(&rollout(0, false), &[first, second], NOW);
        assert_eq!(
            made_only.ring.since,
            Some(NOW.checked_sub(SignedDuration::from_hours(30)).unwrap())
        );
        let upgraded = company("ins_c", 0, "2.0.0");
        let mut only_made = company("ins_d", 0, "2.0.0");
        only_made.origin = Origin::Made;
        only_made.bring_end = Some(NOW.checked_sub(SignedDuration::from_hours(48)).unwrap());
        let mixed = plan(&rollout(0, false), &[only_made, upgraded], NOW);
        assert_eq!(
            mixed.ring.since,
            Some(NOW.checked_sub(SignedDuration::from_hours(23)).unwrap())
        );
    }

    #[test]
    fn a_left_out_company_is_listed_and_not_counted() {
        let mut left = company("ins_a", 0, "1.0.0");
        left.holding = Holding::LeftOut;
        left.failed_to_release = true;
        let plan = plan(&rollout(0, false), &[left], NOW);
        assert_eq!(plan.ring.companies, 0);
        assert_eq!(plan.ring.ill, 0);
        assert_eq!(plan.upgrades, Vec::<String>::new());
        assert_eq!(
            plan.left_behind,
            [HeldBack {
                instance_id: "ins_a".to_owned(),
                reason: LeftBehindReason::LeftOut,
            }]
        );
    }

    #[test]
    fn an_ended_rollout_begins_nothing() {
        let old = company("ins_a", 0, "1.0.0");
        let mut done = rollout(0, false);
        done.state = RolloutState::Done;
        let plan = plan(&done, &[old], NOW);
        assert_eq!(plan.upgrades, Vec::<String>::new());
    }

    #[test]
    fn a_roll_back_after_the_rollout_began_holds_the_company_back() {
        let mut back = company("ins_a", 0, "1.0.0");
        back.holding = Holding::RolledBack;
        let plan = plan(&rollout(0, false), &[back], NOW);
        assert_eq!(plan.ring.companies, 0);
        assert_eq!(plan.ring.well, 0);
        assert_eq!(plan.ring.ill, 0);
        assert_eq!(plan.upgrades, Vec::<String>::new());
        assert_eq!(
            plan.left_behind,
            [HeldBack {
                instance_id: "ins_a".to_owned(),
                reason: LeftBehindReason::RolledBack,
            }]
        );
    }

    #[test]
    fn two_versions_compare_by_number_not_as_text() {
        let mut old = company("ins_a", 0, "9.0.0");
        old.holding = Holding::None;
        let mut newer = rollout(0, false);
        newer.release = release("10.0.0");
        newer.upgrades_from = release("1.0.0");
        let plan = plan(&newer, &[old], NOW);
        assert_eq!(plan.upgrades, ["ins_a"]);
    }

    #[test]
    fn a_troubled_look_from_before_the_bringing_is_neither_well_nor_ill() {
        let mut old = company("ins_a", 0, "2.0.0");
        old.health = Some(HealthView {
            is_well: false,
            looked_at: NOW.checked_sub(SignedDuration::from_hours(2)).unwrap(),
        });
        old.bring_end = Some(NOW.checked_sub(SignedDuration::from_hours(1)).unwrap());
        let plan = plan(&rollout(0, false), &[old], NOW);
        assert_eq!(plan.ring.companies, 1);
        assert_eq!(plan.ring.well, 0);
        assert_eq!(plan.ring.ill, 0);
        assert_eq!(plan.next, Next::Wait);
    }

    #[test]
    fn an_ended_rollout_or_a_busy_one_begins_nothing_twice() {
        let mut old = company("ins_a", 0, "1.0.0");
        old.number = 1;
        let mut old_plan = plan(&rollout(0, false), &[old.clone()], NOW);
        assert_eq!(old_plan.next, Next::Wait);
        assert_eq!(old_plan.upgrades, ["ins_a"]);
        old.is_busy = true;
        old_plan = plan(&rollout(0, false), &[old], NOW);
        assert_eq!(old_plan.upgrades, Vec::<String>::new());
    }
}
