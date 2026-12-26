//! Carries out what was wished for, after the change that wished it was saved.

use jiff::{SignedDuration, Timestamp};
use openmind_core::contact::Email;
use openmind_core::id::{Challenge, Id, Person, SocialPost, StoredFile};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::locale::Locale;
use openmind_core::sign_in::{Used, after, code};
use openmind_ports::ambient::Clock;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{ClaimedEffect, Effect, EffectResult, Notice};
use openmind_ports::files::{FilePart, Files};
use openmind_ports::messages::{MessageSender, OutgoingMessage};
use openmind_ports::repos::sign_in::ChallengeKind;
use openmind_ports::repos::{Ending, Repos, Store};
use openmind_ports::service::{FaultKind, ServiceFault, Written};

use crate::marketing::clips;
use crate::marketing::reminders;
use crate::telling::{self, sending};
use crate::words;

/// How long one try may take before another copy of the runner may start it again.
const LEASE: SignedDuration = SignedDuration::from_secs(60);
const AT_ONCE: u8 = 4;
/// Something due may have to wait for another in its lane, so we do not ask again at once.
const PAUSE: SignedDuration = SignedDuration::from_secs(5);
const LONGEST_WAIT: SignedDuration = SignedDuration::from_hours(1);
/// Then the alarm comes back for the rest, so a request never waits behind a long line.
const MOST_ROUNDS: u8 = 10;

/// The outside world, as the runner needs it.
#[derive(Clone, Copy)]
pub struct Outside<'a> {
    pub store: &'a dyn Store,
    pub clock: &'a dyn Clock,
    pub root: &'a RootKey,
    pub messages: &'a dyn MessageSender,
    pub files: &'a dyn Files,
}

impl std::fmt::Debug for Outside<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Outside(..)")
    }
}

/// Runs what is due. Answers when to come back, an hour from now at the latest.
pub async fn run_due(outside: Outside<'_>) -> Result<Timestamp, DbFault> {
    for _ in 0..MOST_ROUNDS {
        let claimed = claim(outside)?;
        if claimed.is_empty() {
            break;
        }
        for effect in claimed {
            let result = run(outside, &effect).await?;
            let result = in_time(result, effect.give_up_at);
            outside.store.change(&mut |repos| {
                repos.effects().settle(&effect.id, &result)?;
                Ok(Ending::Keep)
            })?;
        }
    }
    let soonest = after(outside.clock.now(), PAUSE);
    due(outside).map(|due| due.max(soonest))
}

/// When something is due next, an hour from now at the latest.
pub fn due(outside: Outside<'_>) -> Result<Timestamp, DbFault> {
    let mut due = None;
    outside.store.look(&mut |repos| {
        due = repos.effects().next_due()?;
        Ok(())
    })?;
    let latest = after(outside.clock.now(), LONGEST_WAIT);
    Ok(due.map_or(latest, |due| due.min(latest)))
}

fn claim(outside: Outside<'_>) -> Result<Vec<ClaimedEffect>, DbFault> {
    let now = outside.clock.now();
    let mut claimed = Vec::new();
    outside.store.change(&mut |repos| {
        claimed = repos.effects().claim_due(now, after(now, LEASE), AT_ONCE)?;
        Ok(Ending::Keep)
    })?;
    Ok(claimed)
}

fn in_time(result: EffectResult, give_up_at: Timestamp) -> EffectResult {
    match result {
        EffectResult::TryAgain { at, fault } if at >= give_up_at => EffectResult::Failed(fault),
        EffectResult::TryAgain { .. }
        | EffectResult::Done
        | EffectResult::NeedsPerson(_)
        | EffectResult::Failed(_)
        | EffectResult::Dropped => result,
    }
}

async fn run(outside: Outside<'_>, claimed: &ClaimedEffect) -> Result<EffectResult, DbFault> {
    if let Effect::DeleteFile { file, parts } = &claimed.effect {
        let deleted = delete(outside.files, file, *parts).await;
        return Ok(result(deleted, outside.clock.now(), claimed.attempt));
    }
    if let Effect::GiveUpClip(file) = &claimed.effect {
        let given_up = clips::give_up((outside.store, outside.files), file).await?;
        return Ok(result(given_up, outside.clock.now(), claimed.attempt));
    }
    let mut message = None;
    // What it came to when there is nothing to send.
    let mut without = EffectResult::Dropped;
    outside.store.change(&mut |repos| {
        message = match &claimed.effect {
            Effect::SendSignInCode(challenge) => sign_in_code(repos, outside, challenge)?,
            Effect::SendNotice { person, notice } => notice_to(repos, person, *notice)?,
            Effect::SendLastNotice {
                person,
                address,
                notice,
            } => last_notice(repos, outside, (person, address), *notice)?,
            Effect::TellOfBookings(person) => {
                sending::news(repos, person, &claimed.id, outside.clock.now())?
            }
            Effect::RemindOfVisit { booking, starts_at } => {
                sending::reminder(repos, booking, *starts_at, outside.clock.now())?
            }
            Effect::TellOfRequest {
                person,
                request,
                version,
            } => {
                telling::requests::letter(repos, person, (request, *version), outside.clock.now())?
            }
            Effect::RemindToPost { post, at } => time_to_post(repos, outside, post, *at)?,
            Effect::DeleteFile { .. } | Effect::GiveUpClip(_) => None,
            Effect::ForgetVisitors(experiment) => {
                repos.experiments().forget_units(experiment)?;
                without = EffectResult::Done;
                None
            }
        };
        Ok(Ending::Keep)
    })?;
    let Some(message) = message else {
        return Ok(without);
    };
    let written = outside.messages.send(&message).await;
    Ok(result(written, outside.clock.now(), claimed.attempt))
}

/// All its parts, up to the first that stays.
pub(crate) async fn delete(files: &dyn Files, file: &Id<StoredFile>, parts: u32) -> Written<()> {
    for number in 0..parts {
        let file = file.clone();
        let deleted = files.delete(&FilePart { file, number }).await;
        if deleted != Written::Done(()) {
            return deleted;
        }
    }
    Written::Done(())
}

/// `None` when the code would no longer help.
fn sign_in_code(
    repos: &dyn Repos,
    outside: Outside<'_>,
    challenge: &Id<Challenge>,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let row = repos
        .sign_in()
        .challenge(ChallengeKind::EmailCode, challenge)?;
    let (Some(row), Some(company)) = (row, repos.company().get()?) else {
        return Ok(None);
    };
    if row.facts.used == Used::Yes || row.facts.expires_at <= outside.clock.now() {
        return Ok(None);
    }
    let to: Email = address(outside.root, row.data.sealed.as_deref())?;
    let language: Option<Locale> = row.data.language.and_then(|language| language.parse().ok());
    let language = language.unwrap_or(company.default_locale);
    let letter = words::sign_in_code(&language, &company.name, &code(outside.root, challenge));
    Ok(Some(message(to, letter)))
}

/// `None` for someone who has no email address any more.
fn notice_to(
    repos: &dyn Repos,
    person: &Id<Person>,
    notice: Notice,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let (mailbox, company) = (repos.people().mailbox(person)?, repos.company().get()?);
    Ok(mailbox.zip(company).map(|(mailbox, company)| {
        let language = mailbox.language.unwrap_or(company.default_locale);
        message(
            mailbox.email,
            words::notice(&language, &company.name, notice),
        )
    }))
}

/// To the address that was theirs. They may be the only one who knows that this is wrong.
fn last_notice(
    repos: &dyn Repos,
    outside: Outside<'_>,
    (person, sealed): (&Id<Person>, &str),
    notice: Notice,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let Some(company) = repos.company().get()? else {
        return Ok(None);
    };
    let fault = DbFault::Corrupt {
        column: "effect_json",
    };
    let opened = outside
        .root
        .open(Purpose::OldAddress, person.as_str(), sealed);
    let to: Option<Email> = opened.ok().and_then(|to| to.reveal().parse().ok());
    let mailbox = repos.people().mailbox(person)?;
    let language = mailbox.and_then(|mailbox| mailbox.language);
    let language = language.unwrap_or(company.default_locale);
    let letter = words::notice(&language, &company.name, notice);
    Ok(Some(message(to.ok_or(fault)?, letter)))
}

/// `None` when the post has another time by now, or nobody works on it any more.
fn time_to_post(
    repos: &dyn Repos,
    outside: Outside<'_>,
    post: &Id<SocialPost>,
    at: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let Some(post) = reminders::come_due(repos, post, at, outside.clock.now())? else {
        return Ok(None);
    };
    let letter = reminders::letter(repos, &post)?;
    Ok(letter.map(|(mailbox, letter)| message(mailbox.email, letter)))
}

fn message(to: Email, letter: words::Letter) -> OutgoingMessage {
    OutgoingMessage {
        to,
        subject: letter.subject,
        text: letter.text,
        calendar: None,
    }
}

/// The address a sign-in code goes to.
pub(crate) fn address(root: &RootKey, sealed: Option<&str>) -> Result<Email, DbFault> {
    let fault = DbFault::Corrupt {
        column: "data_json",
    };
    sealed
        .and_then(|sealed| root.open(Purpose::SignInAddress, "", sealed).ok())
        .and_then(|address| address.reveal().parse().ok())
        .ok_or(fault)
}

/// Every effect so far may be sent twice, so a lost answer is simply tried again.
fn result(written: Written<()>, now: Timestamp, attempt: u32) -> EffectResult {
    let again = |fault: ServiceFault| EffectResult::TryAgain {
        at: after(now, fault.retry_after.unwrap_or_else(|| wait(attempt))),
        fault,
    };
    match written {
        Written::Done(()) => EffectResult::Done,
        Written::Maybe(fault) => again(fault),
        Written::Not(fault) => match fault.kind {
            FaultKind::Down | FaultKind::RateLimited => again(fault),
            FaultKind::SignIn => EffectResult::NeedsPerson(fault),
            FaultKind::Refused | FaultKind::NotFound | FaultKind::ChangedFormat => {
                EffectResult::Failed(fault)
            }
        },
    }
}

/// 10 seconds, then twice as long each time, up to an hour.
fn wait(attempt: u32) -> SignedDuration {
    let doubled = 1_i64.checked_shl(attempt.saturating_sub(1)).unwrap_or(360);
    SignedDuration::from_secs(doubled.min(360).saturating_mul(10))
}
