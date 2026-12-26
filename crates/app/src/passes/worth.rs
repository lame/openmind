//! What the visits of a pass are worth in the books: income once they took place, and what is left
//! when the pass is over.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::books::{EntryKind, SoldAs, SourceKind, breakage, earned, earned_elsewhere};
use openmind_core::id::{Id, Pass};
use openmind_core::pass::{PassFacts, PassSource, PassState, UsesLeft, can_close, is_over};
use openmind_ports::database::DbFault;
use openmind_ports::repos::books::{LastEntry, Source};
use openmind_ports::repos::passes::{HeldUse, NamedPass};
use openmind_ports::repos::{DomainEvent, PassChange, Repos};

use crate::action::Ask;
use crate::booking::Place;
use crate::books::{Happened, keeper, settle, sums};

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

/// The visit counts: its share of the pass is income.
pub fn visit_is_worth(
    held: &HeldUse,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let seller = keeper(repos, &held.merchant)?;
    let host = place.books.clone();
    let pass = repos.passes().get(&held.pass)?;
    // Without one of them, its books are kept elsewhere.
    let Some(((seller, host), pass)) = seller.zip(host).zip(pass) else {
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
    settle(
        repos,
        ask,
        &what(&host, SourceKind::HostedUse),
        kind,
        hosted,
    )
}

/// It does not count after all. What the books say about it is taken back, on both sides.
pub fn visit_is_not_worth(held: &HeldUse, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let kind = EntryKind::RevenueEarned;
    for side in [SourceKind::PassUse, SourceKind::HostedUse] {
        let source = source(side, held.id.as_str());
        let Some(LastEntry { row, .. }) = repos.books().last(kind, &source)? else {
            continue;
        };
        let Some(merchant) = keeper(repos, &row.merchant)? else {
            continue;
        };
        let what = Happened {
            merchant: &merchant,
            studio: row.studio.as_ref(),
            at: ask.now,
            source,
        };
        settle(repos, ask, &what, kind, None)?;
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

/// How a pass looks to people. One that is over still says it is active for a short while, so that
/// the desk can set the last visit right, but nobody can book with it.
pub fn state_shown(pass: &PassFacts, today: Date) -> PassState {
    if pass.state == PassState::Active && is_over(pass.window, today) {
        PassState::Expired
    } else {
        pass.state
    }
}

/// The day a pass was over: that of the visit that used it up, or its last good one. One that was
/// taken away did not end by itself.
fn ended_on(
    pass: &PassFacts,
    state: PassState,
    last_used: Option<Date>,
    today: Date,
) -> Option<Date> {
    if state == PassState::Void {
        return None;
    }
    if pass.left == UsesLeft::Count(0) {
        return Some(last_used.unwrap_or(today));
    }
    (state == PassState::Expired)
        .then(|| pass.window.until())
        .flatten()
}

/// Ends a pass that ran out, wakes one that got more days, and writes what is left on a pass that
/// nobody can use any more. To be called after anything that changes its days, state or visits.
pub fn bring_up_to_date(id: &Id<Pass>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let Some(NamedPass {
        facts,
        merchant,
        last_used,
        ..
    }) = repos.passes().get(id)?
    else {
        return Ok(());
    };
    let ran_out = can_close(facts.window, earliest_today(repos, ask.now)?);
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
    let own_today = earliest_today(repos, ask.now)?;
    repos
        .passes()
        .set_end(id, ended_on(&facts, state, last_used, own_today))?;
    let Some(merchant) = keeper(repos, &merchant)? else {
        return Ok(());
    };
    let is_done = match state {
        PassState::Expired | PassState::Void => true,
        PassState::Active | PassState::Paused => facts.left == UsesLeft::Count(0),
    };
    // The price of a membership is earned by the day, not by the visit.
    let left = if is_done && facts.source != PassSource::Membership {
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
    for id in &passes {
        let pass = repos.passes().get(id)?;
        // One that starts with its first use is only known to be over once it is read.
        if pass.is_some_and(|pass| can_close(pass.facts.window, today)) {
            bring_up_to_date(id, repos, ask)?;
        }
    }
    let full = u32::try_from(passes.len()).is_ok_and(|found| found >= most);
    Ok(passes.pop().filter(|_| full))
}
