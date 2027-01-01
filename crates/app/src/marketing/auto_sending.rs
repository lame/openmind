//! Plans the emails that send themselves once a day, and sends each if it is still true.

use std::collections::BTreeSet;

use jiff::civil::Date;
use jiff::tz::Offset;
use jiff::{SignedDuration, Timestamp};
use openmind_core::auto_email::{
    AskedOn, AutoOffer, LATELY, Occasion, days_from, due, good_time, is_due, once_key, page_token,
};
use openmind_core::campaign::{DeliveryState, in_language, is_same_tongue, may_hand_over_again};
use openmind_core::consent::Agreed;
use openmind_core::id::{AutoEmail, Id, Merchant, Person, Studio};
use openmind_core::locale::Locale;
use openmind_core::sign_in::after;
use openmind_core::studio::StudioState;
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{ClaimedEffect, Effect, EffectResult, NewEffect};
use openmind_ports::messages::MarketingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::auto_emails::{
    AmongClients, AutoEmailRow, AutoEmailToOne, Near, NearClient,
};
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::service::{IdempotencyKey, ServiceFault};
use serde::{Deserialize, Serialize};

use super::auto_emails::{rewards_friends, still_gives};
use super::sending::{
    Became, STOP_AT_ONCE, STOP_PAGE, TOO_MANY_REFUSED, became, costly_wait, ending_of, work,
};
use super::writing::{self, AutoFacts, PassValues};
use crate::action::Ask;
use crate::company::languages;
use crate::effects::{Outside, wait};
use crate::marketing::email_pictures;

/// Where someone pauses only the emails that ask them to come back.
pub const PAUSE_PAGE: &str = "/pause/";
/// Where someone answers, takes what is offered or chooses another language.
pub(super) const LETTER_PAGE: &str = "/hello/";
/// Long enough for one that did not get through in the evening to go out the next morning.
const GIVE_UP_AFTER: SignedDuration = SignedDuration::from_hours(30);
const EVERYONE: u32 = u32::MAX;

/// Whose clients, and when.
#[derive(Clone, Copy, Debug)]
pub(super) struct Asking<'a> {
    pub merchant: &'a Id<Merchant>,
    pub now: Timestamp,
    pub asked: AskedOn,
}

impl Asking<'_> {
    fn among(&self) -> AmongClients<'_> {
        let AskedOn {
            today,
            live_on,
            back,
        } = self.asked;
        AmongClients {
            merchant: self.merchant,
            now: self.now,
            lately_from: days_from(today, LATELY.saturating_neg()).max(live_on),
            passes_from: days_from(today, back.saturating_neg()),
        }
    }
}

/// The days between which something was, or will be, for the email to be due now. A day more on
/// each side, because studios have different clocks.
fn window((occasion, number): (Occasion, u16), asked: AskedOn) -> (Date, Date) {
    let number = i32::from(number);
    let longest = occasion.stays_due().saturating_add(asked.back);
    let (first, last) = if occasion.is_of_a_pass() {
        (number.saturating_sub(longest), number)
    } else {
        (
            number.saturating_add(longest).saturating_neg(),
            number.saturating_neg(),
        )
    };
    let (first, last) = (first.saturating_sub(1), last.saturating_add(1));
    (days_from(asked.today, first), days_from(asked.today, last))
}

/// Whose visits or passes make it worth a look whether this one is due.
fn near((occasion, number): (Occasion, u16), asked: AskedOn) -> Near {
    let (from, until) = window((occasion, number), asked);
    match occasion {
        Occasion::FirstVisit => Near::First(from, until),
        Occasion::StayedAway | Occasion::FreeClass => Near::Last(from, until),
        Occasion::PassEndsSoon | Occasion::PassEndsLast => Near::PassEnds(from, until),
        Occasion::BringFriend | Occasion::Review => Near::Visits(number),
    }
}

/// Everyone for whom it may be true.
pub(super) fn all_near(
    asking: Asking<'_>,
    one: (Occasion, u16),
    repos: &dyn Repos,
) -> Result<Vec<Id<Person>>, DbFault> {
    let near = near(one, asking.asked);
    repos
        .auto_emails()
        .near(asking.among(), near, None, EVERYONE)
}

/// What is true of one of them now.
pub(super) fn client(
    asking: Asking<'_>,
    person: &Id<Person>,
    repos: &dyn Repos,
) -> Result<Option<NearClient>, DbFault> {
    repos.auto_emails().client(asking.among(), person)
}

/// A studio of a merchant, with what it has turned on.
struct Writes {
    studio: Id<Studio>,
    zone: Zone,
    turned_on: Vec<(Occasion, u16)>,
}

fn studios_that_write(
    merchant: &Id<Merchant>,
    settings: &[AutoEmailRow],
    repos: &dyn Repos,
) -> Result<Vec<Writes>, DbFault> {
    let friends = rewards_friends(merchant, repos)?;
    let mut found = Vec::new();
    for studio in repos.places().studios()? {
        let rules = repos.places().rules(&studio.id)?;
        let is_theirs = rules.is_some_and(|rules| rules.merchant == *merchant);
        if !is_theirs || studio.state != StudioState::Open {
            continue;
        }
        let own = settings.iter().filter(|row| {
            row.is_on
                && row.studio == studio.id
                && (friends || row.occasion != Occasion::BringFriend)
        });
        let mut turned_on = Vec::new();
        for row in own {
            if still_gives(row, repos)? {
                turned_on.push((row.occasion, row.number));
            }
        }
        if !turned_on.is_empty() {
            found.push(Writes {
                studio: studio.id,
                zone: studio.time_zone,
                turned_on,
            });
        }
    }
    Ok(found)
}

/// When they ask, on the clock of a studio. `None` while the old system still keeps some of what
/// clients do, because then we don't know who stayed away or whose pass ends.
fn asked_at(zone: &Zone, merchant: &MerchantRow, now: Timestamp) -> Option<AskedOn> {
    let live_from = merchant.all_live_from()?;
    Some(AskedOn {
        today: zone.day(now),
        live_on: zone.day(live_from),
        back: 0,
    })
}

/// What one step looks at: who may be due for one email of one merchant, from someone on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct Step {
    merchant: Id<Merchant>,
    occasion: Occasion,
    number: u16,
    /// Whoever comes after them has not been looked at.
    after: Option<Id<Person>>,
}

/// Where the morning's look stopped. The next morning begins from the start, also if it never ended.
#[derive(Debug, Serialize, Deserialize)]
struct Stopped {
    day: Date,
    step: Step,
}

/// Each that sells something, with its studios that write.
type Writers = Vec<(MerchantRow, Vec<Writes>)>;

/// Who writes, and each email that is turned on there, once for all studios with the same number.
fn steps(
    settings: &[AutoEmailRow],
    repos: &dyn Repos,
) -> Result<(Writers, BTreeSet<Step>), DbFault> {
    let mut all = Writers::new();
    let mut steps = BTreeSet::new();
    for merchant in repos.books().merchants()? {
        let studios = studios_that_write(&merchant.id, settings, repos)?;
        let turned_on = studios.iter().flat_map(|studio| studio.turned_on.iter());
        steps.extend(turned_on.map(|(occasion, number)| Step {
            merchant: merchant.id.clone(),
            occasion: *occasion,
            number: *number,
            after: None,
        }));
        all.push((merchant, studios));
    }
    Ok((all, steps))
}

/// Looks at some of those for whom something may be due today, from where the last step stopped, and
/// plans it. Whether there are more.
pub(crate) fn plan(most: u32, repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let job = JobName::WriteToClients;
    let settings = repos.auto_emails().settings()?;
    if !ask.sends_marketing || !settings.iter().any(|row| row.is_on) {
        return Ok(false);
    }
    let today = Offset::UTC.to_datetime(ask.now).date();
    let cursor = repos.jobs().cursor(job)?;
    // One that can't be read is from an older version, or there is none.
    let stopped = cursor.and_then(|text| serde_json::from_str::<Stopped>(&text).ok());
    let stopped = stopped.filter(|stopped| stopped.day == today);
    let (merchants, steps) = steps(&settings, repos)?;
    let step = match stopped {
        // Also where it was turned off since. Then nobody is found due for it.
        Some(stopped) => Some(stopped.step),
        None => steps.first().cloned(),
    };
    let next = match &step {
        Some(step) => {
            let last = look((most, step), &merchants, repos, ask)?;
            let same = last.map(|last| Step {
                after: Some(last),
                ..step.clone()
            });
            let is_later = |other: &&Step| {
                (&other.merchant, other.occasion, other.number)
                    > (&step.merchant, step.occasion, step.number)
            };
            same.or_else(|| steps.iter().find(is_later).cloned())
        }
        None => None,
    };
    let is_more = next.is_some();
    let cursor = next.map(|step| serde_json::to_string(&Stopped { day: today, step }));
    let cursor = cursor.transpose().map_err(|_| DbFault::TooLarge)?;
    let cursor = cursor.unwrap_or_default();
    repos.jobs().set_cursor(job, &cursor, ask.now)?;
    Ok(is_more)
}

/// The last one it looked at, if there may be more.
fn look(
    (most, step): (u32, &Step),
    merchants: &[(MerchantRow, Vec<Writes>)],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<Id<Person>>, DbFault> {
    let mut merchants = merchants.iter();
    let Some((merchant, studios)) = merchants.find(|(one, _)| one.id == step.merchant) else {
        return Ok(None);
    };
    let Some(asked) = asked_at(&merchant.zone, merchant, ask.now) else {
        return Ok(None);
    };
    let asking = Asking {
        merchant: &merchant.id,
        now: ask.now,
        asked,
    };
    let near = near((step.occasion, step.number), asked);
    let after = step.after.as_ref();
    let people = repos
        .auto_emails()
        .near(asking.among(), near, after, most)?;
    for person in &people {
        let Some(client) = client(asking, person, repos)? else {
            continue;
        };
        let mut own = studios.iter();
        let own = own.find(|studio| Some(&studio.studio) == client.studio.as_ref());
        if let Some(studio) = own {
            plan_one(&client, (merchant, studio), repos, ask)?;
        }
    }
    let is_full = people.len() >= usize::try_from(most).unwrap_or(usize::MAX);
    Ok(people.into_iter().next_back().filter(|_| is_full))
}

/// Plans the most pressing one that is due for them, if there is one.
fn plan_one(
    client: &NearClient,
    (merchant, studio): (&MerchantRow, &Writes),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let Some(asked) = asked_at(&studio.zone, merchant, ask.now) else {
        return Ok(());
    };
    if !client.has_mailbox {
        return Ok(());
    }
    let had = repos.auto_emails().had(&client.person, None)?;
    let Some(occasion) = due(&studio.turned_on, &client.facts, &had, asked) else {
        return Ok(());
    };
    let pass = client.facts.pass.as_ref().map(|pass| pass.pass.clone());
    let one = AutoEmailToOne {
        id: ask.new_id()?,
        studio: studio.studio.clone(),
        person: client.person.clone(),
        occasion,
        pass: pass.filter(|_| occasion.is_of_a_pass()),
        state: DeliveryState::Queued,
        on: asked.today,
        first_sent_at: None,
    };
    let once_key = once_key(occasion, &one.person, one.pass.as_ref(), one.on);
    if !repos.auto_emails().add(&one, &once_key, ask.now)? {
        return Ok(());
    }
    let run_after = good_time(&studio.zone, ask.now);
    let effect = NewEffect {
        id: ask.new_id()?,
        once_key: format!("auto_email:{}", one.id),
        // One after the other, so a code to sign in with never waits for all of them. When one has to
        // wait until morning, no other studio waits with it.
        lane: format!("auto_emails:{}", studio.studio),
        effect: Effect::SendAutoEmail(one.id),
        merchant: Some(merchant.id.clone()),
        run_after,
        give_up_at: after(run_after, GIVE_UP_AFTER),
    };
    repos.effects().add(&effect, ask.now)?;
    Ok(())
}

/// What there is to know right before one goes out.
struct Now {
    one: AutoEmailToOne,
    setting: AutoEmailRow,
    client: NearClient,
    zone: Zone,
}

/// Reads it again. `None` if it is not true any more, or was turned off since. Also at night: one that
/// was held up until then is taken back, and the next morning's look finds it again.
fn still(one: AutoEmailToOne, repos: &dyn Repos, now: Timestamp) -> Result<Option<Now>, DbFault> {
    let settings = repos.auto_emails().settings()?;
    let rules = repos.places().rules(&one.studio)?;
    let merchants = repos.books().merchants()?.into_iter();
    let mut merchants =
        merchants.filter(|row| rules.as_ref().is_some_and(|r| r.merchant == row.id));
    let Some(merchant) = merchants.next() else {
        return Ok(None);
    };
    let studios = studios_that_write(&merchant.id, &settings, repos)?.into_iter();
    let own = |studio: &Writes| studio.studio == one.studio;
    let Some(studio) = studios.into_iter().find(own) else {
        return Ok(None);
    };
    let mut turned_on = studio.turned_on.iter();
    let number = turned_on.find(|(occasion, _)| *occasion == one.occasion);
    let is_day = good_time(&studio.zone, now) == now;
    let asked = asked_at(&studio.zone, &merchant, now).filter(|_| is_day);
    let Some((number, asked)) = number.zip(asked) else {
        return Ok(None);
    };
    let asking = Asking {
        merchant: &merchant.id,
        now,
        asked,
    };
    let client = client(asking, &one.person, repos)?;
    let had = repos.auto_emails().had(&one.person, Some(&one.id))?;
    let is_due = |client: &NearClient| {
        client.has_mailbox && is_due(*number, &client.facts, &had, asked) && is_same(&one, client)
    };
    let client = client.filter(is_due);
    let mut settings = settings.into_iter();
    let setting = settings.find(|row| row.studio == one.studio && row.occasion == one.occasion);
    Ok(client.zip(setting).map(|(client, setting)| Now {
        one,
        setting,
        client,
        zone: studio.zone,
    }))
}

fn is_same(one: &AutoEmailToOne, client: &NearClient) -> bool {
    let pass = client.facts.pass.as_ref().map(|pass| &pass.pass);
    one.pass.is_none() || one.pass.as_ref() == pass
}

/// In which languages that the company speaks the same email could be, for the line above it.
pub(super) fn others(
    setting: &AutoEmailRow,
    language: &Locale,
    repos: &dyn Repos,
) -> Result<Vec<Locale>, DbFault> {
    let mut tongues = Vec::new();
    let is_written = |one: &Locale| setting.letters.keys().any(|name| is_same_tongue(name, one));
    for one in languages(repos)? {
        let is_new = |known: &Locale| !is_same_tongue(known.as_str(), &one);
        if is_new(language) && is_written(&one) && tongues.iter().all(is_new) {
            tongues.push(one);
        }
    }
    Ok(tongues)
}

/// What it offers. One that is sent again offers what it did at first, because that may have arrived.
/// More time on a pass is not offered to someone who took it from an earlier email.
fn offer(now: &Now, repos: &dyn Repos) -> Result<Option<AutoOffer>, DbFault> {
    if now.one.first_sent_at.is_some() {
        let promise = repos.auto_emails().promise(&now.one)?;
        return Ok(promise.map(|promise| promise.offer));
    }
    match &now.setting.offer {
        Some(AutoOffer::MoreDays { .. }) if repos.auto_emails().has_more_time(&now.one)? => {
            Ok(None)
        }
        offer => Ok(offer.clone()),
    }
}

/// `None` for someone who has no address any more, and where the studio has none.
fn message(
    now: &Now,
    offer: Option<&AutoOffer>,
    repos: &dyn Repos,
    outside: Outside<'_>,
) -> Result<Option<MarketingMessage>, DbFault> {
    let column = "letters_json";
    let person = &now.one.person;
    let consent = repos.consents().marketing_email(person)?;
    let occasion = now.one.occasion;
    let agreed = if occasion.needs_a_yes() {
        Agreed::read(person.clone(), consent.as_ref())
    } else {
        Agreed::unless_refused(person.clone(), consent.as_ref())
    };
    let reader = repos.people().mailbox(person)?;
    let reader = reader.zip(repos.people().name(person)?);
    let ending = ending_of(&now.setting.studio, repos)?;
    let Some(((agreed, (mailbox, name)), ending)) = agreed.zip(reader).zip(ending) else {
        return Ok(None);
    };
    let own = mailbox.language.as_ref();
    let found = in_language(&now.setting.letters, own, &ending.company_language);
    let (language, letter) = found.ok_or(DbFault::Corrupt { column })?;
    let language: Locale = language.parse().map_err(|_| DbFault::Corrupt { column })?;
    let origin = now.setting.origin.as_deref().unwrap_or_default();
    let token = agreed.stop_token(&outside.secrets.root);
    let pause = format!("{origin}{PAUSE_PAGE}{token}");
    let stop = format!("{origin}{STOP_PAGE}{token}");
    let pass = now.client.facts.pass.as_ref().map(|pass| PassValues {
        visits_left: pass.visits_left,
        ends_on: pass.ends_on,
    });
    let page = page_token(&outside.secrets.root, &now.one.id);
    let page = format!("{origin}{LETTER_PAGE}{page}");
    let others = others(&now.setting, &language, repos)?;
    let root = &outside.secrets.root;
    let pictures = email_pictures::shown(&now.setting.pictures, repos, (origin, root))?;
    let written = writing::automatic(AutoFacts {
        letter,
        language: &language,
        given: &name.given,
        ending: &ending,
        stop: &stop,
        pause: &pause,
        pictures: &pictures,
        pass: pass.as_ref(),
        offer,
        occasion,
        link: now.setting.link.as_deref(),
        origin,
        page: &page,
        others: &others,
        is_test: false,
    });
    Ok(Some(MarketingMessage {
        to: mailbox.email,
        subject: written.subject,
        text: written.text,
        html: written.html,
        stop_at: format!("{origin}{STOP_AT_ONCE}{token}"),
        once: IdempotencyKey(now.one.id.to_string()),
        agreed,
    }))
}

/// One that is handed over now.
struct Handed {
    message: MarketingMessage,
    zone: Zone,
    /// It can't have arrived before.
    is_first: bool,
}

/// The email, if it is to go out. One that never will is taken out of the way, so that the client
/// can get another one, or this one when it comes true again.
fn next(
    id: &Id<AutoEmail>,
    give_up_at: Timestamp,
    (repos, now): (&dyn Repos, Timestamp),
    outside: Outside<'_>,
) -> Result<Option<Handed>, DbFault> {
    let Some(one) = repos.auto_emails().get(id)?.filter(is_open) else {
        return Ok(None);
    };
    let first = one.first_sent_at;
    let is_known = outside.messages.knows_marketing_again();
    let is_too_late = |first| !(is_known && may_hand_over_again(first, now));
    let is_late = now >= give_up_at || first.is_some_and(is_too_late);
    let still = if is_late {
        None
    } else {
        still(one, repos, now)?
    };
    let zone = still.as_ref().map(|now| now.zone.clone());
    let offer = still.as_ref().map(|now| offer(now, repos)).transpose()?;
    let offer = offer.flatten();
    let message = still.map(|now| message(&now, offer.as_ref(), repos, outside));
    let message = message.transpose()?;
    let message = message.flatten().zip(zone);
    match (&message, first) {
        (Some(_), _) => repos.auto_emails().hand_over(id, offer.as_ref(), now)?,
        (None, None) => repos.auto_emails().drop_it(id)?,
        // It may have arrived, so it counts as one they had.
        (None, Some(_)) => repos.auto_emails().settle(id, DeliveryState::Failed, now)?,
    }
    Ok(message.map(|(message, zone)| Handed {
        message,
        zone,
        is_first: first.is_none(),
    }))
}

fn is_open(one: &AutoEmailToOne) -> bool {
    matches!(one.state, DeliveryState::Queued | DeliveryState::Sending)
}

pub(crate) async fn send(
    outside: Outside<'_>,
    id: &Id<AutoEmail>,
    claimed: &ClaimedEffect,
) -> Result<EffectResult, DbFault> {
    let message = work(outside, |work| {
        next(id, claimed.give_up_at, (work.repos, work.now), outside)
    })?;
    let Some(handed) = message.flatten() else {
        return Ok(EffectResult::Dropped);
    };
    let settle = |state| {
        work(outside, |work| {
            work.repos.auto_emails().settle(id, state, work.now)
        })
    };
    let written = outside.messages.send_marketing(&handed.message).await;
    match became(written, outside.messages.knows_marketing_again()) {
        Became::Taken => {
            settle(DeliveryState::Sent)?;
            Ok(EffectResult::Done)
        }
        Became::Refused(fault) => {
            settle(DeliveryState::Failed)?;
            hold_up((fault, TOO_MANY_REFUSED), &handed.zone, outside)
        }
        Became::Lost(fault) => {
            settle(DeliveryState::Failed)?;
            hold_up((fault, 1), &handed.zone, outside)
        }
        Became::Waits { fault, is_nowhere } => {
            let is_nowhere = is_nowhere && handed.is_first;
            let pause = fault.retry_after.unwrap_or_else(|| wait(claimed.attempt));
            let at = good_time(&handed.zone, after(outside.clock.now(), pause));
            if is_nowhere {
                work(outside, |work| work.repos.auto_emails().take_back(id))?;
            }
            if at < claimed.give_up_at {
                return Ok(EffectResult::TryAgain { at, fault });
            }
            if is_nowhere {
                work(outside, |work| work.repos.auto_emails().drop_it(id))?;
            } else {
                settle(DeliveryState::Failed)?;
            }
            Ok(EffectResult::Failed(fault))
        }
    }
}

/// This email is over, but each of the others is work of its own and would go right after it. What
/// is to be tried again holds up its lane, so this one is, although there is nothing left to do.
/// How long depends on how many went the same way, and only from `most` of them on.
fn hold_up(
    (fault, most): (ServiceFault, u32),
    zone: &Zone,
    outside: Outside<'_>,
) -> Result<EffectResult, DbFault> {
    let failed = work(outside, |work| {
        let since = after(work.now, SignedDuration::from_hours(-24));
        work.repos.auto_emails().failed_in_a_row(since)
    })?;
    // This one is among them.
    let failed = failed.unwrap_or_default().max(1);
    if failed < most {
        return Ok(EffectResult::Done);
    }
    let tries = failed.saturating_sub(most).saturating_add(1);
    let pause = fault.retry_after.unwrap_or_else(|| costly_wait(tries));
    let at = good_time(zone, after(outside.clock.now(), pause));
    Ok(EffectResult::TryAgain { at, fault })
}
