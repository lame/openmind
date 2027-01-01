//! What the website's server passes on from the old system: how many places a class has left, and
//! what one signed-in client booked and has left on passes. We keep both answers, and say only
//! that it was taken.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::imports::{
    AnswerKeyMade, EndAnswerKey, MakeAnswerKey, SaidDifference, SaidThere,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::Need;
use openmind_core::booking::BookingState;
use openmind_core::id::{Id, Import, Person, Service, Session};
use openmind_core::import::answers::{
    ClassHere, ClientCheck, OldAnswer, OldPassLeft, OldPlaceLeft, OldSaid, PlaceCheck, SaidAbout,
    SaidKind, SaidSide, compare_client, compare_places, is_in_class_window, is_in_pass_window,
    is_in_time, is_skipped, is_still_to_come, keep_pass_difference, left_as_said,
};
use openmind_core::import::columns::Field;
use openmind_core::import::plan::ImportState;
use openmind_core::import::{FutureUses, ImportPart, Verdict};
use openmind_core::keys::{same, token, token_hash};
use openmind_core::pass::{PassState, UsesLeft};
use openmind_core::schedule::SessionState;
use openmind_core::secret::Secret;
use openmind_ports::database::DbFault;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::imports::{ImportRow, Outside, StagedRow};
use openmind_ports::repos::old_answers::{AnswerKeyRow, AnswerRow};
use openmind_ports::repos::old_notices::HeardNotice;
use openmind_ports::repos::passes::NamedPass;
use openmind_ports::repos::schedule::SessionRow;
use openmind_ports::repos::{Ending, Repos, Store};

use super::{direct, found, runs_it};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Stop};
use crate::passes::worth::{earliest_today, state_shown};
use crate::schedule::places_left;

/// Below what the website's server sends its answers.
pub const ADDRESS: &str = "answers/";
/// No body of an answer is longer than this.
pub const LONGEST_BODY: usize = 64 * 1024;
/// How many differences the page shows at most.
const MOST_DIFFERENCES: u32 = 50;
/// What every key of such a server begins with.
const KEY: &str = "oak.";
/// Places left in a class, with what the class is and when it starts.
type OurPlace = (u32, (Id<Service>, Timestamp));
/// A booking row with ours and its class.
type Coming = (StagedRow, BookingRow, SessionRow);
/// A pass of ours by its old id, with the visits left.
type FoundPass = (String, Option<u32>);
/// What the old system answered about one client, with the windows that it named.
#[derive(Clone, Copy)]
struct SaidClient<'a> {
    client_id: &'a str,
    classes_until: Timestamp,
    passes_since: Date,
    classes: &'a [String],
    passes: &'a [OldPassLeft],
}

/// What became of an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Taken,
    /// No such import, no key, or another key.
    NotAllowed,
    /// The body is not of the shape of an answer.
    Unreadable,
}

impl Command for MakeAnswerKey {
    type Done = AnswerKeyMade;
    const FACTS: Facts = Facts {
        name: "make_answer_key",
        path: "/api/v1/imports/answer-key",
        title: "Make a key for the website's answers",
        description: "Makes the key with which the studio's website passes on what the old system answered about places and clients. The website sends it in `Openmind-Answer-Key` to the address, and only that. It is shown once, and a new one replaces it at once.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            import_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        runs_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AnswerKeyMade, Stop> {
        let import = found(&self.import_id, repos)?;
        if !matches!(import.state, ImportState::Open | ImportState::Applied) {
            return Err(ProblemCode::NotOpen.into());
        }
        let key = format!("{KEY}{}", token(ask.random()).reveal());
        let row = AnswerKeyRow {
            key_hash: token_hash(&key),
            made_at: ask.now,
            made_by: ask.person()?.clone(),
            last_at: None,
            skipped: 0,
            unknown: 0,
        };
        repos.old_answers().keep_key(&import.id, &row)?;
        super::note(&import.id, repos, ask)?;
        let address = format!("{}/hooks/answers/{}", ask.origin, import.id);
        Ok(AnswerKeyMade {
            key: Token(Secret::new(key)),
            address,
        })
    }
}

impl Command for EndAnswerKey {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_answer_key",
        path: "/api/v1/imports/answer-key/end",
        title: "End the website's answer key",
        description: "The website's server may no longer pass on what the old system answered.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            import_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        runs_it()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let import = found(&self.import_id, repos)?;
        if !matches!(import.state, ImportState::Open | ImportState::Applied) {
            return Err(ProblemCode::NotOpen.into());
        }
        repos.old_answers().end_key(&import.id)?;
        super::note(&import.id, repos, ask)?;
        Ok(Done {})
    }
}

/// Takes one answer from the website's server, after its key was checked.
pub fn hear(
    store: &dyn Store,
    ask: &Ask<'_>,
    name: &str,
    (given, body): (Option<&str>, &[u8]),
) -> Result<News, DbFault> {
    let Ok(id) = name.parse::<Id<Import>>() else {
        return Ok(News::NotAllowed);
    };
    let mut news = News::NotAllowed;
    store.change(&mut |repos| {
        let kept = repos.old_answers().key(&id)?;
        let import = repos.imports().get(&id)?;
        let stored = kept.as_ref().map_or("", |key| key.key_hash.as_str());
        let given = token_hash(given.unwrap_or_default());
        let is_good = same(stored.as_bytes(), given.as_bytes());
        let (Some(import), Some(_key)) = (import, kept.filter(|_| is_good)) else {
            return Ok(Ending::Undo);
        };
        let answer: OldAnswer = match serde_json::from_slice::<OldAnswer>(body) {
            Ok(answer) if answer.is_well_formed() => answer,
            _ => {
                news = News::Unreadable;
                return Ok(Ending::Undo);
            }
        };
        news = News::Taken;
        if import.state != ImportState::Applied || !is_in_time(answer.at, ask.now) {
            repos.old_answers().touched(&id, ask.now, (0, 0))?;
            return Ok(Ending::Keep);
        }
        let (rows, skipped, unknown) = if is_busy(&import, repos)? {
            (Vec::new(), named_count(&answer.said), 0)
        } else {
            compare(repos, &import, &answer, answer.at)?
        };
        for row in &rows {
            repos.old_answers().keep(&id, row)?;
        }
        repos
            .old_answers()
            .touched(&id, ask.now, (skipped, unknown))?;
        Ok(Ending::Keep)
    })?;
    Ok(news)
}

fn is_busy(import: &ImportRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    if import.step.is_some() || import.fault.is_some() {
        return Ok(true);
    }
    repos.imports().has_waiting(&import.id)
}

fn named_count(said: &OldSaid) -> u32 {
    match said {
        OldSaid::Places { classes } => u32::try_from(classes.len()).unwrap_or(u32::MAX),
        OldSaid::Client { .. } => 1,
    }
}

fn compare(
    repos: &dyn Repos,
    import: &ImportRow,
    answer: &OldAnswer,
    at: Timestamp,
) -> Result<(Vec<AnswerRow>, u32, u32), DbFault> {
    match &answer.said {
        OldSaid::Places { classes } => places(repos, import, classes, at),
        OldSaid::Client {
            client_id,
            classes_until,
            passes_since,
            classes,
            passes,
        } => client(
            repos,
            import,
            SaidClient {
                client_id,
                classes_until: *classes_until,
                passes_since: *passes_since,
                classes,
                passes,
            },
            at,
        ),
    }
}

fn places(
    repos: &dyn Repos,
    import: &ImportRow,
    classes: &[OldPlaceLeft],
    at: Timestamp,
) -> Result<(Vec<AnswerRow>, u32, u32), DbFault> {
    let lost = lost_booking_classes(repos, import)?;
    let mut skipped = BTreeSet::new();
    let mut ours = BTreeMap::new();
    let mut about = BTreeMap::new();
    let mut kept = Vec::new();
    for one in classes {
        if class_moved(repos, import, &one.class_id)? {
            continue;
        }
        if lost.contains(&one.class_id) || skipped_class(repos, import, &one.class_id)? {
            skipped.insert(one.class_id.clone());
        }
        if let Some((left, class)) = our_places(repos, import, &one.class_id, at)? {
            ours.insert(one.class_id.clone(), left);
            about.insert(one.class_id.clone(), class);
        }
        kept.push(one.clone());
    }
    let checks = compare_places(&kept, &ours, &skipped);
    let mut rows = Vec::new();
    let mut did_skip = 0_u32;
    let mut unknown = 0_u32;
    for check in checks {
        match check {
            PlaceCheck::Skipped { .. } => did_skip = did_skip.saturating_add(1),
            PlaceCheck::Unknown { .. } => unknown = unknown.saturating_add(1),
            PlaceCheck::Compared {
                class_id,
                theirs,
                ours,
                differs,
            } => {
                let class = about.get(&class_id).cloned();
                rows.push(AnswerRow {
                    about: SaidKind::Places,
                    outside_id: class_id,
                    class,
                    at,
                    theirs: SaidSide::Places { left: theirs },
                    ours: SaidSide::Places { left: ours },
                    differs,
                    differs_since: None,
                });
            }
        }
    }
    Ok((rows, did_skip, unknown))
}

fn client(
    repos: &dyn Repos,
    import: &ImportRow,
    said: SaidClient<'_>,
    at: Timestamp,
) -> Result<(Vec<AnswerRow>, u32, u32), DbFault> {
    let heard = heard_of_client(repos, import, said.client_id)?;
    if is_client_skipped(import, &heard) {
        return Ok((Vec::new(), 1, 0));
    }
    if client_unknown(repos, import, said.client_id)? {
        return Ok((Vec::new(), 0, 1));
    }
    let compares_passes = heard.is_empty();
    let class_here = class_heres(repos, import, said.classes, at)?;
    let our_classes = our_client_classes(repos, import, (said.client_id, said.classes_until), at)?;
    let kept = if compares_passes {
        None
    } else {
        repos
            .old_answers()
            .answer(&import.id, SaidKind::Client, said.client_id)?
    };
    let (said_passes, our_passes, unknown, moved_passes) = if compares_passes {
        let (kept, moved, unknown) = kept_passes(repos, import, said.passes)?;
        let our_passes = our_client_passes(repos, import, &said, at)?;
        (kept, our_passes, unknown, moved)
    } else {
        (Vec::new(), BTreeMap::new(), 0, false)
    };
    if all_moved(
        said.classes,
        (moved_passes, &said_passes),
        &class_here,
        (&our_classes, &our_passes),
    ) {
        return Ok((Vec::new(), 0, unknown));
    }
    let passes = compares_passes.then_some((said_passes.as_slice(), &our_passes));
    match compare_client(said.classes, passes, &class_here, &our_classes) {
        ClientCheck::Unknown => Ok((Vec::new(), 0, 1)),
        ClientCheck::Compared {
            theirs,
            ours,
            differs,
        } => {
            let kept = kept.as_ref().map(|row| (&row.theirs, &row.ours));
            let (theirs, ours, differs) = keep_pass_difference((theirs, ours, differs), kept);
            let row = AnswerRow {
                about: SaidKind::Client,
                outside_id: said.client_id.to_owned(),
                class: None,
                at,
                theirs,
                ours,
                differs,
                differs_since: None,
            };
            Ok((vec![row], 0, unknown))
        }
    }
}

fn one<T>(rows: Vec<T>) -> Option<T> {
    rows.into_iter().next()
}

fn all_moved(
    classes: &[String],
    (moved_passes, said_passes): (bool, &[OldPassLeft]),
    class_here: &BTreeMap<String, ClassHere>,
    (our_classes, our_passes): (&BTreeSet<String>, &BTreeMap<String, Option<u32>>),
) -> bool {
    let had_moved = classes
        .iter()
        .any(|id| class_here.get(id) == Some(&ClassHere::Moved))
        || moved_passes;
    if !had_moved || !our_classes.is_empty() || !our_passes.is_empty() {
        return false;
    }
    let classes_moved = classes
        .iter()
        .all(|id| class_here.get(id) == Some(&ClassHere::Moved));
    classes_moved && said_passes.is_empty()
}

fn daily_since(import: &ImportRow) -> Timestamp {
    import.fetched.as_ref().map_or(Timestamp::MIN, |fetched| {
        fetched.began_at.unwrap_or(fetched.at)
    })
}

fn skipped_class(repos: &dyn Repos, import: &ImportRow, class_id: &str) -> Result<bool, DbFault> {
    let heard = repos
        .old_notices()
        .heard_of_class(&import.id, class_id, daily_since(import))?;
    let heard: Vec<_> = heard
        .into_iter()
        .map(|at| (Some(class_id.to_owned()), at))
        .collect();
    Ok(is_skipped(import.fetched.as_ref(), &heard))
}

fn lost_booking_classes(
    repos: &dyn Repos,
    import: &ImportRow,
) -> Result<BTreeSet<String>, DbFault> {
    let classes = repos.imports().lost_booking_classes(&import.id)?;
    Ok(classes.into_iter().collect())
}

fn heard_of_client(
    repos: &dyn Repos,
    import: &ImportRow,
    client_id: &str,
) -> Result<Vec<HeardNotice>, DbFault> {
    repos
        .old_notices()
        .heard_of_client(&import.id, client_id, daily_since(import))
}

fn is_client_skipped(import: &ImportRow, heard: &[HeardNotice]) -> bool {
    let heard: Vec<_> = heard
        .iter()
        .map(|one| (one.class.clone(), one.at))
        .collect();
    is_skipped(import.fetched.as_ref(), &heard)
}

fn client_unknown(repos: &dyn Repos, import: &ImportRow, client_id: &str) -> Result<bool, DbFault> {
    let rows = repos
        .imports()
        .find(&import.id, ImportPart::People, Outside::Id(client_id))?;
    let person = rows
        .into_iter()
        .find_map(|row| row.our_id)
        .and_then(|id| id.parse::<Id<Person>>().ok());
    let Some(person) = person else {
        return Ok(true);
    };
    Ok(repos.people().name(&person)?.is_none())
}

fn session_row(
    repos: &dyn Repos,
    import: &ImportRow,
    class_id: &str,
) -> Result<Option<StagedRow>, DbFault> {
    let found = repos
        .imports()
        .find(&import.id, ImportPart::Sessions, Outside::Id(class_id))?;
    Ok(one(found))
}

fn class_moved(repos: &dyn Repos, import: &ImportRow, class_id: &str) -> Result<bool, DbFault> {
    let row = session_row(repos, import, class_id)?;
    Ok(row.is_some_and(|row| row.is_ours))
}

fn session_of(repos: &dyn Repos, row: &StagedRow) -> Result<Option<SessionRow>, DbFault> {
    let Some(id) = row
        .our_id
        .as_deref()
        .and_then(|id| id.parse::<Id<Session>>().ok())
    else {
        return Ok(None);
    };
    repos.schedule().session(&id)
}

fn is_coming(session: &SessionRow, at: Timestamp) -> bool {
    session.state != SessionState::Finished && is_still_to_come(session.slot.starts_at, at)
}

fn our_places(
    repos: &dyn Repos,
    import: &ImportRow,
    class_id: &str,
    at: Timestamp,
) -> Result<Option<OurPlace>, DbFault> {
    let Some(row) = session_row(repos, import, class_id)? else {
        return Ok(None);
    };
    if row.is_ours {
        return Ok(None);
    }
    let Some(session) = session_of(repos, &row)? else {
        return Ok(None);
    };
    if !is_coming(&session, at) {
        return Ok(None);
    }
    let days = (session.slot.day, session.slot.day);
    let filled = repos.bookings().filled_between(&session.studio, days, at)?;
    let taken = filled.get(&session.id).copied().unwrap_or_default();
    let left = places_left(&session, taken);
    Ok(Some((left, (session.service, session.slot.starts_at))))
}

fn class_here(
    repos: &dyn Repos,
    import: &ImportRow,
    class_id: &str,
    at: Timestamp,
) -> Result<ClassHere, DbFault> {
    let Some(row) = session_row(repos, import, class_id)? else {
        return Ok(ClassHere::Unknown);
    };
    if row.is_ours {
        return Ok(ClassHere::Moved);
    }
    let Some(session) = session_of(repos, &row)? else {
        return Ok(if row.verdict == Verdict::Over {
            ClassHere::Past
        } else {
            ClassHere::Unknown
        });
    };
    Ok(if is_coming(&session, at) {
        ClassHere::Coming
    } else {
        ClassHere::Past
    })
}

fn class_heres(
    repos: &dyn Repos,
    import: &ImportRow,
    classes: &[String],
    at: Timestamp,
) -> Result<BTreeMap<String, ClassHere>, DbFault> {
    let mut found = BTreeMap::new();
    for class_id in classes {
        if !found.contains_key(class_id) {
            let here = class_here(repos, import, class_id, at)?;
            found.insert(class_id.clone(), here);
        }
    }
    Ok(found)
}

fn booking_of(repos: &dyn Repos, row: &StagedRow) -> Result<Option<BookingRow>, DbFault> {
    let Some(id) = row
        .our_id
        .as_deref()
        .and_then(|id| id.parse::<Id<openmind_core::id::Booking>>().ok())
    else {
        return Ok(None);
    };
    repos.bookings().get(&id)
}

fn is_pass_unsettled(row: &StagedRow) -> bool {
    row.our_id.is_none() || matches!(row.verdict, Verdict::Problem | Verdict::LeftOut)
}

fn kept_passes(
    repos: &dyn Repos,
    import: &ImportRow,
    passes: &[OldPassLeft],
) -> Result<(Vec<OldPassLeft>, bool, u32), DbFault> {
    let mut kept = Vec::new();
    let mut moved = false;
    let mut unknown = 0_u32;
    for pass in passes {
        let rows =
            repos
                .imports()
                .find(&import.id, ImportPart::Passes, Outside::Id(&pass.pass_id))?;
        match one(rows) {
            Some(row) if row.is_ours => moved = true,
            Some(row) if is_pass_unsettled(&row) => unknown = unknown.saturating_add(1),
            Some(_) => kept.push(pass.clone()),
            None => unknown = unknown.saturating_add(1),
        }
    }
    Ok((kept, moved, unknown))
}

fn our_client_classes(
    repos: &dyn Repos,
    import: &ImportRow,
    (client_id, classes_until): (&str, Timestamp),
    at: Timestamp,
) -> Result<BTreeSet<String>, DbFault> {
    let mut classes = BTreeSet::new();
    let bookings = coming_of(repos, import, client_id, (at, ImportPart::Bookings))?;
    for (row, _booking, session) in bookings {
        if !is_in_class_window(session.slot.starts_at, classes_until) {
            continue;
        }
        if let Some(class_id) = class_id_of(repos, import, &row, &session.id)? {
            classes.insert(class_id);
        }
    }
    Ok(classes)
}

fn is_live_booking(booking: &BookingRow) -> bool {
    !matches!(
        booking.state,
        BookingState::Waitlisted | BookingState::Cancelled | BookingState::LateCancelled
    )
}

fn coming_booking(
    repos: &dyn Repos,
    (row, at): (StagedRow, Timestamp),
) -> Result<Option<Coming>, DbFault> {
    if row.is_ours || !row.made {
        return Ok(None);
    }
    let Some(booking) = booking_of(repos, &row)? else {
        return Ok(None);
    };
    if !is_live_booking(&booking) {
        return Ok(None);
    }
    let Some(session) = repos.schedule().session(&booking.session)? else {
        return Ok(None);
    };
    if !is_coming(&session, at) {
        return Ok(None);
    }
    Ok(Some((row, booking, session)))
}

fn coming_of(
    repos: &dyn Repos,
    import: &ImportRow,
    client_id: &str,
    (at, part): (Timestamp, ImportPart),
) -> Result<Vec<Coming>, DbFault> {
    let mut found = Vec::new();
    let rows = repos.imports().of_client(&import.id, part, client_id)?;
    for row in rows {
        if let Some(one) = coming_booking(repos, (row, at))? {
            found.push(one);
        }
    }
    Ok(found)
}

fn add_held(
    repos: &dyn Repos,
    held: &mut BTreeMap<Id<openmind_core::id::Pass>, u32>,
    bookings: &[Coming],
) -> Result<(), DbFault> {
    for (_, booking, _) in bookings {
        let Some(used) = repos.passes().used_by(&booking.id)? else {
            continue;
        };
        let was = held.get(&used.pass).copied().unwrap_or(0);
        let count = was.saturating_add(u32::from(used.uses.get()));
        held.insert(used.pass, count);
    }
    Ok(())
}

fn held_by_pass(
    repos: &dyn Repos,
    bookings: &[Coming],
) -> Result<BTreeMap<Id<openmind_core::id::Pass>, u32>, DbFault> {
    let mut held = BTreeMap::new();
    add_held(repos, &mut held, bookings)?;
    Ok(held)
}

fn held_with_appointments(
    repos: &dyn Repos,
    import: &ImportRow,
    (client_id, at): (&str, Timestamp),
    mut held: BTreeMap<Id<openmind_core::id::Pass>, u32>,
) -> Result<BTreeMap<Id<openmind_core::id::Pass>, u32>, DbFault> {
    if import.future_uses != FutureUses::NotYet {
        return Ok(held);
    }
    let appointments = coming_of(repos, import, client_id, (at, ImportPart::Appointments))?;
    add_held(repos, &mut held, &appointments)?;
    Ok(held)
}

fn class_id_of(
    repos: &dyn Repos,
    import: &ImportRow,
    row: &StagedRow,
    session: &Id<Session>,
) -> Result<Option<String>, DbFault> {
    if let Some(class_id) = row.record.text(Field::SessionId) {
        return Ok(Some(class_id.to_owned()));
    }
    let found = repos
        .imports()
        .of_ours(&import.id, ImportPart::Sessions, session.as_str())?;
    Ok(found.map(|row| row.outside_id))
}

fn is_named_pass(passes: &[OldPassLeft], id: &str) -> bool {
    passes.iter().any(|one| one.pass_id == id)
}

fn is_hidden_pass(pass: &NamedPass, (today, named): (Date, bool)) -> bool {
    let is_over = matches!(
        state_shown(&pass.facts, today),
        PassState::Expired | PassState::Void
    );
    is_over && !named
}

fn pass_in_window(row: &StagedRow, since: Date) -> bool {
    let bought = row.record.day(Field::BoughtOn);
    let starts = row.record.day(Field::StartsOn);
    is_in_pass_window(bought, starts, since)
}

fn our_pass(
    repos: &dyn Repos,
    row: &StagedRow,
    said: &SaidClient<'_>,
    (today, held, future_uses): (
        Date,
        &BTreeMap<Id<openmind_core::id::Pass>, u32>,
        FutureUses,
    ),
) -> Result<Option<FoundPass>, DbFault> {
    if row.is_ours || is_pass_unsettled(row) {
        return Ok(None);
    }
    let Some(id) = row
        .our_id
        .as_deref()
        .and_then(|id| id.parse::<Id<openmind_core::id::Pass>>().ok())
    else {
        return Ok(None);
    };
    let Some(pass) = repos.passes().get(&id)? else {
        return Ok(None);
    };
    let named = is_named_pass(said.passes, &row.outside_id);
    // A website shows no pass that is over, so one that it left out is no difference.
    if is_hidden_pass(&pass, (today, named)) {
        return Ok(None);
    }
    if !named && !pass_in_window(row, said.passes_since) {
        return Ok(None);
    }
    let left = match pass.facts.left {
        UsesLeft::Unlimited => None,
        UsesLeft::Count(left) => Some(left),
    };
    let held = held.get(&id).copied().unwrap_or(0);
    let left = left_as_said(left, held, future_uses);
    Ok(Some((row.outside_id.clone(), left)))
}

fn our_client_passes(
    repos: &dyn Repos,
    import: &ImportRow,
    said: &SaidClient<'_>,
    at: Timestamp,
) -> Result<BTreeMap<String, Option<u32>>, DbFault> {
    let today = earliest_today(repos, at)?;
    let bookings = coming_of(repos, import, said.client_id, (at, ImportPart::Bookings))?;
    let held = held_by_pass(repos, &bookings)?;
    let held = held_with_appointments(repos, import, (said.client_id, at), held)?;
    let mut passes = BTreeMap::new();
    let rows = repos
        .imports()
        .of_client(&import.id, ImportPart::Passes, said.client_id)?;
    for row in rows {
        let placed = (today, &held, import.future_uses);
        if let Some((id, left)) = our_pass(repos, &row, said, placed)? {
            passes.insert(id, left);
        }
    }
    Ok(passes)
}

/// What the practice page says about the answers that the website's server passed on.
pub fn there(
    import: &ImportRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
    language: &str,
) -> Result<SaidThere, DbFault> {
    let key = repos.old_answers().key(&import.id)?;
    let (has_key, last_at, skipped, unknown) = key.as_ref().map_or((false, None, 0, 0), |key| {
        (true, key.last_at, key.skipped, key.unknown)
    });
    let hears_notices = direct::hears_notices(import, repos, ask)?;
    let sums = repos.old_answers().sums(&import.id, ask.now)?;
    let rows = repos
        .old_answers()
        .differences(&import.id, ask.now, MOST_DIFFERENCES)?;
    let mut differences = Vec::new();
    for row in rows {
        let Some(about) = about(repos, import, &row, language)? else {
            continue;
        };
        let since = row.differs_since.unwrap_or(row.at);
        differences.push(SaidDifference {
            about,
            at: row.at,
            since,
            theirs: row.theirs,
            ours: row.ours,
        });
    }
    Ok(SaidThere {
        address: format!("{}/hooks/answers/{}", ask.origin, import.id),
        has_key,
        hears_notices,
        last_at,
        places: sums.places,
        clients: sums.clients,
        skipped,
        unknown,
        differences,
    })
}

fn service_name(repos: &dyn Repos, id: &Id<Service>, language: &str) -> Result<String, DbFault> {
    let services = repos.services().all()?;
    let found = services.into_iter().find(|one| one.id == *id);
    let copy = found.and_then(|one| {
        let named = one.copy.get(language).or_else(|| one.copy.values().next());
        named.map(|copy| copy.name.clone())
    });
    Ok(copy.unwrap_or_default().as_typed().to_owned())
}

fn about(
    repos: &dyn Repos,
    import: &ImportRow,
    row: &AnswerRow,
    language: &str,
) -> Result<Option<SaidAbout>, DbFault> {
    match row.about {
        SaidKind::Places => {
            let Some((service, starts_at)) = row.class.as_ref() else {
                return Ok(None);
            };
            let name = service_name(repos, service, language)?;
            if name.trim().is_empty() {
                return Ok(None);
            }
            Ok(Some(SaidAbout::Class {
                name,
                starts_at: *starts_at,
            }))
        }
        SaidKind::Client => {
            let rows = repos.imports().find(
                &import.id,
                ImportPart::People,
                Outside::Id(&row.outside_id),
            )?;
            let person = one(rows)
                .and_then(|row| row.our_id)
                .and_then(|id| id.parse::<Id<Person>>().ok());
            let Some(person) = person else {
                return Ok(None);
            };
            let Some(name) = repos.people().name(&person)? else {
                return Ok(None);
            };
            let person_name = format!("{} {}", name.given, name.family);
            if person_name.trim().is_empty() {
                return Ok(None);
            }
            Ok(Some(SaidAbout::Client {
                person_id: person,
                person_name,
            }))
        }
    }
}
