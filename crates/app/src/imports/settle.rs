//! After the rows are here: the days of the memberships, the passes that bookings to come take from,
//! and the move itself.

use jiff::civil::Date;
use openmind_core::books::{Account, CheckedPart, Line, SourceKind, opening};
use openmind_core::id::{Booking, Id, Membership, Pass};
use openmind_core::import::columns::Field;
use openmind_core::import::plan::{ImportState, Step};
use openmind_core::import::record::OutsideMembership;
use openmind_core::import::{FutureUses, ImportPart, Trouble, TroubleKind};
use openmind_core::membership::{Days, MembershipState, Rhythm};
use openmind_core::money::Cents;
use openmind_core::pass::{PassFacts, PassSource, PassState, PassUse, UsesLeft, Wish, choose};
use openmind_core::product::UsesPerPeriod;
use openmind_ports::database::DbFault;
use openmind_ports::repos::books::Source;
use openmind_ports::repos::imports::{ImportRow, StagedRow};
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::memberships::{FreezeRow, FreezeState, MembershipRow};
use openmind_ports::repos::passes::{UseReason, UseRow};
use openmind_ports::repos::{DomainEvent, Saved};

use super::round::{Not, Round, not_there, ours};
use crate::booking::Place;
use crate::books::{Happened, keeper, sums, write};
use crate::jobs::fault;
use crate::memberships::period::{give_next_pass, give_pass, period, rhythm};
use crate::passes;

const LAID_AT_ONCE: u32 = 50;
const PAID_AT_ONCE: u32 = 50;

fn is_full(rows: usize, most: u32) -> bool {
    u32::try_from(rows).is_ok_and(|rows| rows >= most)
}

/// Gives the next memberships the days that are paid, and answers with the step after it.
pub(super) fn lay(
    after: Option<&Id<Membership>>,
    round: &Round<'_>,
) -> Result<Option<Step>, DbFault> {
    let imports = round.repos.imports();
    let rows = imports.memberships(&round.import.id, after, LAID_AT_ONCE)?;
    let mut last = None;
    for row in &rows {
        let id: Id<Membership> = ours(row.our_id.as_deref())?;
        lay_one(&id, row, round)?;
        last = Some(id);
    }
    if is_full(rows.len(), LAID_AT_ONCE) {
        return Ok(Some(Step::Lay { after: last }));
    }
    Ok(Some(Step::Pay { after: None }))
}

/// The first day for which the old system does not charge any more. Until a person says when that
/// is, it is tomorrow.
fn ours_from(round: &Round<'_>) -> Date {
    let signed = round.import.signed.as_ref();
    let off = signed.and_then(|signed| signed.autopay_off_on);
    off.unwrap_or_else(|| round.today.tomorrow().unwrap_or(round.today))
}

/// The billing day after the periods that the old system charged.
fn after_theirs(rhythm: Rhythm, next: Date, ours_from: Date) -> Date {
    let mut next = next;
    while next < ours_from {
        let until = rhythm.period(next).until;
        if until <= next {
            break;
        }
        next = until;
    }
    next
}

fn lay_one(id: &Id<Membership>, row: &StagedRow, round: &Round<'_>) -> Result<(), DbFault> {
    let repos = round.repos;
    repos.imports().clear_membership(id)?;
    let known = repos.memberships().get(id)?;
    let mut membership = known.ok_or_else(not_there)?;
    // What the row says now may have a problem, and then the membership stays as it came.
    let record = row.applied.as_ref().ok_or_else(not_there)?;
    let said = record.day(Field::NextBillOn).ok_or_else(not_there)?;
    let from = ours_from(round);
    // A break may have moved it at an earlier time.
    membership.anchor = Rhythm::from_day(membership.agreement.terms.every, said).anchor;
    let is_behind = record.membership_state() == Some(OutsideMembership::PastDue);
    let is_running = !is_behind && membership.state != MembershipState::Frozen;
    membership.next_bill_on = if is_running {
        after_theirs(rhythm(&membership), said, from)
    } else {
        said
    };
    membership.not_before = Some(from);
    if membership.state == MembershipState::Frozen {
        lay_break(&mut membership, record.day(Field::FrozenUntil), round)?;
    } else if is_behind || membership.next_bill_on <= round.today {
        // It was not paid, so all there is, is the period that will be billed.
        give_next_pass(&membership, 0, repos, round.ask)?;
    } else {
        lay_days(&membership, round)?;
        use_up(&membership, record.count(Field::VisitsLeft), round)?;
    }
    match repos.memberships().change(&membership)? {
        Saved::Yes => Ok(()),
        Saved::SomeoneElseChangedIt => Err(not_there()),
    }
}

/// From today to the next bill, with the share of the price that is still to be earned.
fn lay_days(membership: &MembershipRow, round: &Round<'_>) -> Result<(), DbFault> {
    let (repos, ask) = (round.repos, round.ask);
    let left = Days {
        from: round.today,
        until: membership.next_bill_on,
    };
    let share = share_of(membership, left);
    repos
        .memberships()
        .add_period(&period(membership, 1, left, share))?;
    let end = membership
        .end_on
        .map_or(left.until, |end| end.min(left.until));
    let good = Days { until: end, ..left };
    give_pass(membership, 1, good, repos, ask)?;
    give_next_pass(membership, 1, repos, ask)
}

fn share_of(membership: &MembershipRow, left: Days) -> Cents {
    let whole = rhythm(membership).before(left.until).count();
    let left = left.count().min(whole);
    let price = membership.agreement.price;
    price.portion(u64::from(left), u64::from(whole))
}

/// Takes off the visits of this period that they used before.
fn use_up(membership: &MembershipRow, left: Option<u32>, round: &Round<'_>) -> Result<(), DbFault> {
    let (UsesPerPeriod::Count(all), Some(left)) = (membership.agreement.terms.uses, left) else {
        return Ok(());
    };
    let used = i64::from(all.get()).saturating_sub(i64::from(left));
    let passes = round.repos.memberships().passes(&membership.id)?;
    let this = passes.into_iter().find(|(_, number)| *number == 1);
    let Some((pass, _)) = this.filter(|_| used != 0) else {
        return Ok(());
    };
    let line = UseRow {
        id: round.ask.new_id()?,
        pass,
        booking: None,
        uses: used,
        value: Cents::ZERO,
        reason: UseReason::Adjustment,
        by: None,
    };
    round.repos.passes().add_use(&line, round.ask.now)
}

/// A member who takes a break. The days that are paid begin again after it.
fn lay_break(
    membership: &mut MembershipRow,
    until: Option<Date>,
    round: &Round<'_>,
) -> Result<(), DbFault> {
    let (repos, today) = (round.repos, round.today);
    // The break itself ends at the earliest tomorrow, when the job looks at it.
    let tomorrow = today.tomorrow().unwrap_or(today);
    let until = until.unwrap_or(tomorrow).max(tomorrow);
    let left = Days {
        from: until,
        until: membership.next_bill_on,
    };
    // Without days that are left, a day that is over stands for the period before the break.
    let (days, share) = if left.from < left.until {
        (left, share_of(membership, left))
    } else {
        membership.next_bill_on = until;
        membership.anchor = Rhythm::from_day(membership.agreement.terms.every, until).anchor;
        let from = today.yesterday().unwrap_or(today);
        (Days { from, until: today }, Cents::ZERO)
    };
    let freeze = FreezeRow {
        days: Days { from: today, until },
        state: FreezeState::Running,
    };
    let memberships = repos.memberships();
    memberships.add_period(&period(membership, 1, days, share))?;
    memberships.put_freeze(&membership.id, &freeze)?;
    let pass = give_pass(membership, 1, days, repos, round.ask)?;
    repos.passes().set_state(&pass, PassState::Paused)
}

/// Finds the pass that each of the next bookings was paid with, and answers with the step after it.
pub(super) fn pay(after: Option<&str>, round: &Round<'_>) -> Result<Option<Step>, DbFault> {
    let imports = round.repos.imports();
    let rows = imports.to_pay(&round.import.id, after, PAID_AT_ONCE)?;
    for row in &rows {
        let mut row = row.clone();
        let is_about_pass = |trouble: &Trouble| trouble.field == Field::PassId;
        row.troubles.retain(|trouble| !is_about_pass(trouble));
        row.troubles.extend(pay_one(&row, round)?);
        imports.mark(&round.import.id, &row)?;
    }
    if is_full(rows.len(), PAID_AT_ONCE) {
        let after = rows.last().map(|row| row.sort.clone());
        return Ok(Some(Step::Pay { after }));
    }
    let is_signed = round.import.signed.is_some();
    Ok(is_signed.then_some(Step::Switch))
}

/// The pass of ours that a booking names, if its row came over.
fn named_pass(row: &StagedRow, round: &Round<'_>) -> Result<Option<Id<Pass>>, DbFault> {
    let Some(name) = row.record.text(Field::PassId) else {
        return Ok(None);
    };
    match round.row(ImportPart::Passes, (Some(name), None), Field::PassId) {
        Ok(found) => Ok(found.our_id.and_then(|id| id.parse().ok())),
        Err(Not::Db(fault)) => Err(fault),
        Err(Not::Because(_) | Not::Now(_)) => Ok(None),
    }
}

/// Takes the visit of a booking from a pass. Says so when we chose the pass, or found none.
fn pay_one(row: &StagedRow, round: &Round<'_>) -> Result<Option<Trouble>, DbFault> {
    let repos = round.repos;
    let id: Id<Booking> = ours(row.our_id.as_deref())?;
    let booking = repos.bookings().get(&id)?.ok_or_else(not_there)?;
    let place = Place::read(&booking.session, repos).map_err(fault)?;
    let session = place.facts();
    let mut held = Vec::new();
    for pass in repos.passes().of(&booking.person)? {
        if pass.merchant == round.import.merchant {
            held.push(pass.facts);
        }
    }
    // The visit is off already where the old system counted, and not on a pass that staff made here
    // or of a period to come.
    let is_taken = |pass: &Id<Pass>| {
        let is_taken = round.import.future_uses == FutureUses::AlreadyTaken;
        Ok::<_, DbFault>(is_taken && repos.imports().is_as_said(&round.import.id, pass)?)
    };
    let mut open = held.clone();
    for pass in &mut open {
        if is_taken(&pass.id)? {
            *pass = with_visit_back(pass, session.uses.get(), round)?;
        }
    }
    let named = named_pass(row, round)?;
    let wish = named.clone().map_or(Wish::Best, Wish::This);
    let Ok(used) = choose(&open, &session.cover, session.uses, &wish) else {
        return Ok(Some(Trouble::missing(Field::PassId)));
    };
    if is_taken(&used.pass)? {
        give_visit_back(&used, &held, round)?;
    }
    passes::take(&used, &booking.id, repos, round.ask)?;
    let assumed = Trouble::of(TroubleKind::Assumed, Field::PassId);
    Ok(named.is_none().then_some(assumed))
}

/// The pass as it was before the old system took this visit off.
fn with_visit_back(pass: &PassFacts, uses: u16, round: &Round<'_>) -> Result<PassFacts, DbFault> {
    let UsesLeft::Count(left) = pass.left else {
        return Ok(pass.clone());
    };
    let value = if pass.source == PassSource::Membership {
        Cents::ZERO
    } else {
        value_of_visits(pass, left, uses, round)?
    };
    let value_left = pass.value_left.plus(value);
    Ok(PassFacts {
        left: UsesLeft::Count(left.saturating_add(u32::from(uses))),
        value_left: value_left.map_err(|_| DbFault::TooLarge)?,
        ..pass.clone()
    })
}

/// What so many more visits are worth: as much as those that are left, or a share of the price.
fn value_of_visits(
    pass: &PassFacts,
    left: u32,
    uses: u16,
    round: &Round<'_>,
) -> Result<Cents, DbFault> {
    if left > 0 {
        return Ok(pass.value_left.portion(u64::from(uses), u64::from(left)));
    }
    let row = round.repos.imports();
    let row = row.of_ours(&round.import.id, ImportPart::Passes, pass.id.as_str())?;
    let share = row.and_then(|row| {
        let total = row.record.count(Field::VisitsTotal)?;
        let price = row.record.cents(Field::Price)?;
        (total > 0).then(|| price.portion(u64::from(uses), u64::from(total)))
    });
    Ok(share.unwrap_or(Cents::ZERO))
}

fn give_visit_back(taken: &PassUse, held: &[PassFacts], round: &Round<'_>) -> Result<(), DbFault> {
    let pass = held.iter().find(|pass| pass.id == taken.pass);
    let pass = pass.ok_or_else(not_there)?;
    let uses = taken.uses.get();
    let more = with_visit_back(pass, uses, round)?.value_left;
    let more = more.minus(pass.value_left).map_err(|_| DbFault::TooLarge)?;
    let imports = round.repos.imports();
    imports.add_to_pass(pass.id.as_str(), i64::from(uses), more)
}

/// The studio runs here from now on. Its books begin with what clients still have to get.
pub(super) fn switch(round: &Round<'_>) -> Result<ImportRow, DbFault> {
    let (repos, ask, import) = (round.repos, round.ask, round.import);
    repos.imports().end_past_uses(&import.id, ask.now)?;
    repos.books().go_live(&import.merchant, ask.now)?;
    let books = keeper(repos, &import.merchant)?.ok_or_else(not_there)?;
    let mut lines = Vec::new();
    for check in repos.books().compare(&import.merchant)? {
        let account = match check.part {
            CheckedPart::Entries => continue,
            CheckedPart::Receivable => Account::Receivable,
            CheckedPart::DeferredRevenue => Account::DeferredRevenue,
            CheckedPart::GiftCardLiability => Account::GiftCardLiability,
            CheckedPart::ClientCredit => Account::ClientCredit,
            CheckedPart::InstructorPayable => Account::InstructorPayable,
        };
        let amount = check.counted.minus(check.books);
        let amount = amount.map_err(|_| DbFault::TooLarge)?;
        if !amount.is_zero() {
            lines.push(Line { account, amount });
        }
    }
    let what = Happened {
        merchant: &books,
        studio: None,
        at: ask.now,
        source: Source {
            kind: SourceKind::ImportRun,
            id: import.id.to_string(),
        },
    };
    write(repos, ask, &what, sums(opening(lines))?)?;
    for job in [
        JobName::MoveWaitlists,
        JobName::BillMemberships,
        JobName::EarnMemberships,
        JobName::EndPasses,
    ] {
        repos.jobs().hurry(job, ask.now)?;
    }
    let event = DomainEvent::WentLive {
        merchant: import.merchant.clone(),
    };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(ImportRow {
        state: ImportState::Moved,
        step: None,
        moved_at: Some(ask.now),
        ..import.clone()
    })
}
