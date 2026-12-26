//! What the visits of a pass are worth in the books: income once they took place, and what is left
//! when the pass is over.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::books::{EntryKind, SoldAs, SourceKind, breakage, earned, earned_elsewhere};
use openmind_core::id::{Id, Pass};
use openmind_core::merchant::LiveMerchant;
use openmind_core::pass::{PassFacts, PassState, UsesLeft, is_over};
use openmind_ports::database::DbFault;
use openmind_ports::repos::books::{LastEntry, Source, Standing};
use openmind_ports::repos::passes::{HeldUse, NamedPass};
use openmind_ports::repos::{DomainEvent, PassChange, Repos};

use crate::action::Ask;
use crate::booking::Place;
use crate::books::{Happened, live, settle, sums, take_back};

fn sold_as(pass: &PassFacts) -> SoldAs {
    match pass.course {
        Some(_) => SoldAs::Courses,
        None => SoldAs::Classes,
    }
}

fn source(kind: SourceKind, id: &str) -> Source {
    let id = id.to_owned();
    Source { kind, id }
}

/// Who sold the pass, and whose studio the visit was in.
struct Sides<'a> {
    seller: LiveMerchant,
    host: &'a LiveMerchant,
    pass: NamedPass,
}

/// `None` when one of them is not live: then its books are kept elsewhere.
fn sides<'a>(
    held: &HeldUse,
    place: &'a Place,
    repos: &dyn Repos,
) -> Result<Option<Sides<'a>>, DbFault> {
    let seller = live(repos, &held.merchant)?;
    let pass = repos.passes().get(&held.pass)?;
    Ok(seller
        .zip(place.live.as_ref())
        .zip(pass)
        .map(|((seller, host), pass)| Sides { seller, host, pass }))
}

/// The visit counts: its share of the pass is income.
pub fn visit_is_worth(
    held: &HeldUse,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let Some(Sides { seller, host, pass }) = sides(held, place, repos)? else {
        return Ok(());
    };
    let sold = sold_as(&pass.facts);
    let (own, hosted) = if seller.id() == host.id() {
        (sums(earned(sold, held.value))?, None)
    } else {
        let away = sums(earned_elsewhere(seller.id(), host.id(), sold, held.value))?;
        (away.seller, away.host)
    };
    let kind = EntryKind::RevenueEarned;
    let what = |merchant, side| Happened {
        merchant,
        studio: Some(&place.studio.id),
        at: place.session.slot.starts_at.min(ask.now),
        source: source(side, held.id.as_str()),
    };
    settle(repos, ask, &what(&seller, SourceKind::PassUse), kind, own)?;
    settle(repos, ask, &what(host, SourceKind::HostedUse), kind, hosted)
}

/// It does not count after all. What the books say about it is taken back, on both sides.
pub fn visit_is_not_worth(held: &HeldUse, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let merchants = repos.books().merchants()?;
    for side in [SourceKind::PassUse, SourceKind::HostedUse] {
        let source = source(side, held.id.as_str());
        let last = repos.books().last(EntryKind::RevenueEarned, &source)?;
        let last = last.filter(|last| last.standing == Standing::Counts);
        let Some(LastEntry { row, .. }) = last else {
            continue;
        };
        let merchant = merchants.iter().find(|one| one.id == row.merchant);
        if let Some(merchant) = merchant {
            take_back(repos, ask, &merchant.zone, &row)?;
        }
    }
    Ok(())
}

/// Today in the studio that is furthest behind, so no pass ends while it is still its last day
/// somewhere.
pub fn earliest_today(repos: &dyn Repos, now: Timestamp) -> Result<Date, DbFault> {
    let studios = repos.places().studios()?.into_iter();
    let first = studios.map(|studio| studio.time_zone.day(now)).min();
    first.map_or_else(|| Ok(repos.company().time_zone()?.day(now)), Ok)
}

/// Ends a pass that ran out, wakes one that got more days, and writes what is left on a pass that
/// nobody can use any more. To be called after anything that changes its days, state or visits.
pub fn bring_up_to_date(id: &Id<Pass>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let Some(NamedPass {
        facts, merchant, ..
    }) = repos.passes().get(id)?
    else {
        return Ok(());
    };
    let ran_out = is_over(facts.window, earliest_today(repos, ask.now)?);
    let state = match (facts.state, ran_out) {
        (PassState::Active, true) => PassState::Expired,
        (PassState::Expired, false) => PassState::Active,
        (same, _) => same,
    };
    if state != facts.state {
        repos.passes().set_state(id, state)?;
        let what = if ran_out {
            PassChange::RanOut
        } else {
            PassChange::BackAgain
        };
        let pass = id.clone();
        let event = DomainEvent::PassChanged { pass, what };
        repos.events().add(&event, ask.actor, ask.now)?;
    }
    let Some(merchant) = live(repos, &merchant)? else {
        return Ok(());
    };
    let is_done = match state {
        PassState::Expired | PassState::Void => true,
        PassState::Active | PassState::Paused => facts.left == UsesLeft::Count(0),
    };
    let left = if is_done {
        sums(breakage(sold_as(&facts), facts.value_left))?
    } else {
        None
    };
    let what = Happened {
        merchant: &merchant,
        studio: None,
        at: ask.now,
        source: source(SourceKind::Pass, id.as_str()),
    };
    settle(repos, ask, &what, EntryKind::Breakage, left)
}

/// Ends what ran out. Answers the last pass it looked at, if there may be more after it.
pub fn end_passes(
    after: Option<&Id<Pass>>,
    most: u32,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<Id<Pass>>, DbFault> {
    let today = earliest_today(repos, ask.now)?;
    let mut passes = repos.passes().may_be_over(today, after, most)?;
    for pass in &passes {
        bring_up_to_date(pass, repos, ask)?;
    }
    let full = u32::try_from(passes.len()).is_ok_and(|found| found >= most);
    Ok(passes.pop().filter(|_| full))
}
