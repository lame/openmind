//! Brings one row over: makes what it stands for, or brings that to what the old system says now.

use openmind_core::appointment::Around;
use openmind_core::booking::{Attendance, BookingState};
use openmind_core::credit::CreditReason;
use openmind_core::gift_card::{GiftCardState, code_from_elsewhere};
use openmind_core::id::{Booking, Id, Person, Room, Session};
use openmind_core::import::columns::Field;
use openmind_core::import::record::{OutsideBooking, OutsideMembership, Record};
use openmind_core::import::{ImportPart, NameKind, Trouble, TroubleKind, Verdict};
use openmind_core::keys::Purpose;
use openmind_core::membership::{Agreement, MembershipState, Rhythm};
use openmind_core::money::Cents;
use openmind_core::pass::{PassSource, UsesLeft};
use openmind_core::product::ProductTerms;
use openmind_core::schedule::{Changed, SessionState};
use openmind_core::service::Delivery;
use openmind_ports::database::DbFault;
use openmind_ports::repos::bookings::{BookingRow, BookingSource};
use openmind_ports::repos::credit::CreditMoveRow;
use openmind_ports::repos::gift_cards::GiftCardRow;
use openmind_ports::repos::imports::StagedRow;
use openmind_ports::repos::memberships::{BillingHold, MembershipRow};
use openmind_ports::repos::passes::NewPass;
use openmind_ports::repos::schedule::{Private, SessionRow, Staging};
use openmind_ports::repos::services::ServiceRow;

use super::round::{Looked, Not, Round, conflict, ours};
use super::{cards, check, names, people, undo};
use crate::appointments::book::staging;
use crate::plan::check_free;

/// Brings a row over that was checked, and answers with how it stands then.
pub(super) fn bring(row: StagedRow, round: &Round<'_>) -> Result<Option<StagedRow>, DbFault> {
    let mut row = row;
    if row.verdict == Verdict::Gone {
        let is_booking = matches!(row.part, ImportPart::Bookings | ImportPart::Appointments);
        if is_booking && undo::stays(&row, round)? {
            row.verdict = Verdict::Same;
            return Ok(Some(row));
        }
        if undo::remove(&row, round)? {
            return Ok(None);
        }
        // Whoever was in a class that is over needs nobody to decide.
        if undo::stays(&row, round)? {
            row.verdict = Verdict::Same;
            return Ok(Some(row));
        }
        // Someone here put a client in this class, so a person decides what becomes of it.
        row.verdict = Verdict::Problem;
        let field = Record::name_field(row.part);
        row.troubles = vec![Trouble::of(TroubleKind::Conflict, field)];
        return Ok(Some(row));
    }
    let mut notes = row.troubles.clone();
    let went = fits(&row, round).and_then(|()| made_or_changed(&row, round, &mut notes));
    match went {
        Ok(our_id) => {
            row.made |= row.verdict == Verdict::Create;
            row.our_id = Some(our_id);
            row.applied = Some(check::said(row.part, &row.record, round)?);
            row.verdict = Verdict::Same;
        }
        Err(Not::Now(verdict)) => row.verdict = verdict,
        Err(Not::Because(trouble)) => {
            notes.push(trouble);
            row.verdict = Verdict::Problem;
        }
        Err(Not::Db(fault)) => return Err(fault),
    }
    row.troubles = notes;
    Ok(Some(row))
}

/// Whether a row that changed can come over. It is made anew, and if that cannot be, the one that is
/// here stays.
fn fits(row: &StagedRow, round: &Round<'_>) -> Looked<()> {
    if row.verdict != Verdict::Update
        || matches!(row.part, ImportPart::People | ImportPart::Sessions)
    {
        return Ok(());
    }
    let mut went = Ok(String::new());
    round.repos.aside(&mut |repos| {
        let round = Round::new(round.import, repos, round.ask)?;
        went = made_or_changed(row, &round, &mut Vec::new());
        Ok(())
    })?;
    match went {
        Err(Not::Db(DbFault::Constraint(_))) => {
            let field = Record::name_field(row.part);
            Err(Trouble::of(TroubleKind::Conflict, field).into())
        }
        went => went.map(drop),
    }
}

/// The id of ours.
fn made_or_changed(row: &StagedRow, round: &Round<'_>, notes: &mut Vec<Trouble>) -> Looked<String> {
    match row.part {
        ImportPart::People => return person(row, round, notes),
        ImportPart::Sessions => return class(row, round, notes),
        ImportPart::PastVisits | ImportPart::PastSales => {
            return Err(Not::Now(Verdict::LeftOut));
        }
        ImportPart::Credit
        | ImportPart::GiftCards
        | ImportPart::Passes
        | ImportPart::Memberships
        | ImportPart::Bookings
        | ImportPart::Appointments
        | ImportPart::SavedCards => {}
    }
    // Nobody could use it yet, so it is made anew.
    if row.verdict == Verdict::Update {
        undo::remove(row, round)?;
    }
    match row.part {
        ImportPart::Credit => credit(row, round),
        ImportPart::GiftCards => gift_card(row, round),
        ImportPart::Passes => pass(row, round),
        ImportPart::Memberships => membership(row, round),
        ImportPart::Bookings => booking(row, round),
        ImportPart::Appointments => appointment(row, round),
        ImportPart::SavedCards => cards::bring(row, round),
        ImportPart::People
        | ImportPart::Sessions
        | ImportPart::PastVisits
        | ImportPart::PastSales => Err(Not::Now(Verdict::LeftOut)),
    }
}

fn person(row: &StagedRow, round: &Round<'_>, notes: &mut Vec<Trouble>) -> Looked<String> {
    let id = match row.our_id.as_deref() {
        Some(id) => ours(Some(id))?,
        None => people::make(&row.record, round)?,
    };
    if row.verdict == Verdict::Link {
        people::bring_back(&id, round)?;
    }
    let before = row.applied.clone().unwrap_or_default();
    notes.extend(people::update(&id, (&before, &row.record), round)?);
    Ok(id.to_string())
}

fn credit(row: &StagedRow, round: &Round<'_>) -> Looked<String> {
    let amount = row.record.cents(Field::Amount);
    let credit = CreditMoveRow {
        id: round.ask.new_id()?,
        merchant: round.import.merchant.clone(),
        person: round.person(row)?,
        amount: amount.ok_or(Trouble::missing(Field::Amount))?,
        reason: CreditReason::Import,
        payment: None,
        note: None,
        by: None,
        at: round.ask.now,
    };
    round.repos.credit().add(&credit)?;
    Ok(credit.id.to_string())
}

fn gift_card(row: &StagedRow, round: &Round<'_>) -> Looked<String> {
    let ask = round.ask;
    let amount = row.record.cents(Field::Amount);
    let typed = row.record.text(Field::GiftCode);
    let merchant = &round.import.merchant;
    let typed = typed.ok_or(Trouble::missing(Field::GiftCode))?;
    let code = code_from_elsewhere(merchant, typed);
    let id = ask.new_id()?;
    let root = &ask.secrets.root;
    let sealed = root.seal(Purpose::GiftCard, id.as_str(), &code, ask.random());
    let card = GiftCardRow {
        merchant: merchant.clone(),
        line: None,
        code_hash: root.mark_text(Purpose::GiftCode, code.reveal()),
        code_sealed: sealed.map_err(|_| DbFault::TooLarge)?,
        amount: amount.ok_or(Trouble::missing(Field::Amount))?,
        last_day: row.record.day(Field::ExpiresOn),
        state: GiftCardState::Active,
        id,
    };
    if round.repos.gift_cards().by_code(&card.code_hash)?.is_some() {
        return Err(Trouble::of(TroubleKind::Conflict, Field::GiftCode).into());
    }
    round.repos.gift_cards().add(&card, ask.now)?;
    Ok(card.id.to_string())
}

fn pass(row: &StagedRow, round: &Round<'_>) -> Looked<String> {
    let said = check::said(row.part, &row.record, round)?;
    let first = said.day(Field::StartsOn).or(said.day(Field::BoughtOn));
    let until = said.day(Field::ExpiresOn);
    let from = first.unwrap_or(round.today);
    let terms = || names::pack(&said);
    let pass = NewPass {
        id: round.ask.new_id()?,
        person: round.person(row)?,
        product: names::product(NameKind::Pass, &said, terms, round)?,
        merchant: round.import.merchant.clone(),
        source: PassSource::Import,
        source_id: Some(format!("{}/{}", round.import.id, row.outside_id)),
        uses: match said.uses(Field::VisitsLeft) {
            Some(UsesLeft::Count(left)) => Some(left),
            Some(UsesLeft::Unlimited) => None,
            None => return Err(Trouble::missing(Field::VisitsLeft).into()),
        },
        value: said.cents(Field::ValueLeft).unwrap_or(Cents::ZERO),
        from: Some(until.map_or(from, |until| from.min(until))),
        until,
    };
    round.repos.passes().add(&pass, round.ask.now)?;
    Ok(pass.id.to_string())
}

fn state_of(record: &Record) -> MembershipState {
    match record.membership_state() {
        Some(OutsideMembership::Frozen) => MembershipState::Frozen,
        Some(OutsideMembership::Ending | OutsideMembership::Ended) => MembershipState::Ending,
        // What is owed is owed there. A person decides what becomes of it, and until then it is not
        // billed here.
        Some(OutsideMembership::Active | OutsideMembership::PastDue) | None => {
            MembershipState::Active
        }
    }
}

/// A membership without its days. Those are laid when all rows are here.
fn membership(row: &StagedRow, round: &Round<'_>) -> Looked<String> {
    let record = &row.record;
    let person = round.person(row)?;
    let terms = check::terms(record, round)?;
    let for_new = || ProductTerms::Membership(terms.clone());
    let product = names::product(NameKind::Membership, record, for_new, round)?;
    let next = record.day(Field::NextBillOn);
    let next = next.ok_or(Trouble::missing(Field::NextBillOn))?;
    let began = record.day(Field::StartsOn);
    let membership = MembershipRow {
        id: round.ask.new_id()?,
        payer: person.clone(),
        person,
        product,
        merchant: round.import.merchant.clone(),
        studio: round.import.studio.clone(),
        state: state_of(record),
        anchor: Rhythm::from_day(terms.every, next).anchor,
        agreement: Agreement {
            terms: terms.clone(),
            price: record
                .cents(Field::Price)
                .ok_or(Trouble::missing(Field::Price))?,
        },
        started_on: began.unwrap_or(round.today),
        next_bill_on: next,
        committed_until: record.day(Field::CommittedUntil),
        not_before: None,
        end_on: record.day(Field::EndsOn),
        hold: Some(BillingHold::Staff),
        created_at: round.ask.now,
        version: 1,
    };
    round.repos.memberships().add(&membership)?;
    Ok(membership.id.to_string())
}

fn service_of(record: &Record, round: &Round<'_>) -> Looked<ServiceRow> {
    let id = names::service(record, round)?;
    let mut all = round.repos.services().all()?.into_iter();
    let service = all.find(|one| one.id == id);
    Ok(service.ok_or(Trouble::unknown(Field::Service))?)
}

/// A class of theirs. One that was planned here before stays as it is.
fn class(row: &StagedRow, round: &Round<'_>, notes: &mut Vec<Trouble>) -> Looked<String> {
    if let (false, Some(id)) = (row.made, &row.our_id) {
        return Ok(id.clone());
    }
    let record = &row.record;
    let service = service_of(record, round)?;
    let places = record.count(Field::Capacity);
    if places.is_none() {
        notes.push(Trouble::of(TroubleKind::Assumed, Field::Capacity));
    }
    let places = places.unwrap_or(service.default_capacity);
    let is_online = matches!(
        service.delivery,
        Delivery::OnlineOneToOne | Delivery::OnlineGroup
    );
    let (capacity, online_capacity) = if is_online { (0, places) } else { (places, 0) };
    let instructor: Option<Id<Person>> = round.named(record, (NameKind::Staff, Field::Staff))?;
    let room: Option<Id<Room>> = round.named(record, (NameKind::Room, Field::Room))?;
    let mut session = SessionRow {
        id: match &row.our_id {
            Some(id) => ours(Some(id))?,
            None => round.ask.new_id()?,
        },
        slot: check::slot(record, service.minutes, round)?,
        service: service.id,
        studio: round.studio.id.clone(),
        in_series: None,
        course: None,
        staging: Staging {
            room,
            instructor,
            capacity,
            online_capacity,
        },
        private: None,
        state: SessionState::Open,
        changed: Changed::default(),
        cancelled_reason: None,
        version: 1,
    };
    // The old system lets one person be in two rooms at once. The class comes over all the same.
    if let Err(Not::Because(trouble)) = is_free(&session, Field::Staff, round) {
        notes.push(trouble);
        session.staging.room = None;
        session.staging.instructor = None;
    }
    keep_class(session, round)
}

fn is_free(session: &SessionRow, field: Field, round: &Round<'_>) -> Looked<()> {
    check_free(session, round.repos, round.ask.now).map_err(conflict(field))
}

fn keep_class(session: SessionRow, round: &Round<'_>) -> Looked<String> {
    let schedule = round.repos.schedule();
    let id = session.id.to_string();
    match schedule.session(&session.id)? {
        None => schedule.add_session(&session)?,
        Some(now) => {
            schedule.release(&session.id)?;
            schedule.change_session(&SessionRow {
                version: now.version,
                ..session
            })?;
        }
    }
    Ok(id)
}

fn placed(
    row: &StagedRow,
    (session, mode): (Id<Session>, Attendance),
    round: &Round<'_>,
) -> Looked<BookingRow> {
    let waits = row.record.booking_state() == Some(OutsideBooking::Waiting);
    let order = || -> Result<i64, DbFault> {
        let ends = round.repos.bookings().line_ends(&session)?;
        let last = ends.map_or(0, |(_, last)| last.saturating_add(1));
        let said = row.record.count(Field::WaitlistPlace).map(i64::from);
        Ok(said.unwrap_or(last))
    };
    Ok(BookingRow {
        id: round.ask.new_id()?,
        waitlist_order: waits.then(order).transpose()?,
        session,
        person: round.person(row)?,
        booked_by: None,
        mode,
        state: if waits {
            BookingState::Waitlisted
        } else {
            BookingState::Booked
        },
        source: BookingSource::Import,
        runs_out_at: None,
        cancelled_at: None,
        checked_in_at: None,
        created_at: round.ask.now,
        version: 1,
    })
}

fn booking(row: &StagedRow, round: &Round<'_>) -> Looked<String> {
    let class = round.class(&row.record)?;
    let session: Id<Session> = ours(class.our_id.as_deref())?;
    let known = round.repos.schedule().session(&session)?;
    let known = known.ok_or(Trouble::unknown(Field::SessionId))?;
    let mode = if known.staging.capacity > 0 {
        Attendance::InPerson
    } else {
        Attendance::Online
    };
    let booking = placed(row, (session, mode), round)?;
    let bookings = round.repos.bookings();
    if bookings.live(&booking.session, &booking.person)?.is_some() {
        return Err(Trouble::of(TroubleKind::Conflict, Field::SessionId).into());
    }
    bookings.add(&booking)?;
    Ok(booking.id.to_string())
}

/// A private session: its time, and the place of the client in it. The id is that of the place.
fn appointment(row: &StagedRow, round: &Round<'_>) -> Looked<String> {
    let option = check::option(&row.record, round)?;
    let instructor: Option<Id<Person>> =
        round.named(&row.record, (NameKind::Staff, Field::Staff))?;
    let instructor = instructor.ok_or(Trouble::unknown(Field::Staff))?;
    let session = SessionRow {
        id: round.ask.new_id()?,
        service: option.service.clone(),
        studio: round.studio.id.clone(),
        in_series: None,
        course: None,
        slot: check::slot(&row.record, option.minutes, round)?,
        staging: staging(option.held_at, instructor, None),
        private: Some(Private {
            option: option.id.clone(),
            // Whatever the old system planned close together stays so.
            around: Around::default(),
            standing: None,
            home: None,
        }),
        state: SessionState::Open,
        changed: Changed::default(),
        cancelled_reason: None,
        version: 1,
    };
    is_free(&session, Field::Staff, round)?;
    let mode = if session.staging.capacity > 0 {
        Attendance::InPerson
    } else {
        Attendance::Online
    };
    let booking = placed(row, (session.id.clone(), mode), round)?;
    round.repos.schedule().add_session(&session)?;
    round.repos.bookings().add(&booking)?;
    Ok(booking.id.to_string())
}

/// The session that a place is in.
pub(super) fn session_of(
    booking: Option<&str>,
    round: &Round<'_>,
) -> Result<Option<Id<Session>>, DbFault> {
    let id: Id<Booking> = ours(booking)?;
    Ok(round.repos.bookings().get(&id)?.map(|row| row.session))
}
