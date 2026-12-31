//! What will become of a row: found out before anything changes, and shown to a person.

use openmind_core::business::Business;
use openmind_core::id::{AppointmentOption, Id, Person, Product, Service};
use openmind_core::import::columns::Field;
use openmind_core::import::matching::is_same_name;
use openmind_core::import::plan::value_left;
use openmind_core::import::read::is_unlimited;
use openmind_core::import::record::{OutsideMembership, Record};
use openmind_core::import::translate::{add_missing, is_over, is_used_up};
use openmind_core::import::{
    FutureUses, ImportPart, NameDecision, NameKind, Trouble, TroubleKind, Verdict,
};
use openmind_core::membership::Rhythm;
use openmind_core::money::Cents;
use openmind_core::pass::UsesLeft;
use openmind_core::product::{FreezePolicy, MembershipTerms, ProductTerms, UsesPerPeriod};
use openmind_core::schedule::Slot;
use openmind_ports::database::DbFault;
use openmind_ports::repos::appointments::OptionRow;
use openmind_ports::repos::imports::StagedRow;

use super::cards;
use super::names::{plain, terms_of};
use super::round::{Looked, Not, Round, ours};
use crate::lines;
use crate::plan::slot_on;

/// Looks at a row, and answers with what was found out about it.
pub(super) fn check(row: StagedRow, round: &Round<'_>) -> Result<StagedRow, DbFault> {
    let mut row = row;
    if row.is_ours {
        row.verdict = Verdict::Same;
        row.troubles.clear();
        return Ok(row);
    }
    if row.applied.is_none() {
        // It was only planned to be the same as one of ours.
        row.our_id = None;
    }
    let (mut notes, before): (Vec<_>, Vec<_>) =
        row.troubles.iter().partition(|trouble| trouble.is_own());
    add_missing(&row.record, row.part, &mut notes);
    let is_here = row.applied.is_some();
    row.verdict = match look(&mut row, round, &mut notes) {
        // It was here, and does not come over any more.
        Err(Not::Now(Verdict::LeftOut | Verdict::Over)) if is_here => Verdict::Gone,
        Ok(verdict) | Err(Not::Now(verdict)) => verdict,
        Err(Not::Because(trouble)) => {
            notes.push(trouble);
            Verdict::Problem
        }
        Err(Not::Db(fault)) => return Err(fault),
    };
    if row.verdict == Verdict::Same {
        // It is not brought over again, so what was found out then still counts.
        let mut still = before;
        still.retain(|trouble| is_of_bringing(row.part, *trouble) && !notes.contains(trouble));
        notes.extend(still);
    }
    // Of what does not come over anyway, nothing is wrong.
    if matches!(
        row.verdict,
        Verdict::Over | Verdict::LeftOut | Verdict::Gone
    ) {
        notes.clear();
    }
    row.troubles = notes;
    Ok(row)
}

/// Whether it is said when a row is brought over, and nothing stops the row because of it.
fn is_of_bringing(part: ImportPart, trouble: Trouble) -> bool {
    match trouble.kind {
        TroubleKind::Assumed | TroubleKind::ChangedHere => true,
        TroubleKind::Conflict => part == ImportPart::Sessions && trouble.field == Field::Staff,
        TroubleKind::Missing
        | TroubleKind::Unreadable
        | TroubleKind::Unknown
        | TroubleKind::Repeated
        | TroubleKind::NotSupported
        | TroubleKind::Owed
        | TroubleKind::RunsHere => false,
    }
}

/// A class that is not in the old system any more, or called off there, takes its bookings along.
fn went_with_class(row: &StagedRow, round: &Round<'_>) -> Looked<bool> {
    if row.part != ImportPart::Bookings || row.applied.is_none() {
        return Ok(false);
    }
    match round.class_row(&row.record) {
        Ok(class) => Ok(class.verdict == Verdict::Gone),
        Err(Not::Because(_) | Not::Now(_)) => Ok(false),
        Err(fault @ Not::Db(_)) => Err(fault),
    }
}

fn look(row: &mut StagedRow, round: &Round<'_>, notes: &mut Vec<Trouble>) -> Looked<Verdict> {
    if is_done(row, round)? || went_with_class(row, round)? {
        let was_here = row.applied.is_some();
        return Ok(if was_here {
            Verdict::Gone
        } else {
            Verdict::Over
        });
    }
    if notes.iter().any(|trouble| trouble.is_fatal()) {
        return Ok(Verdict::Problem);
    }
    look_at_names(row, round)?;
    look_closely(row, round, notes)?;
    check_line(row, round)?;
    if let Some(applied) = &row.applied {
        let is_same = *applied == said(row.part, &row.record, round)?;
        return Ok(if is_same {
            Verdict::Same
        } else {
            Verdict::Update
        });
    }
    row.our_id = same_as(row, round)?;
    let is_here = row.our_id.is_some();
    Ok(if is_here {
        Verdict::Link
    } else {
        Verdict::Create
    })
}

/// Fails if its line of business runs here by now. Then it is a mistake in the old system, such as a
/// place that someone booked where nobody looks any more.
fn check_line(row: &StagedRow, round: &Round<'_>) -> Looked<()> {
    if round.seller.lines.is_empty() {
        return Ok(());
    }
    let line = line_of(row, round)?;
    if line.is_none_or(|line| round.seller.lines.follows(line)) {
        return Ok(());
    }
    let field = Record::name_field(row.part);
    Err(Trouble::of(TroubleKind::RunsHere, field).into())
}

/// The line of business of a row. `None`: clients and what is over belong to all.
fn line_of(row: &StagedRow, round: &Round<'_>) -> Looked<Option<Business>> {
    Ok(match row.part {
        ImportPart::People
        | ImportPart::PastVisits
        | ImportPart::PastSales
        | ImportPart::SavedCards => None,
        ImportPart::Credit | ImportPart::GiftCards | ImportPart::Memberships => {
            Some(Business::Classes)
        }
        ImportPart::Appointments => Some(Business::PrivateSessions),
        ImportPart::Sessions => Some(line_of_class(&row.record, round)?),
        ImportPart::Bookings => {
            let class = round.class_row(&row.record)?;
            Some(line_of_class(&class.record, round)?)
        }
        ImportPart::Passes => {
            let product: Option<Id<Product>> =
                round.named(&row.record, (NameKind::Pass, Field::Product))?;
            let products = round.repos.products().with_archived()?;
            let known = products
                .iter()
                .find(|one| Some(&one.id) == product.as_ref());
            let kinds = round.repos.services().kinds()?;
            // One that is made for it is good for all classes.
            known.map_or(Some(Business::Classes), |one| {
                lines::of_product(one, &kinds)
            })
        }
    })
}

fn line_of_class(record: &Record, round: &Round<'_>) -> Looked<Business> {
    let service: Option<Id<Service>> = round.named(record, (NameKind::Service, Field::Service))?;
    let kinds = round.repos.services().kinds()?;
    Ok(service.map_or(Business::Classes, |id| lines::of_service(&id, &kinds)))
}

/// Whether it is over or used up. A pass without visits still matters when the visit of a class to
/// come was taken from it.
fn is_done(row: &StagedRow, round: &Round<'_>) -> Looked<bool> {
    if is_over(row.part, &row.record, round.today) {
        return Ok(true);
    }
    if !is_used_up(row.part, &row.record) {
        return Ok(false);
    }
    let may_pay =
        row.part == ImportPart::Passes && round.import.future_uses == FutureUses::AlreadyTaken;
    Ok(!may_pay || !has_booked(row, round)?)
}

fn has_booked(row: &StagedRow, round: &Round<'_>) -> Looked<bool> {
    let client = match round.client(row) {
        Ok(client) => client,
        Err(Not::Because(_) | Not::Now(_)) => return Ok(false),
        Err(fault @ Not::Db(_)) => return Err(fault),
    };
    let names = [
        Some(client.outside_id.as_str()),
        client.record.text(Field::Email),
    ];
    for name in names.into_iter().flatten() {
        for part in [ImportPart::Bookings, ImportPart::Appointments] {
            if round.repos.imports().has_of(&round.import.id, part, name)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// All names of a row are noted before one of them stops it, so a person sees them at once.
fn look_at_names(row: &StagedRow, round: &Round<'_>) -> Looked<()> {
    let mut stopped = Ok(());
    for (kind, field) in row.part.names().iter().copied() {
        if let Some(name) = row.record.text(field) {
            stopped = stopped.and(look_at_name((row.part, kind, field), name, round)?);
        }
    }
    stopped
}

fn look_at_name(
    (part, kind, field): (ImportPart, NameKind, Field),
    name: &str,
    round: &Round<'_>,
) -> Result<Looked<()>, DbFault> {
    let known = round.names.get(kind, name);
    if known.is_none() {
        let imports = round.repos.imports();
        imports.meet(&round.import.id, kind, &plain(name), name)?;
    }
    Ok(match known.map_or(NameDecision::Open, |row| row.decision) {
        NameDecision::Open => Err(Trouble::unknown(field).into()),
        NameDecision::LeaveOut if !can_lack(part, kind) => Err(Not::Now(Verdict::LeftOut)),
        NameDecision::LeaveOut | NameDecision::Ours | NameDecision::Create => Ok(()),
    })
}

/// Whether a row comes over without what this name stands for.
fn can_lack(part: ImportPart, kind: NameKind) -> bool {
    part == ImportPart::Sessions && matches!(kind, NameKind::Staff | NameKind::Room)
}

fn look_closely(row: &StagedRow, round: &Round<'_>, notes: &mut Vec<Trouble>) -> Looked<()> {
    let record = &row.record;
    match row.part {
        ImportPart::People | ImportPart::PastVisits | ImportPart::PastSales => {}
        ImportPart::SavedCards => cards::check(row, round)?,
        ImportPart::GiftCards => check_owed(record)?,
        ImportPart::Credit => {
            round.client(row)?;
            check_owed(record)?;
        }
        ImportPart::Passes => {
            round.client(row)?;
            let is_counted = record.uses(Field::VisitsLeft) != Some(UsesLeft::Unlimited);
            if is_counted && !said(row.part, record, round)?.has(Field::ValueLeft) {
                notes.push(Trouble::missing(Field::ValueLeft));
            }
        }
        ImportPart::Memberships => {
            round.client(row)?;
            terms(record, round)?;
            if is_unlimited_by_us(record, round)? {
                notes.push(Trouble::of(TroubleKind::Assumed, Field::VisitsTotal));
            }
            notes.extend(check_membership(record, round)?);
        }
        ImportPart::Sessions => {
            slot(record, 0, round)?;
        }
        ImportPart::Bookings => {
            round.client(row)?;
            round.class(record)?;
        }
        ImportPart::Appointments => {
            round.client(row)?;
            let option = option(record, round)?;
            slot(record, option.minutes, round)?;
        }
    }
    Ok(())
}

/// Money that a client owes is no credit.
fn check_owed(record: &Record) -> Looked<()> {
    if record
        .cents(Field::Amount)
        .is_some_and(|amount| amount < Cents::ZERO)
    {
        return Err(Trouble::of(TroubleKind::NotSupported, Field::Amount).into());
    }
    Ok(())
}

/// What a person should know of a membership. Fails on what it cannot do without.
fn check_membership(record: &Record, round: &Round<'_>) -> Looked<Option<Trouble>> {
    let state = record.membership_state();
    let owed = |field| Some(Trouble::of(TroubleKind::Owed, field));
    match state {
        None => {
            return Ok(Some(Trouble::of(
                TroubleKind::Assumed,
                Field::MembershipState,
            )));
        }
        Some(OutsideMembership::Frozen) if !record.has(Field::FrozenUntil) => {
            return Err(Trouble::missing(Field::FrozenUntil).into());
        }
        // One that ended without a day to it is here only because it is paid beyond today.
        Some(OutsideMembership::Ending | OutsideMembership::Ended)
            if !record.has(Field::EndsOn) =>
        {
            return Err(Trouble::missing(Field::EndsOn).into());
        }
        Some(OutsideMembership::PastDue) => return Ok(owed(Field::MembershipState)),
        Some(
            OutsideMembership::Active
            | OutsideMembership::Frozen
            | OutsideMembership::Ending
            | OutsideMembership::Ended,
        ) => {}
    }
    let next = record.day(Field::NextBillOn);
    let next = next.ok_or(Trouble::missing(Field::NextBillOn))?;
    let every = terms(record, round)?.every;
    let is_late = Rhythm::from_day(every, next).period(next).until <= round.today;
    Ok(owed(Field::NextBillOn).filter(|_| is_late))
}

/// Whether nothing says how many visits it has, neither the row, nor a membership of ours, nor its
/// name.
fn is_unlimited_by_us(record: &Record, round: &Round<'_>) -> Looked<bool> {
    let is_said = record.has(Field::VisitsTotal) || record.has(Field::VisitsLeft);
    let name = record.text(Field::Product).unwrap_or_default();
    Ok(!is_said && !is_unlimited(name) && terms_of(record, round)?.is_none())
}

/// What a member agreed to: what the row says, and the rest from the membership of ours.
pub(super) fn terms(record: &Record, round: &Round<'_>) -> Looked<MembershipTerms> {
    let own = terms_of(record, round)?;
    let every = record.every().or(own.as_ref().map(|own| own.every));
    let every = every.ok_or(Trouble::missing(Field::BilledEvery))?;
    let total = record.uses(Field::VisitsTotal);
    let uses = match (total, &own, record.uses(Field::VisitsLeft)) {
        (Some(UsesLeft::Count(total)), _, _) => {
            let count = u16::try_from(total)
                .ok()
                .and_then(std::num::NonZeroU16::new);
            UsesPerPeriod::Count(count.ok_or(Trouble::unreadable(Field::VisitsTotal))?)
        }
        (None, Some(own), _) => own.uses,
        (None, None, Some(UsesLeft::Count(_))) => {
            return Err(Trouble::missing(Field::VisitsTotal).into());
        }
        (Some(UsesLeft::Unlimited), _, _) | (None, None, Some(UsesLeft::Unlimited) | None) => {
            UsesPerPeriod::Unlimited
        }
    };
    let otherwise = MembershipTerms {
        every,
        uses,
        commitment: None,
        freeze: FreezePolicy::Never,
        sign_up_fee: Cents::ZERO,
        rollover: None,
    };
    let own = own.unwrap_or(otherwise);
    Ok(MembershipTerms { every, uses, ..own })
}

/// The kind of private session, which is always one of ours.
pub(super) fn option(record: &Record, round: &Round<'_>) -> Looked<OptionRow> {
    let id: Option<Id<AppointmentOption>> =
        round.named(record, (NameKind::Appointment, Field::Service))?;
    let id = id.ok_or(Trouble::unknown(Field::Service))?;
    let staff: Option<Id<Person>> = round.named(record, (NameKind::Staff, Field::Staff))?;
    if staff.is_none() {
        return Err(Trouble::unknown(Field::Staff).into());
    }
    let option = round.repos.appointments().option(&id)?;
    Ok(option.ok_or(Trouble::unknown(Field::Service))?)
}

/// When a class is, on the clock of the studio. Without an end or a length it takes `usual`.
pub(super) fn slot(record: &Record, usual: u32, round: &Round<'_>) -> Looked<Slot> {
    let day = record.day(Field::Day).ok_or(Trouble::missing(Field::Day))?;
    let time = record.time(Field::Time);
    let time = time.ok_or(Trouble::missing(Field::Time))?;
    let until_end = || {
        let long = time.duration_until(record.time(Field::EndTime)?).as_mins();
        u32::try_from(long).ok().filter(|long| *long > 0)
    };
    let minutes = record.count(Field::Minutes).or_else(until_end);
    let minutes = minutes.unwrap_or(usual);
    let slot = slot_on(&round.studio.time_zone, day, time, minutes);
    slot.map_err(|_| Trouble::of(TroubleKind::Conflict, Field::Time).into())
}

/// What a row says, with what follows from it. This is what is noted when it is brought over.
pub(super) fn said(
    part: ImportPart,
    record: &Record,
    round: &Round<'_>,
) -> Result<Record, DbFault> {
    let mut said = record.clone();
    // When it was done changes nothing about what is here.
    said.take(Field::BookedAt);
    said.take(Field::CancelledAt);
    if part == ImportPart::Passes {
        let left = record.count(Field::VisitsLeft);
        let total = match record.count(Field::VisitsTotal) {
            Some(total) => Some(total),
            None => uses_of_product(record, round)?,
        };
        let price = record.cents(Field::Price);
        let value = value_left(record.cents(Field::ValueLeft), price, left, total);
        if let Some(value) = value {
            said.set(Field::ValueLeft, value.get().to_string());
        }
    }
    Ok(said)
}

/// How many visits a pass of ours has when it is new. One that the import made says only what its
/// first row did.
fn uses_of_product(record: &Record, round: &Round<'_>) -> Result<Option<u32>, DbFault> {
    let name = record.text(Field::Product).unwrap_or_default();
    let row = round.names.get(NameKind::Pass, name);
    let Some(row) = row.filter(|row| row.our_id.is_some() && !row.made) else {
        return Ok(None);
    };
    let terms = round
        .repos
        .products()
        .terms(&ours(row.our_id.as_deref())?)?;
    Ok(match terms {
        Some(ProductTerms::Pack { uses, .. }) => Some(u32::from(uses.get())),
        Some(ProductTerms::DropIn { .. }) => Some(1),
        Some(_) | None => None,
    })
}

/// The one that we have already, such as a client who signed up here or a class that is planned.
fn same_as(row: &StagedRow, round: &Round<'_>) -> Looked<Option<String>> {
    let found = match row.part {
        ImportPart::People => same_people(&row.record, round)?,
        ImportPart::Sessions => same_classes(&row.record, round)?,
        ImportPart::Credit
        | ImportPart::GiftCards
        | ImportPart::Passes
        | ImportPart::Memberships
        | ImportPart::Bookings
        | ImportPart::Appointments
        | ImportPart::PastVisits
        | ImportPart::PastSales => Vec::new(),
        ImportPart::SavedCards => cards::same(row, round)?,
    };
    for id in found {
        let imports = round.repos.imports();
        let taken = imports.of_ours(&round.import.id, row.part, &id)?;
        if taken.is_none_or(|taken| taken.outside_id == row.outside_id) {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// Those with the same address and the same name. The address alone may be that of a family.
fn same_people(record: &Record, round: &Round<'_>) -> Result<Vec<String>, DbFault> {
    let Some(email) = record.email() else {
        return Ok(Vec::new());
    };
    let text = |field| record.text(field).unwrap_or_default();
    let name = format!("{} {}", text(Field::GivenName), text(Field::FamilyName));
    let mut found = round.repos.imports().who_has(&email)?;
    found.retain(|(_, ours)| is_same_name(&name, &format!("{} {}", ours.given, ours.family)));
    Ok(found.into_iter().map(|(id, _)| id.to_string()).collect())
}

fn same_classes(record: &Record, round: &Round<'_>) -> Looked<Vec<String>> {
    let service = round.named(record, (NameKind::Service, Field::Service))?;
    let Some(service) = service else {
        return Ok(Vec::new());
    };
    let slot = slot(record, 0, round)?;
    let schedule = round.repos.schedule();
    let mut found = schedule.sessions(&round.studio.id, slot.day, slot.day)?;
    found.retain(|one| {
        let is_same = one.service == service && one.slot.starts_at == slot.starts_at;
        is_same && one.private.is_none()
    });
    Ok(found.into_iter().map(|one| one.id.to_string()).collect())
}
