//! Places in a session: what a booking needs to know, and how it is made and ended. The commands
//! are in the modules below, and all of them go through here.

use std::num::NonZeroU16;

use jiff::Timestamp;
use openmind_contract::problem::{Param, ProblemCode};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::appointment::PaidWhen;
use openmind_core::booking::policy::{BookingPolicy, WaitlistRule, WithoutPass};
use openmind_core::booking::{
    Attendance, BookingAsk, BookingEvent, BookingFacts, BookingPlan, BookingRefusal, BookingState,
    CanWait, Ended, HOLD, PayWish, PayWith, Places, SessionFacts, Standing, Uses, decide_booking,
};
use openmind_core::business::Business;
use openmind_core::id::{Booking, Id, Merchant, Person, Service, Session, Studio};
use openmind_core::measure::CLASS_BOOKED;
use openmind_core::merchant::{KeepsBooks, LiveMerchant, MerchantState};
use openmind_core::money::Cents;
use openmind_core::pass::{PassFacts, UsesLeft, Wish};
use openmind_core::product::SessionToCover;
use openmind_core::schedule::SessionState;
use openmind_core::service::ServiceKind;
use openmind_core::sign_in::after;
use openmind_core::studio::StudioState;
use openmind_core::telling::BookingNews;
use openmind_ports::database::DbFault;
use openmind_ports::repos::appointments::OptionRow;
use openmind_ports::repos::bookings::{BookingRow, BookingSource};
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::courses::RunRow;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::passes::HeldUse;
use openmind_ports::repos::places::{StudioRow, StudioRules};
use openmind_ports::repos::schedule::SessionRow;
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, Refusal, Stop};
use crate::card_accounts::takes_cards;
use crate::deposits::{ask_for, deposit_of};
use crate::fees::no_fee;
use crate::flags::counting::happened;
use crate::lines;
use crate::passes;
use crate::places::kept;
use crate::run::require;
use crate::telling;

pub mod arrival;
pub mod cancel;
pub mod change;
pub mod client;
pub mod desk;
pub mod find;
pub mod later;
pub mod lists;
pub mod options;
pub mod paying;
pub mod rules;
pub mod settle;
pub mod waitlist;

/// A session, and what its studio decided.
#[derive(Clone, Debug)]
pub struct Place {
    pub session: SessionRow,
    pub studio: StudioRow,
    pub rules: StudioRules,
    /// How the merchant stands for the line of business of this session.
    pub state: MerchantState,
    /// Only a live studio moves people by itself, or lets clients book.
    pub live: Option<LiveMerchant>,
    pub live_from: Option<Timestamp>,
    /// Also while it is paused, because the books go on then.
    pub books: Option<KeepsBooks>,
    /// What was booked, for a private session.
    pub option: Option<OptionRow>,
    /// The course it is a part of.
    pub course: Option<RunRow>,
}

/// Who sells what, read once for many sessions.
struct Sellers {
    merchants: Vec<MerchantRow>,
    /// Empty while no merchant changes over one line at a time.
    kinds: Vec<(Id<Service>, ServiceKind)>,
}

impl Sellers {
    fn read(repos: &dyn Repos) -> Result<Self, DbFault> {
        let merchants = repos.books().merchants()?;
        let kinds = if merchants.iter().all(|one| one.lines.is_empty()) {
            Vec::new()
        } else {
            repos.services().kinds()?
        };
        Ok(Self { merchants, kinds })
    }

    /// The merchant, and the line of business of this session if they stand apart.
    fn of(
        &self,
        merchant: &Id<Merchant>,
        session: &SessionRow,
    ) -> Result<(&MerchantRow, Option<Business>), DbFault> {
        let mut merchants = self.merchants.iter();
        let merchant = merchants.find(|one| one.id == *merchant);
        let merchant = merchant.ok_or(DbFault::Corrupt {
            column: "merchant_id",
        })?;
        let line =
            (!merchant.lines.is_empty()).then(|| lines::of_session_among(session, &self.kinds));
        Ok((merchant, line))
    }
}

/// A private session follows the hours of its instructor, not the days on which classes open, and
/// nobody waits for one.
fn policy_of(option: &OptionRow, studio: BookingPolicy) -> BookingPolicy {
    BookingPolicy {
        opens_days: u16::MAX,
        closes_minutes: 0,
        waitlist: WaitlistRule::Off,
        without_pass: match option.paid {
            PaidWhen::AtBooking | PaidWhen::Deposit => WithoutPass::PayOnline,
            PaidWhen::After | PaidWhen::Invoice => WithoutPass::AtDesk,
        },
        ..studio
    }
}

impl Place {
    /// `NotFound` for a session that is not there.
    pub fn read(id: &Id<Session>, repos: &dyn Repos) -> Result<Self, Stop> {
        let session = repos.schedule().session(id)?;
        Self::of(session.ok_or(ProblemCode::NotFound)?, repos)
    }

    pub fn of(session: SessionRow, repos: &dyn Repos) -> Result<Self, Stop> {
        let mut studios = repos.places().studios()?.into_iter();
        let studio = studios.find(|studio| studio.id == session.studio);
        let studio = studio.ok_or(ProblemCode::NotFound)?;
        let rules = repos.places().rules(&studio.id)?;
        let mut rules = rules.ok_or(ProblemCode::NotFound)?;
        let option = match &session.private {
            Some(private) => repos.appointments().option(&private.option)?,
            None => None,
        };
        let course = match &session.course {
            Some(run) => repos.courses().run(run)?,
            None => None,
        };
        if let Some(option) = &option {
            rules.booking = policy_of(option, rules.booking);
        }
        let mut merchants = repos.books().merchants()?.into_iter();
        let merchant = merchants.find(|merchant| merchant.id == rules.merchant);
        let merchant = merchant.ok_or(DbFault::Corrupt {
            column: "merchant_id",
        })?;
        let line = if merchant.lines.is_empty() {
            None
        } else {
            Some(lines::of_session(&session, repos)?)
        };
        Ok(Self {
            session,
            studio,
            rules,
            option,
            course,
            state: merchant.state_of(line),
            live_from: merchant.live_from(line),
            books: merchant.keeps_books(line),
            live: merchant.live(line),
        })
    }

    /// Another class of the same studio, without reading again what is the same there.
    fn beside(
        &self,
        session: SessionRow,
        sellers: &Sellers,
        repos: &dyn Repos,
    ) -> Result<Self, DbFault> {
        let course = match &session.course {
            Some(run) => repos.courses().run(run)?,
            None => None,
        };
        let (merchant, line) = sellers.of(&self.rules.merchant, &session)?;
        Ok(Self {
            session,
            studio: self.studio.clone(),
            rules: self.rules.clone(),
            option: None,
            course,
            state: merchant.state_of(line),
            live_from: merchant.live_from(line),
            books: merchant.keeps_books(line),
            live: merchant.live(line),
        })
    }

    /// A private session is over once the time to pay for it is, and that may be now.
    fn check_still_there(&self, repos: &dyn Repos) -> Result<(), Stop> {
        if self.option.is_none() {
            return Ok(());
        }
        let session = repos.schedule().session(&self.session.id)?;
        let is_open = session.is_some_and(|session| session.state == SessionState::Open);
        is_open
            .then_some(())
            .ok_or_else(|| ProblemCode::NotOpen.into())
    }

    pub fn takes_cards(&self, repos: &dyn Repos) -> Result<bool, DbFault> {
        takes_cards(&self.rules.merchant, repos)
    }

    /// The last moment to cancel for free.
    pub fn cancel_until(&self) -> Timestamp {
        self.rules.booking.cancel_until(self.session.slot.starts_at)
    }

    /// The same, in one studio only.
    pub fn in_studio(
        id: &Id<Session>,
        studio: &Id<Studio>,
        repos: &dyn Repos,
    ) -> Result<Self, Stop> {
        let place = Self::read(id, repos)?;
        if place.studio.id == *studio {
            Ok(place)
        } else {
            Err(ProblemCode::NotFound.into())
        }
    }

    /// One that a client may know of. Any other is as if it were not there.
    pub fn for_clients(id: &Id<Session>, repos: &dyn Repos) -> Result<Self, Stop> {
        let place = Self::read(id, repos)?;
        let mut services = repos.services().all()?.into_iter();
        let is_public = place.studio.state == StudioState::Open
            && place.session.state != SessionState::Draft
            && services.any(|one| one.id == place.session.service && one.kind.is_planned());
        if is_public {
            Ok(place)
        } else {
            Err(ProblemCode::NotFound.into())
        }
    }

    /// It ends after the studio went live.
    pub fn is_in_our_books(&self) -> bool {
        let ends_at = self.session.slot.ends_at;
        self.books.is_some() && self.live_from.is_some_and(|from| from <= ends_at)
    }

    /// While the old system still runs the studio, its bookings are only followed.
    pub fn check_ours(&self) -> Result<(), Stop> {
        match self.state {
            MerchantState::Shadow => Err(ProblemCode::NotLive.into()),
            MerchantState::Setup | MerchantState::Live | MerchantState::Paused => Ok(()),
        }
    }

    /// Clients come to a course as a whole, unless the studio lets them book a single session.
    /// Whoever joined it can take back a place that they gave up.
    pub fn check_single(&self, person: &Id<Person>, repos: &dyn Repos) -> Result<(), Stop> {
        match &self.course {
            Some(run) if !run.drop_in && !repos.courses().is_enrolled(&run.id, person)? => {
                Err(ProblemCode::CourseOnly.into())
            }
            Some(_) | None => Ok(()),
        }
    }

    pub fn facts(&self) -> SessionFacts {
        let row = &self.session;
        SessionFacts {
            state: row.state,
            starts_at: row.slot.starts_at,
            ends_at: row.slot.ends_at,
            places: Places {
                in_person: row.staging.capacity,
                online: row.staging.online_capacity,
            },
            cover: SessionToCover {
                service: row.service.clone(),
                tags: std::collections::BTreeSet::new(),
                option: self.option.as_ref().map(|option| option.id.clone()),
                studio: row.studio.clone(),
                course: row.course.clone(),
                local_on: row.slot.day,
            },
            uses: self
                .option
                .as_ref()
                .map_or(NonZeroU16::MIN, |option| option.uses),
        }
    }

    /// In the room, if there is one.
    pub fn usual_mode(&self) -> Attendance {
        if self.session.staging.capacity > 0 {
            Attendance::InPerson
        } else {
            Attendance::Online
        }
    }
}

/// A hold or an offer whose time is over is as good as gone.
pub fn is_over(row: &BookingRow, now: Timestamp) -> bool {
    row.runs_out_at.is_some_and(|until| until <= now)
}

/// The booking this person has now, if any.
fn current(
    place: &Place,
    person: &Id<Person>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<BookingRow>, DbFault> {
    let row = repos.bookings().live(&place.session.id, person)?;
    Ok(row.filter(|row| !is_over(row, now)))
}

/// Someone who books, and what they can pay with.
struct Booker {
    id: Id<Person>,
    standing: Standing,
    passes: Vec<PassFacts>,
}

impl Booker {
    fn read(person: &Id<Person>, repos: &dyn Repos) -> Result<Self, DbFault> {
        let row = repos.directory().get(person)?;
        let is_active = row.is_some_and(|row| row.presence == Presence::Active);
        let passes = repos.passes().of(person)?.into_iter();
        Ok(Self {
            id: person.clone(),
            standing: if is_active {
                Standing::Active
            } else {
                Standing::Gone
            },
            passes: passes
                .filter(|pass| !pass.followed)
                .map(|pass| pass.facts)
                .collect(),
        })
    }
}

fn facts(
    place: &Place,
    person: &Id<Person>,
    current: Option<&BookingRow>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<BookingFacts, DbFault> {
    facts_for(place, &Booker::read(person, repos)?, current, repos, now)
}

fn facts_for(
    place: &Place,
    booker: &Booker,
    current: Option<&BookingRow>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<BookingFacts, DbFault> {
    let session = &place.session;
    let person = &booker.id;
    let filled = repos.bookings().filled(&session.id, person, now)?;
    let mut passes = booker.passes.clone();
    if let Some((late, held)) = late_use(place, person, repos)? {
        // It pays for the same session once more, so nobody pays twice for one place. A bill that
        // nobody paid goes away with the visit, and so does its pass. A deposit goes back, and is
        // asked for again.
        let is_owed = repos.orders().open_bill_of(&held.pass)?.is_some()
            || deposit_of(&late, repos)?.is_some();
        let own = passes.iter_mut().find(|pass| pass.id == held.pass);
        if let Some(pass) = own.filter(|_| !is_owed) {
            *pass = with_use_back(pass, &held)?;
        }
    }
    Ok(BookingFacts {
        session: place.facts(),
        taken: filled.taken,
        waiting: filled.waiting,
        person: booker.standing,
        clash: repos
            .bookings()
            .clash(person, &session.slot, &session.id, now)?,
        policy: place.rules.booking,
        passes,
        current: current.map(|row| row.state),
    })
}

/// What the rules would go by for someone who has no booking there, at another time than now. The
/// passes are left to the caller.
pub fn facts_there(
    place: &Place,
    person: &Id<Person>,
    repos: &dyn Repos,
    at: Timestamp,
) -> Result<BookingFacts, DbFault> {
    facts(place, person, None, repos, at)
}

/// The booking that was cancelled late, and what it still has of a pass.
type LateUse = (Id<Booking>, HeldUse);

/// The visit that a late cancel of this session used up.
fn late_use(
    place: &Place,
    person: &Id<Person>,
    repos: &dyn Repos,
) -> Result<Option<LateUse>, DbFault> {
    for row in late_ones(place, person, repos)? {
        if let Some(held) = repos.passes().used_by(&row.id)? {
            return Ok(Some((row.id, held)));
        }
    }
    Ok(None)
}

/// What they cancelled late of this session.
fn late_ones(
    place: &Place,
    person: &Id<Person>,
    repos: &dyn Repos,
) -> Result<Vec<BookingRow>, DbFault> {
    let session = &place.session;
    match &session.private {
        None => repos.bookings().late(&session.id, Some(person)),
        // Its session went with the booking, so the same time is another session now.
        Some(private) => {
            let starts_at = session.slot.starts_at;
            repos.bookings().late_at(&private.option, starts_at, person)
        }
    }
}

pub fn with_use_back(pass: &PassFacts, held: &HeldUse) -> Result<PassFacts, DbFault> {
    let value_left = Cents::sum([pass.value_left, held.value]);
    Ok(PassFacts {
        left: match pass.left {
            UsesLeft::Unlimited => UsesLeft::Unlimited,
            UsesLeft::Count(left) => {
                UsesLeft::Count(left.saturating_add(u32::from(held.uses.get())))
            }
        },
        value_left: value_left.map_err(|_| DbFault::TooLarge)?,
        ..pass.clone()
    })
}

/// Nobody pays twice for one place: whoever cancelled it late and has it again gets back what that
/// had cost.
pub fn late_goes_back(
    place: &Place,
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if let Some((late, _)) = late_use(place, person, repos)? {
        passes::give_back(&late, repos, ask)?;
    }
    for late in late_ones(place, person, repos)? {
        no_fee(&late.id, repos, ask)?;
    }
    Ok(())
}

/// Pays for a place as it was decided.
fn pay(
    how: &PayWith,
    row: &BookingRow,
    place: &Place,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    late_goes_back(place, &row.person, repos, ask)?;
    match how {
        PayWith::Pass(used) => Ok(passes::take(used, &row.id, repos, ask)?),
        PayWith::AtDesk => ask_for(row, place, repos, ask),
    }
}

fn keep_wish(row: &BookingRow, wish: &PayWish, repos: &dyn Repos) -> Result<(), DbFault> {
    match row.state {
        BookingState::Waitlisted => repos.bookings().set_wish(&row.id, wish),
        BookingState::Held
        | BookingState::Offered
        | BookingState::Booked
        | BookingState::Cancelled
        | BookingState::LateCancelled
        | BookingState::Attended
        | BookingState::NoShow => Ok(()),
    }
}

/// Whoever waited pays as they said when they joined the line, unless they now name a pass.
fn wish_of(row: Option<&BookingRow>, now: &PayWish, repos: &dyn Repos) -> Result<PayWish, DbFault> {
    let said = match (row, now) {
        (Some(row), PayWish::Pass(Wish::Best) | PayWish::PassOrDesk) => {
            repos.bookings().wish(&row.id)?
        }
        (Some(_) | None, _) => None,
    };
    Ok(said.unwrap_or_else(|| now.clone()))
}

/// A sentence's worth of why not.
fn refused(why: &BookingRefusal) -> Refusal {
    let with = |code: ProblemCode, name: &str, param: Param| {
        let mut refusal: Refusal = code.into();
        refusal.params.insert(name.to_owned(), param);
        refusal
    };
    match why {
        BookingRefusal::NotOpenYet { opens_at } => with(
            ProblemCode::NotOpenYet,
            "opens_at",
            Param::Text(opens_at.to_string()),
        ),
        BookingRefusal::Full { can_wait } => with(
            ProblemCode::SessionFull,
            "can_wait",
            Param::Number(i64::from(*can_wait == CanWait::Yes)),
        ),
        BookingRefusal::Closed => ProblemCode::BookingClosed.into(),
        BookingRefusal::SessionCancelled => ProblemCode::NotOpen.into(),
        BookingRefusal::NotHeldThatWay => Refusal::wrong("attendance"),
        BookingRefusal::NoUsablePass(_) => ProblemCode::NoUsablePass.into(),
        BookingRefusal::Clash { .. } => ProblemCode::BookedElsewhere.into(),
        BookingRefusal::PersonNotActive => ProblemCode::NotFound.into(),
    }
}

/// Who gets a place, and who made the booking.
#[derive(Clone, Copy, Debug)]
pub struct Guest<'a> {
    pub person: &'a Id<Person>,
    pub source: BookingSource,
    /// Who booked, if it is not whoever asks now.
    pub by: Option<&'a Id<Person>>,
}

/// Books, joins the line or takes an offer. Someone who has a booking keeps it.
pub fn book(
    place: &Place,
    guest: &Guest<'_>,
    asked: &BookingAsk,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BookingRow, Stop> {
    // Those who wait come first, so a place that is free now is free for anyone.
    waitlist::fill(place, repos, ask)?;
    place.check_still_there(repos)?;
    let current = current(place, guest.person, repos, ask.now)?;
    let facts = facts(place, guest.person, current.as_ref(), repos, ask.now)?;
    let wish = &BookingAsk {
        pay: wish_of(current.as_ref(), &asked.pay, repos)?,
        ..asked.clone()
    };
    let plan = match decide_booking(&facts, wish, ask.now) {
        // The desk books without a pass too, also when the one that was named is of no use now.
        Err(BookingRefusal::NoUsablePass(_)) if asked.pay == PayWish::PassOrDesk => {
            decide_booking(&facts, asked, ask.now)
        }
        decided => decided,
    };
    let plan = plan.map_err(|why| refused(&why))?;
    if matches!(plan, BookingPlan::HoldForPayment { .. }) && !place.takes_cards(repos)? {
        // It would be kept, and nobody could pay for it.
        return Err(ProblemCode::NoUsablePass.into());
    }
    let (start, how) = match plan {
        BookingPlan::Already(_) => {
            let row = current.ok_or(ProblemCode::NotFound)?;
            keep_wish(&row, &wish.pay, repos)?;
            return Ok(row);
        }
        BookingPlan::JoinWaitlist => (Start::Waits, None),
        BookingPlan::Confirm { pay } => (Start::HasPlace, Some(pay)),
        BookingPlan::HoldForPayment { until } => (Start::Pays { until }, None),
    };
    let row = match current {
        Some(row) => go_on(row, wish.mode, start, repos, ask)?,
        None => begin(place, guest, (wish.mode, start), repos, ask)?,
    };
    keep_wish(&row, &wish.pay, repos)?;
    if let Some(how) = how {
        pay(&how, &row, place, repos, ask)?;
    }
    if row.state == BookingState::Booked {
        paying::no_more_to_pay(&row, repos, ask)?;
    }
    Ok(row)
}

#[derive(Clone, Copy, Debug)]
enum Start {
    HasPlace,
    Pays { until: Timestamp },
    Waits,
}

fn begin(
    place: &Place,
    guest: &Guest<'_>,
    (mode, start): (Attendance, Start),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BookingRow, Stop> {
    let session = place.session.id.clone();
    let (state, runs_out_at, waitlist_order) = match start {
        Start::HasPlace => (BookingState::Booked, None, None),
        Start::Pays { until } => (BookingState::Held, Some(until), None),
        Start::Waits => {
            let ends = repos.bookings().line_ends(&session)?;
            let last = ends.map_or(0, |(_, last)| last);
            (BookingState::Waitlisted, None, Some(last.saturating_add(1)))
        }
    };
    let row = BookingRow {
        id: ask.new_id()?,
        session,
        person: guest.person.clone(),
        booked_by: guest.by.or(ask.person().ok()).cloned(),
        mode,
        state,
        source: guest.source,
        runs_out_at,
        waitlist_order,
        cancelled_at: None,
        checked_in_at: None,
        created_at: ask.now,
        version: 1,
    };
    repos.bookings().add(&row)?;
    let news = matches!(start, Start::HasPlace).then_some(BookingNews::Booked);
    moved(&row, news, repos, ask)?;
    Ok(row)
}

/// Keeps the one place of a private session for someone whose money is here already.
pub fn keep_for(
    place: &Place,
    guest: &Guest<'_>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BookingRow, Stop> {
    let until = after(ask.now, HOLD);
    let how = (place.usual_mode(), Start::Pays { until });
    begin(place, guest, how, repos, ask)
}

/// Someone who waited, got an offer or had a place kept, takes the place.
fn go_on(
    row: BookingRow,
    mode: Attendance,
    start: Start,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BookingRow, Stop> {
    let (event, until) = match start {
        Start::HasPlace if row.state == BookingState::Held => {
            // The place that is kept is the one they get, in the room or online.
            return step(row, BookingEvent::PaidFor, None, repos, ask);
        }
        Start::HasPlace => (BookingEvent::Accepted, None),
        Start::Pays { until } => (BookingEvent::AcceptedToPay, Some(until)),
        Start::Waits => return Ok(row),
    };
    step(BookingRow { mode, ..row }, event, until, repos, ask)
}

/// Moves a booking on, and keeps it. `until` is when a hold or an offer is over.
pub fn step(
    row: BookingRow,
    event: BookingEvent,
    until: Option<Timestamp>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<BookingRow, Stop> {
    let state = row.state.next(event).map_err(|_| ProblemCode::NotOpen)?;
    let row = BookingRow {
        state,
        runs_out_at: until,
        waitlist_order: None,
        cancelled_at: (!state.is_live()).then_some(row.cancelled_at.unwrap_or(ask.now)),
        checked_in_at: (state == BookingState::Attended).then_some(ask.now),
        ..row
    };
    kept(repos.bookings().change(&row)?)?;
    moved(&row, BookingNews::of(event), repos, ask)?;
    Ok(BookingRow {
        version: row.version.saturating_add(1),
        ..row
    })
}

fn moved(
    row: &BookingRow,
    news: Option<BookingNews>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if let Some(until) = row.runs_out_at {
        repos.jobs().wake(JobName::MoveWaitlists, until)?;
    }
    let event = DomainEvent::BookingMoved {
        booking: row.id.clone(),
        session: row.session.clone(),
        to: row.state,
    };
    repos.events().add(&event, ask.actor, ask.now)?;
    if news == Some(BookingNews::Booked) && row.source == BookingSource::Client {
        let session = repos.schedule().session(&row.session)?;
        // A course counts once, when they join it.
        if session.is_none_or(|session| session.course.is_none()) {
            happened(&row.person, CLASS_BOOKED, None, repos, ask)?;
        }
    }
    match news {
        Some(news) => telling::of_booking(row, news, repos, ask),
        None => Ok(()),
    }
}

/// What came of ending a booking.
#[derive(Debug)]
pub struct Over {
    row: BookingRow,
    returned: bool,
}

pub fn end(row: BookingRow, ended: Ended, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Over, Stop> {
    let row = step(row, ended.event, None, repos, ask)?;
    let returned = match ended.uses {
        Uses::Keep => None,
        Uses::GiveBack => passes::give_back(&row.id, repos, ask)?,
    };
    Ok(Over {
        row,
        returned: returned.is_some(),
    })
}

/// Books and cancels for clients of this studio.
pub fn works_the_desk(studio: &Id<Studio>) -> Need {
    Need::Can(Permission::BookingsEdit, Scope::Studio(studio.clone()))
}

/// Whoever works the desk, and whoever may see the schedule: [`leads_it`] then asks for more.
pub fn sees_who_comes(studio: &Id<Studio>) -> Need {
    let at = Scope::Studio(studio.clone());
    Need::AnyOf(vec![
        works_the_desk(studio),
        Need::Can(Permission::ScheduleView, at),
    ])
}

/// An instructor sees and checks in the people of their own sessions, not of others.
pub fn leads_it(session: &SessionRow, ask: &Ask<'_>) -> Result<(), Stop> {
    if session.staging.instructor.as_ref() == ask.person().ok() {
        return Ok(());
    }
    require(ask.actor, &works_the_desk(&session.studio))
}
