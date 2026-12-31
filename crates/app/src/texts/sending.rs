//! Sends one text, from what is true when it goes.

use jiff::Timestamp;
use openmind_core::access::{Actor, OwnWork};
use openmind_core::booking::BookingState;
use openmind_core::card_account::AccountState;
use openmind_core::consent::Consent;
use openmind_core::contact::Phone;
use openmind_core::id::{Booking, EffectRow, Id, Merchant, Person, Substitution};
use openmind_core::schedule::SessionState;
use openmind_core::telling::{Audience, BookingNews};
use openmind_core::texting::{Matter, TextKind, TextState, parts, text_at};
use openmind_core::zone::Zone;
use openmind_ports::ambient::IdSource;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{ClaimedEffect, EffectResult, SubstituteNews, TextAbout};
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::texts::{TextAccountRow, TextRow};
use openmind_ports::repos::{DomainEvent, Ending, Repos};
use openmind_ports::service::{FaultKind, SafeCode, ServiceFault, Written};
use openmind_ports::texts::{OutgoingText, THEY_STOPPED, TextTaken};

use super::accounts::{open, working};
use super::mine::{MOST_WELCOMES, WELCOMES_WITHIN, stop, yes};
use super::planning::{Plan, month};
use crate::effects::{Outside, result};
use crate::jobs::fault;
use crate::telling::dates::moment;
use crate::telling::letters::{Header, sentence};
use crate::telling::sending::{Recipient, recipient, seen};
use crate::telling::substitutes::{facts, is_so};
use crate::telling::visit::{Reader, Visit};

const BY: Actor = Actor::Job(OwnWork::SendTexts);

/// To whom, for which merchant, and about what.
#[derive(Clone, Copy)]
pub(crate) struct Wanted<'a> {
    pub person: &'a Id<Person>,
    pub merchant: &'a Id<Merchant>,
    pub about: &'a TextAbout,
}

/// What it says, and what decides whether it may go now.
struct Draft {
    kind: TextKind,
    words: String,
    matter: Matter,
    zone: Zone,
}

/// Written down as on its way, so it is sent once.
struct Ready {
    row: TextRow,
    account: TextAccountRow,
    text: OutgoingText,
}

enum Next {
    Send(Box<Ready>),
    /// It is night by now.
    Wait(Timestamp),
    Nothing,
}

/// Who a text is from. It comes from a number that nobody knows.
fn from(company: &str, words: &str) -> String {
    format!("{company}: {words}")
}

fn welcome(to: &Header<'_>) -> String {
    to.say(
        "You get texts about your bookings and classes from now on. How many depends on what you book. Message and data rates may apply. Reply HELP for help, STOP to end them.",
        "Desde ahora recibes mensajes sobre tus reservas y clases. La cantidad depende de lo que reserves. Pueden aplicarse tarifas de mensajes y datos. Responde HELP para ayuda, STOP para terminar.",
    )
}

/// For someone whom the first text has not reached, such as when the month had no room for it.
fn with_the_way_out(words: &str, to: &Header<'_>) -> String {
    let out = to.say(
        "Reply HELP for help, STOP to end these texts.",
        "Responde HELP para ayuda, STOP para terminar.",
    );
    format!("{words} {out}")
}

fn heading(news: TextKind, to: &Header<'_>) -> String {
    let (english, spanish) = match news {
        TextKind::PlaceOffered => ("A place is free for you", "Hay un lugar libre para ti"),
        TextKind::CalledOff => ("Cancelled by the studio", "Cancelada por el estudio"),
        TextKind::Moved => ("Your booking has changed", "Tu reserva cambió"),
        TextKind::Reminder | TextKind::Welcome | TextKind::SubstituteAsked => {
            ("Reminder", "Recordatorio")
        }
    };
    to.say(english, spanish)
}

/// Whether the booking still is as the email said.
fn is_still(
    (news, starts_at): (TextKind, Timestamp),
    (visit, session): (&Visit, SessionState),
    now: Timestamp,
) -> bool {
    let slot = (visit.starts_at, visit.ends_at);
    let is_then = visit.starts_at == starts_at;
    match news {
        TextKind::PlaceOffered => {
            is_then && BookingNews::PlaceOffered.is_true(visit.state, slot, now)
        }
        // The time they knew is what they have to hear, even if it moved before.
        TextKind::CalledOff => BookingNews::CalledOff.is_true(visit.state, slot, now),
        TextKind::Moved => is_then && BookingNews::Moved.is_true(visit.state, slot, now),
        TextKind::Reminder => {
            let is_on = visit.state == BookingState::Booked && session == SessionState::Open;
            is_then && is_on && now < starts_at
        }
        TextKind::Welcome | TextKind::SubstituteAsked => false,
    }
}

/// For whom, when, and what they can do.
fn about_visit(
    (news, starts_at, more): (TextKind, Timestamp, usize),
    visit: &Visit,
    to: &Header<'_>,
) -> String {
    let zone = &visit.place.studio.time_zone;
    let when = moment(starts_at, zone, to.locale);
    let mut what = vec![visit.what.clone(), when];
    let whose = |who: &String| format!("{} {who}", to.say("for", "para"));
    what.extend(visit.who.as_ref().map(whose));
    let mut words = sentence(&format!("{}: {}", heading(news, to), what.join(", ")));
    if let Some(until) = visit.kept_until.filter(|_| news == TextKind::PlaceOffered) {
        let take = to.say(
            "Take it in your account until",
            "Acéptalo en tu cuenta hasta el",
        );
        let until = moment(until, zone, to.locale);
        words = format!("{words} {}", sentence(&format!("{take} {until}")));
    }
    if more > 0 {
        let rest = to.say("There is more in your email.", "Hay más en tu correo.");
        words = format!("{words} {rest}");
    }
    words
}

fn draft_of_visit(
    (booking, news, starts_at, more): (&Id<Booking>, TextKind, Timestamp, usize),
    to: &Recipient,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<Draft>, DbFault> {
    let reader = Reader {
        person: &to.person,
        locale: &to.locale,
        audience: Audience::Client,
    };
    let Some((row, visit)) = seen(booking, &reader, repos)? else {
        return Ok(None);
    };
    // Someone else may look after them by now.
    let is_theirs = recipient(&row.person, repos)?.is_some_and(|one| one.person == to.person);
    let session = visit.place.session.state;
    if !is_theirs || !is_still((news, starts_at), (&visit, session), now) {
        return Ok(None);
    }
    Ok(Some(Draft {
        kind: news,
        words: about_visit((news, starts_at, more), &visit, &to.header(now)),
        matter: Matter {
            starts_at: Some(starts_at),
            is_called_off: news == TextKind::CalledOff,
        },
        zone: visit.place.studio.time_zone,
    }))
}

fn draft_of_substitute(
    (substitution, version): (&Id<Substitution>, u32),
    to: &Recipient,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<Draft>, DbFault> {
    let row = repos.substitutes().substitution(substitution)?;
    let Some(row) = row.filter(|row| row.version == version) else {
        return Ok(None);
    };
    let Some(session) = repos.schedule().session(&row.session)? else {
        return Ok(None);
    };
    let news = (&row, SubstituteNews::Asked);
    if !is_so(&to.person, news, &session, repos, now).map_err(fault)? {
        return Ok(None);
    }
    let mut studios = repos.places().studios()?.into_iter();
    let studio = studios.find(|studio| studio.id == session.studio);
    let header = to.header(now);
    let facts = facts(&row, &session, &header, repos)?;
    Ok(studio.zip(facts).map(|(studio, facts)| {
        let ask = header.say("Can you give this class?", "¿Puedes dar esta clase?");
        let what = sentence(&format!("{}, {}", facts.what, facts.when));
        let answer = header.say(
            "Say yes or no in Openmind, under Substitutes.",
            "Responde sí o no en Openmind, en Sustituciones.",
        );
        Draft {
            kind: TextKind::SubstituteAsked,
            words: format!("{ask} {what} {answer}"),
            matter: Matter {
                starts_at: Some(row.starts_at),
                is_called_off: false,
            },
            zone: studio.time_zone,
        }
    }))
}

fn draft(
    about: &TextAbout,
    Sides {
        to, merchant, yes, ..
    }: &Sides,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<Draft>, DbFault> {
    match about {
        TextAbout::Welcome { since } => {
            let lately = now.checked_sub(WELCOMES_WITHIN).unwrap_or(now);
            let is_enough = repos.texts().welcomes_since(&to.person, lately)? >= MOST_WELCOMES;
            // They changed the number, or their mind, since this one was planned.
            let is_old = yes.at != *since;
            Ok((!is_enough && !is_old).then(|| Draft {
                kind: TextKind::Welcome,
                words: welcome(&to.header(now)),
                matter: Matter {
                    starts_at: None,
                    is_called_off: false,
                },
                zone: merchant.zone.clone(),
            }))
        }
        TextAbout::Visit {
            booking,
            news,
            starts_at,
            more,
        } => draft_of_visit((booking, *news, *starts_at, *more), to, repos, now),
        TextAbout::Substitute {
            substitution,
            version,
        } => draft_of_substitute((substitution, *version), to, repos, now),
    }
}

/// Whoever sent it stopped in the middle. It may have gone, so it does not go again.
fn was_begun(effect: &Id<EffectRow>, repos: &dyn Repos) -> Result<bool, DbFault> {
    let Some(row) = repos.texts().text(effect)? else {
        return Ok(false);
    };
    if row.state == TextState::Sending {
        let state = TextState::Unknown;
        repos.texts().keep_text(&TextRow { state, ..row })?;
    }
    Ok(true)
}

/// Everyone and everything that a text takes.
struct Sides {
    merchant: MerchantRow,
    account: TextAccountRow,
    phone: Phone,
    to: Recipient,
    yes: Consent,
}

/// `None` if one of them is gone, or if they want no texts.
fn sides(wanted: Wanted<'_>, repos: &dyn Repos) -> Result<Option<Sides>, DbFault> {
    let Some(yes) = yes(wanted.person, repos)? else {
        return Ok(None);
    };
    let mut merchants = repos.books().merchants()?.into_iter();
    let merchant = merchants.find(|one| one.id == *wanted.merchant);
    let account = working(wanted.merchant, repos)?;
    let phone = repos.texts().phone(wanted.person)?;
    let to = recipient(wanted.person, repos)?.filter(|to| to.person == *wanted.person);
    let (Some(merchant), Some(account), Some(phone), Some(to)) = (merchant, account, phone, to)
    else {
        return Ok(None);
    };
    Ok(Some(Sides {
        merchant,
        account,
        phone,
        to,
        yes,
    }))
}

/// Writes it down as on its way, if the month has room for it.
fn begin(
    (sides, draft): (Sides, Draft),
    effect: &Id<EffectRow>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Next, DbFault> {
    let is_told = draft.kind == TextKind::Welcome
        || repos.texts().was_texted(&sides.to.person, sides.yes.at)?;
    let words = if is_told {
        draft.words
    } else {
        with_the_way_out(&draft.words, &sides.to.header(now))
    };
    let text = from(&sides.to.company, &words);
    let (month, parts) = (month(&sides.merchant, now), parts(&text));
    let used = repos.texts().parts_in(&sides.merchant.id, &month)?;
    if used.saturating_add(parts) > sides.account.monthly_parts {
        return Ok(Next::Nothing);
    }
    let row = TextRow {
        effect: effect.clone(),
        person: sides.to.person,
        merchant: sides.merchant.id,
        kind: draft.kind,
        month,
        parts,
        state: TextState::Sending,
        outside_id: None,
        at: now,
    };
    repos.texts().keep_text(&row)?;
    let to = sides.phone;
    Ok(Next::Send(Box::new(Ready {
        row,
        account: sides.account,
        text: OutgoingText { to, text },
    })))
}

fn prepare(
    wanted: Wanted<'_>,
    effect: &Id<EffectRow>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Next, DbFault> {
    if was_begun(effect, repos)? {
        return Ok(Next::Nothing);
    }
    // Their record may have gone into another one since this was planned.
    let person = &repos.joining().now_of(wanted.person)?;
    let Some(sides) = sides(Wanted { person, ..wanted }, repos)? else {
        return Ok(Next::Nothing);
    };
    let Some(draft) = draft(wanted.about, &sides, repos, now)? else {
        return Ok(Next::Nothing);
    };
    let at = text_at(now, draft.matter, &draft.zone);
    if at > now {
        return Ok(Next::Wait(at));
    }
    begin((sides, draft), effect, repos, now)
}

/// The keys no longer work, unless there are new ones by now.
fn keys_refused(used: &TextAccountRow, repos: &dyn Repos, now: Timestamp) -> Result<(), DbFault> {
    let account = working(&used.merchant, repos)?;
    let Some(account) = account.filter(|account| account.sealed == used.sealed) else {
        return Ok(());
    };
    let state = AccountState::NeedsSignIn;
    let account = TextAccountRow { state, ..account };
    repos.texts().keep_text_account(&account, now)?;
    let event = DomainEvent::TextAccountMoved {
        merchant: account.merchant,
        to: state,
    };
    repos.events().add(&event, &BY, now)
}

fn settle_refused(
    (row, account): (TextRow, &TextAccountRow),
    (phone, fault): (&Phone, &ServiceFault),
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<(), DbFault> {
    match fault.kind {
        // It never left, and the next try begins anew.
        FaultKind::RateLimited | FaultKind::Down => {
            return repos.texts().forget_text(&row.effect);
        }
        FaultKind::SignIn => keys_refused(account, repos, now)?,
        FaultKind::Refused | FaultKind::NotFound | FaultKind::ChangedFormat => {
            let code = fault.code.as_ref().map(SafeCode::as_str);
            if code == Some(THEY_STOPPED) {
                stop(phone, repos, (&BY, now))?;
            }
        }
    }
    let state = TextState::Refused;
    repos.texts().keep_text(&TextRow { state, ..row })
}

fn settle(
    ready: &Ready,
    written: &Written<TextTaken>,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<(), DbFault> {
    let Ready { row, account, text } = ready;
    let row = row.clone();
    match written {
        Written::Done(taken) => repos.texts().keep_text(&TextRow {
            state: TextState::Sent,
            outside_id: Some(taken.id.clone()),
            ..row
        }),
        Written::Maybe(_) => {
            let state = TextState::Unknown;
            repos.texts().keep_text(&TextRow { state, ..row })
        }
        Written::Not(fault) => settle_refused((row, account), (&text.to, fault), repos, now),
    }
}

fn outcome(written: Written<TextTaken>, now: Timestamp, attempt: u32) -> EffectResult {
    match written {
        Written::Done(_) => EffectResult::Done,
        // There is an email too, so a lost answer is left at that.
        Written::Maybe(fault) => EffectResult::Failed(fault),
        Written::Not(fault) => match fault.kind {
            FaultKind::Down | FaultKind::RateLimited => result(Written::Not(fault), now, attempt),
            // The page of the account says so. This text would be too late once that is mended.
            FaultKind::SignIn
            | FaultKind::Refused
            | FaultKind::NotFound
            | FaultKind::ChangedFormat => EffectResult::Failed(fault),
        },
    }
}

/// Plans it again for the morning, if that is not too late.
fn wait(
    wanted: Wanted<'_>,
    (claimed, at): (&ClaimedEffect, Timestamp),
    repos: &dyn Repos,
    (ids, now): (&dyn IdSource, Timestamp),
) -> Result<(), DbFault> {
    if at >= claimed.give_up_at {
        return Ok(());
    }
    let plan = Plan {
        person: wanted.person,
        merchant: wanted.merchant,
        about: wanted.about.clone(),
        run_after: at,
        until: claimed.give_up_at,
        once_key: format!("text-later:{}", claimed.id),
    };
    plan.add(repos, (ids, now))
}

pub(crate) async fn send(
    outside: Outside<'_>,
    wanted: Wanted<'_>,
    claimed: &ClaimedEffect,
) -> Result<EffectResult, DbFault> {
    let now = outside.clock.now();
    if claimed.give_up_at <= now {
        return Ok(EffectResult::Dropped);
    }
    let mut next = Next::Nothing;
    outside.store.change(&mut |repos| {
        next = prepare(wanted, &claimed.id, repos, now)?;
        if let Next::Wait(at) = next {
            wait(wanted, (claimed, at), repos, (outside.ids, now))?;
        }
        Ok(Ending::Keep)
    })?;
    let Next::Send(ready) = next else {
        return Ok(EffectResult::Dropped);
    };
    let root = &outside.secrets.root;
    let Some(account) = open(&ready.account, root, outside.texting)? else {
        return Ok(EffectResult::Dropped);
    };
    let written = account.send(&ready.text).await;
    let now = outside.clock.now();
    outside.store.change(&mut |repos| {
        settle(&ready, &written, repos, now)?;
        Ok(Ending::Keep)
    })?;
    Ok(outcome(written, now, claimed.attempt))
}
