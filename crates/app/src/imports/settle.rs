//! After the rows are here: the days of the memberships, the passes that bookings to come take from,
//! and the move itself.

use std::collections::BTreeSet;

use jiff::civil::Date;
use openmind_core::books::{Account, CheckedPart, Line, SourceKind, opening};
use openmind_core::business::Business;
use openmind_core::id::{Booking, Id, Membership, Pass, Person, Service};
use openmind_core::import::columns::Field;
use openmind_core::import::plan::{ImportState, Step};
use openmind_core::import::record::OutsideMembership;
use openmind_core::import::{FutureUses, ImportPart, Trouble, TroubleKind};
use openmind_core::membership::{Days, MembershipState, Rhythm};
use openmind_core::merchant::MerchantState;
use openmind_core::money::Cents;
use openmind_core::pass::{PassFacts, PassSource, PassState, PassUse, UsesLeft, Wish, choose};
use openmind_core::product::UsesPerPeriod;
use openmind_core::service::ServiceKind;
use openmind_ports::database::DbFault;
use openmind_ports::repos::books::Source;
use openmind_ports::repos::imports::{ImportRow, StagedRow, Taken};
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::memberships::{FreezeRow, FreezeState, MembershipRow};
use openmind_ports::repos::passes::{NamedPass, UseReason, UseRow};
use openmind_ports::repos::products::ProductRow;
use openmind_ports::repos::{DomainEvent, Saved};

use super::direct;
use super::round::{Not, Round, not_there, ours};
use crate::booking::Place;
use crate::books::{Happened, keeper, sums, write};
use crate::jobs::fault;
use crate::lines;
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
        if !row.is_ours {
            lay_one(&id, row, round)?;
        }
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
    imports.hold_back(&round.import.id, round.ask.now)?;
    let is_signed = round.import.signed.is_some();
    Ok(is_signed.then_some(Step::Switch))
}

/// The pass of ours that a booking names, if its row came over.
pub(super) fn named_pass(row: &StagedRow, round: &Round<'_>) -> Result<Option<Id<Pass>>, DbFault> {
    let Some(name) = row.record.text(Field::PassId) else {
        return Ok(None);
    };
    match round.row(ImportPart::Passes, (Some(name), None), Field::PassId) {
        Ok(found) => Ok(found.our_id.and_then(|id| id.parse().ok())),
        Err(Not::Db(fault)) => Err(fault),
        Err(Not::Because(_) | Not::Now(_)) => Ok(None),
    }
}

/// The passes of someone that may have paid for a booking that follows.
struct Payers {
    held: Vec<PassFacts>,
    /// Those of them that run here by now.
    moved: BTreeSet<Id<Pass>>,
}

/// What was brought over pays for a visit wherever it was booked, or the client would have it
/// for nothing. What was sold here does not.
pub(super) fn may_have_paid(
    person: &Id<Person>,
    round: &Round<'_>,
) -> Result<Vec<NamedPass>, DbFault> {
    let mut passes = round.repos.passes().of(person)?;
    let is_apart = !round.seller.lines.is_empty();
    passes.retain(|pass| {
        let is_brought = matches!(
            pass.facts.source,
            PassSource::Import | PassSource::Membership
        );
        pass.merchant == round.import.merchant && (pass.followed || !is_apart || is_brought)
    });
    Ok(passes)
}

fn payers(person: &Id<Person>, round: &Round<'_>) -> Result<Payers, DbFault> {
    let passes = may_have_paid(person, round)?;
    let is_apart = !round.seller.lines.is_empty();
    let ours = passes.iter().filter(|pass| is_apart && !pass.followed);
    let moved = ours.map(|pass| pass.facts.id.clone()).collect();
    let held = passes.into_iter().map(|pass| pass.facts).collect();
    Ok(Payers { held, moved })
}

/// Takes the visit of a booking from a pass. Says so when we chose the pass, or found none.
fn pay_one(row: &StagedRow, round: &Round<'_>) -> Result<Option<Trouble>, DbFault> {
    let repos = round.repos;
    let id: Id<Booking> = ours(row.our_id.as_deref())?;
    let booking = repos.bookings().get(&id)?.ok_or_else(not_there)?;
    let place = Place::read(&booking.session, repos).map_err(fault)?;
    let session = place.facts();
    let Payers { held, moved } = payers(&booking.person, round)?;
    // The visit is off already where the old system counted, and not on a pass that runs here by now,
    // that staff made, or of a period to come.
    let is_taken = |pass: &Id<Pass>| {
        let is_taken =
            round.import.future_uses == FutureUses::AlreadyTaken && !moved.contains(pass);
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

/// What clients still have to get, by the account it is in.
fn owed(round: &Round<'_>) -> Result<Vec<Line>, DbFault> {
    let mut lines = Vec::new();
    for check in round.repos.books().compare(&round.import.merchant)? {
        let account = match check.part {
            CheckedPart::Entries => continue,
            CheckedPart::Receivable => Account::Receivable,
            CheckedPart::DeferredRevenue => Account::DeferredRevenue,
            CheckedPart::GiftCardLiability => Account::GiftCardLiability,
            CheckedPart::ClientCredit => Account::ClientCredit,
            CheckedPart::InstructorPayable => Account::InstructorPayable,
        };
        let amount = check.counted;
        lines.push(Line { account, amount });
    }
    Ok(lines)
}

/// Makes these lines of business ours. Those that belong to none go with the classes.
fn take_over(lines: &BTreeSet<Business>, is_all: bool, round: &Round<'_>) -> Result<(), DbFault> {
    let (repos, ask, import) = (round.repos, round.ask, round.import);
    let kinds = repos.services().kinds()?;
    // Clients still have passes of a product that is not sold any more.
    let products = repos.products().with_archived()?;
    for line in lines {
        let is_of = |other: Option<Business>| match line {
            Business::Classes => other.is_some_and(|other| other != Business::Classes),
            Business::Workshops | Business::PrivateSessions => other == Some(*line),
        };
        let of_service =
            |(_, kind): &&(Id<Service>, ServiceKind)| is_of(Some(Business::of_service(*kind)));
        let of_product = |one: &&ProductRow| is_of(lines::of_product(one, &kinds));
        let what = Taken {
            line: *line,
            services: kinds.iter().filter(of_service).map(|(id, _)| id).collect(),
            products: products
                .iter()
                .filter(of_product)
                .map(|one| &one.id)
                .collect(),
        };
        repos.imports().take_over(&import.id, &what, ask.now)?;
    }
    if is_all {
        repos.imports().take_over_rest(&import.id, ask.now)?;
    }
    split_uses(round)?;
    repos.imports().end_past_uses(&import.id, ask.now)
}

/// A pass has one keeper. Where a booking runs here by now and its pass still follows, what it took
/// becomes a pass of its own, so a later reading does not take it away or count it twice.
fn split_uses(round: &Round<'_>) -> Result<(), DbFault> {
    let (imports, id, ask) = (round.repos.imports(), &round.import.id, round.ask);
    for across in imports.across(id)? {
        imports.split_off(id, &across, &ask.new_id()?, ask.now)?;
    }
    imports.hold_back(id, ask.now)
}

/// The books take in what clients still have to get of these lines.
fn open_books(
    lines: &BTreeSet<Business>,
    before: &[Line],
    round: &Round<'_>,
) -> Result<(), DbFault> {
    let (repos, ask, import) = (round.repos, round.ask, round.import);
    let books = keeper(repos, &import.merchant)?.ok_or_else(not_there)?;
    let mut opened = Vec::new();
    for (now, before) in owed(round)?.into_iter().zip(before) {
        let amount = now.amount.minus(before.amount);
        let amount = amount.map_err(|_| DbFault::TooLarge)?;
        if !amount.is_zero() {
            opened.push(Line { amount, ..now });
        }
    }
    // A line changes over once, so each entry has a name of its own.
    let which = lines.first().map_or("none", |line| line.word());
    let what = Happened {
        merchant: &books,
        studio: None,
        at: ask.now,
        source: Source {
            kind: SourceKind::ImportRun,
            id: format!("{}/{which}", import.id),
        },
    };
    write(repos, ask, &what, sums(opening(opened))?)
}

/// The lines of business that the studio could still change over with.
fn still_to_move(round: &Round<'_>, is_first: bool) -> BTreeSet<Business> {
    let all = Business::ALL.into_iter();
    all.filter(|line| is_first || round.seller.lines.follows(*line))
        .collect()
}

/// The studio, or some lines of its business, runs here from now on. Its books begin with what
/// clients still have to get of it.
pub(super) fn switch(round: &Round<'_>) -> Result<ImportRow, DbFault> {
    let (repos, ask, import) = (round.repos, round.ask, round.import);
    let is_first = !matches!(
        round.seller.state,
        MerchantState::Live | MerchantState::Paused
    );
    let signed = import.signed.clone().ok_or_else(not_there)?;
    let still = still_to_move(round, is_first);
    let taken = signed.lines.clone().unwrap_or_else(|| still.clone());
    let is_all = still.is_subset(&taken);
    let before = if is_first {
        repos.books().go_live(&import.merchant, ask.now)?;
        if !is_all {
            repos.books().begin_lines(&import.merchant)?;
        }
        None
    } else {
        Some(owed(round)?)
    };
    if is_all {
        direct::forget(&import.merchant, repos, ask)?;
    }
    take_over(&taken, is_all, round)?;
    for line in &taken {
        let (books, merchant) = (repos.books(), &import.merchant);
        books.start_line(merchant, *line, &signed, ask.now)?;
    }
    // Before the first, nothing is in the books, whatever staff gave away already.
    let before = before.map_or_else(|| Ok(nothing(owed(round)?)), Ok)?;
    open_books(&taken, &before, round)?;
    tell_of(&taken, is_first, round)?;
    Ok(ImportRow {
        state: if is_all {
            ImportState::Moved
        } else {
            ImportState::Applied
        },
        step: None,
        // What was signed is kept with each line, and counts for those only.
        signed: is_all.then_some(signed),
        moved_at: is_all.then_some(ask.now),
        ..import.clone()
    })
}

/// Everyone who has to know that these run here now.
fn tell_of(taken: &BTreeSet<Business>, is_first: bool, round: &Round<'_>) -> Result<(), DbFault> {
    let (repos, ask) = (round.repos, round.ask);
    let merchant = &round.import.merchant;
    for job in [
        JobName::MoveWaitlists,
        JobName::BillMemberships,
        JobName::EarnMemberships,
        JobName::EndPasses,
    ] {
        repos.jobs().hurry(job, ask.now)?;
    }
    let live = is_first.then(|| DomainEvent::WentLive {
        merchant: merchant.clone(),
    });
    let moved = taken.iter().map(|line| DomainEvent::LineMoved {
        merchant: merchant.clone(),
        line: *line,
    });
    for event in live.into_iter().chain(moved) {
        repos.events().add(&event, ask.actor, ask.now)?;
    }
    Ok(())
}

fn nothing(owed: Vec<Line>) -> Vec<Line> {
    let owed = owed.into_iter();
    owed.map(|line| Line {
        amount: Cents::ZERO,
        ..line
    })
    .collect()
}
