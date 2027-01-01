//! Carries out what was wished for, after the change that wished it was saved.

use futures_util::future::{Either, join_all, select};
use futures_util::stream::{FuturesUnordered, StreamExt};
use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use openmind_core::contact::Email;
use openmind_core::id::{
    Challenge, Connection, FlagTest, Id, Merchant, Person, SocialPost, StoredFile,
};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::locale::Locale;
use openmind_core::sign_in::{Used, after, code};
use openmind_ports::ambient::{Clock, Entropy, IdSource};
use openmind_ports::apart::AsksCopy;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{ClaimedEffect, Effect, EffectResult, Lanes, Notice};
use openmind_ports::files::{FilePart, Files};
use openmind_ports::http::Pause;
use openmind_ports::linked::OutsideApps;
use openmind_ports::messages::{MessageSender, OutgoingMessage};
use openmind_ports::moving::{OldFault, OldInstances};
use openmind_ports::payments::PaymentAccounts;
use openmind_ports::repos::saved_cards::Payer;
use openmind_ports::repos::sign_in::ChallengeKind;
use openmind_ports::repos::{Ending, Repos, Store};
use openmind_ports::rooms::RoomHosts;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step, Written};
use openmind_ports::texts::Texting;
use openmind_ports::videos::VideoHosts;
use openmind_ports::websites::Websites;

use crate::action::Secrets;
use crate::card_accounts;
use crate::checkout::follow::{self, Answered, outcome};
use crate::checkout::{balance, give_back};
use crate::flags;
use crate::linked;
use crate::marketing::auto_sending;
use crate::marketing::clips;
use crate::marketing::reminders;
use crate::marketing::sending::{self as sending_marketing, Batch};
use crate::marketing::test_emails;
use crate::online;
use crate::outages::{self, Says};
use crate::pieces::{AT_ONCE, Pieces};
use crate::saved_cards;
use crate::sites::builds;
use crate::telling::{self, sending};
use crate::texts::planning::Beside;
use crate::texts::sending::{self as sending_texts, Wanted};
use crate::videos;
use crate::watch;
use crate::webhooks::sending as sending_news;
use crate::words;

/// How long one try may take before another copy of the runner may start it again.
const LEASE: SignedDuration = SignedDuration::from_secs(60);
/// Numbers that take longer to read are left, because after the lease someone else may send them too.
const READ_FOR: SignedDuration = SignedDuration::from_secs(40);
/// Others get their turn meanwhile.
/// Then it is tried again later, until it would come too late.
const TOO_LONG: ServiceFault = ServiceFault {
    service: Service::ReportsCopy,
    step: Step("reports_copy.numbers"),
    kind: FaultKind::Down,
    status: None,
    code: None,
    retry_after: None,
};
const BETWEEN_PIECES: SignedDuration = SignedDuration::from_millis(20);
/// Something due may have to wait for another in its lane, so we do not ask again at once.
const PAUSE: SignedDuration = SignedDuration::from_secs(5);
const LONGEST_WAIT: SignedDuration = SignedDuration::from_hours(1);
/// Then the alarm comes back for the rest, so a request never waits behind a long line.
const MOST_ROUNDS: u8 = 10;
/// While one service is slow, something new may have to go to another.
const LOOK_EVERY: SignedDuration = SignedDuration::from_secs(1);

/// The outside world, as the runner needs it.
#[derive(Clone, Copy)]
pub struct Outside<'a> {
    pub store: &'a dyn Store,
    pub clock: &'a dyn Clock,
    pub pause: &'a dyn Pause,
    pub secrets: &'a Secrets,
    pub ids: &'a dyn IdSource,
    pub messages: &'a dyn MessageSender,
    pub files: &'a dyn Files,
    pub accounts: &'a dyn PaymentAccounts,
    pub apps: &'a dyn OutsideApps,
    pub texting: &'a dyn Texting,
    pub videos: &'a dyn VideoHosts,
    pub rooms: &'a dyn RoomHosts,
    pub entropy: &'a dyn Entropy,
    pub websites: &'a dyn Websites,
    pub old_sides: &'a dyn OldInstances,
    /// The copy for reports, if there is one.
    pub copy: Option<&'a dyn AsksCopy>,
}

impl std::fmt::Debug for Outside<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Outside(..)")
    }
}

/// Runs what is due. Answers when to come back, an hour from now at the latest.
///
/// Each kind of service has its own turn beside the others. So while payments hang, a code to sign in
/// with goes out, also one that is asked for meanwhile. A fault of the database in one of them does
/// not keep the others waiting.
pub async fn run_due(outside: Outside<'_>) -> Result<Timestamp, DbFault> {
    let mut broken = None;
    let mut free: Vec<_> = Lanes::OWN.map(|lanes| (lanes, MOST_ROUNDS)).into();
    let mut at_work = FuturesUnordered::new();
    loop {
        for (lanes, left) in std::mem::take(&mut free) {
            let claimed = claim_or_note(outside, (lanes, left), &mut broken);
            if claimed.is_empty() {
                free.push((lanes, left));
                continue;
            }
            // Whoever asks for a code while another service is slow does not wait for that one.
            let is_free = lanes == Lanes::Mail && !at_work.is_empty();
            let left = left.saturating_sub(u8::from(!is_free));
            at_work.push(async move { (lanes, left, run_claimed(outside, lanes, &claimed).await) });
        }
        if at_work.is_empty() {
            break;
        }
        let next = select(at_work.next(), outside.pause.pause(LOOK_EVERY)).await;
        if let Either::Left((Some((lanes, left, went)), _)) = next {
            broken = went.err().or(broken);
            free.push((lanes, left));
        }
    }
    finish(outside, broken)
}

/// Sends the emails that people wait for, for so long, and answers whether that was enough. What is
/// left stays due, so that a service that answers slowly does not keep everything else waiting.
pub async fn run_some(outside: Outside<'_>, most: SignedDuration) -> Result<bool, DbFault> {
    let until = after(outside.clock.now(), most);
    let mut broken = None;
    loop {
        let claimed = claim(outside, Lanes::Mail)?;
        if claimed.is_empty() {
            return broken.map_or(Ok(true), Err);
        }
        let went = run_claimed(outside, Lanes::Mail, &claimed).await;
        broken = went.err().or(broken);
        if outside.clock.now() >= until {
            return broken.map_or(Ok(false), Err);
        }
    }
}

/// At the same time, because no two of them change the same thing.
async fn run_claimed(
    outside: Outside<'_>,
    lanes: Lanes,
    claimed: &[ClaimedEffect],
) -> Result<(), DbFault> {
    let mut broken = None;
    let mut said = Vec::new();
    for went in join_all(claimed.iter().map(|effect| run_one(outside, lanes, effect))).await {
        match went {
            Ok(says) => said.push(says),
            Err(fault) => broken = Some(fault),
        }
    }
    let says = Says::of_all(&said);
    outside.store.change(&mut |repos| {
        outages::note((lanes, says), repos, outside.clock.now())?;
        Ok(Ending::Keep)
    })?;
    broken.map_or(Ok(()), Err)
}

/// The same for connected apps, in a run beside the other one. No app waits for another here: what is
/// taken at once is always for different ones.
pub async fn run_apps(outside: Outside<'_>) -> Result<Timestamp, DbFault> {
    sending_news::plan(outside)?;
    let mut broken = None;
    for _ in 0..MOST_ROUNDS {
        let claimed = claim(outside, Lanes::Apps)?;
        if claimed.is_empty() {
            break;
        }
        broken = run_claimed(outside, Lanes::Apps, &claimed)
            .await
            .err()
            .or(broken);
    }
    finish(outside, broken)
}

fn finish(outside: Outside<'_>, broken: Option<DbFault>) -> Result<Timestamp, DbFault> {
    if let Some(fault) = broken {
        return Err(fault);
    }
    let soonest = after(outside.clock.now(), PAUSE);
    due(outside).map(|due| due.max(soonest))
}

async fn run_one(
    outside: Outside<'_>,
    lanes: Lanes,
    effect: &ClaimedEffect,
) -> Result<Says, DbFault> {
    let (result, says) = run(outside, effect).await?;
    // In this order: whether the next try comes too late is asked of the time it really has.
    let result = soon_enough(result, lanes, outside.clock.now());
    let result = in_time(result, effect.give_up_at);
    outside.store.change(&mut |repos| {
        repos.effects().settle(&effect.id, &result)?;
        Ok(Ending::Keep)
    })?;
    Ok(says)
}

/// While a service is down, we look again often enough to hear when it is back.
fn soon_enough(result: EffectResult, lanes: Lanes, now: Timestamp) -> EffectResult {
    match result {
        EffectResult::TryAgain { at, fault }
            if outages::may_hurry(lanes)
                && fault.retry_after.is_none()
                && outages::fails(&fault) =>
        {
            EffectResult::TryAgain {
                at: at.min(after(now, outages::LONGEST_REST)),
                fault,
            }
        }
        EffectResult::TryAgain { .. }
        | EffectResult::Done
        | EffectResult::Replaced(_)
        | EffectResult::NeedsPerson(_)
        | EffectResult::Failed(_)
        | EffectResult::Dropped => result,
    }
}

/// When something is due next, an hour from now at the latest.
pub fn due(outside: Outside<'_>) -> Result<Timestamp, DbFault> {
    // What happened just now may be news for someone.
    sending_news::plan(outside)?;
    let mut due = None;
    outside.store.look(&mut |repos| {
        due = repos.effects().next_due()?;
        Ok(())
    })?;
    let latest = after(outside.clock.now(), LONGEST_WAIT);
    Ok(due.map_or(latest, |due| due.min(latest)))
}

/// Nothing is thrown here, because that would cut off those that are on their way.
fn claim_or_note(
    outside: Outside<'_>,
    (lanes, rounds_left): (Lanes, u8),
    broken: &mut Option<DbFault>,
) -> Vec<ClaimedEffect> {
    if rounds_left == 0 {
        return Vec::new();
    }
    match claim(outside, lanes) {
        Ok(claimed) => claimed,
        Err(fault) => {
            *broken = Some(fault);
            Vec::new()
        }
    }
}

/// The platform opens six connections at once, and the next has to wait. So two kinds of services that
/// hang leave room for the others.
fn at_once(lanes: Lanes) -> u8 {
    match lanes {
        Lanes::Mail => 3,
        Lanes::Apps | Lanes::Cards | Lanes::Texts => 2,
        Lanes::Marketing | Lanes::Others => 1,
    }
}

fn claim(outside: Outside<'_>, lanes: Lanes) -> Result<Vec<ClaimedEffect>, DbFault> {
    let now = outside.clock.now();
    let mut claimed = Vec::new();
    outside.store.change(&mut |repos| {
        let until = after(now, LEASE);
        claimed = repos
            .effects()
            .claim_due(now, until, at_once(lanes), lanes)?;
        Ok(Ending::Keep)
    })?;
    Ok(claimed)
}

fn in_time(result: EffectResult, give_up_at: Timestamp) -> EffectResult {
    match result {
        EffectResult::TryAgain { at, fault } if at >= give_up_at => EffectResult::Failed(fault),
        EffectResult::TryAgain { .. }
        | EffectResult::Done
        | EffectResult::Replaced(_)
        | EffectResult::NeedsPerson(_)
        | EffectResult::Failed(_)
        | EffectResult::Dropped => result,
    }
}

/// The emails that go through the service for marketing. `None` for everything else.
async fn send_marketing(
    outside: Outside<'_>,
    claimed: &ClaimedEffect,
) -> Result<Option<(EffectResult, Says)>, DbFault> {
    if let Effect::SendCampaign {
        campaign,
        at,
        batch,
    } = &claimed.effect
    {
        let batch = Batch {
            campaign,
            at: *at,
            number: *batch,
            give_up_at: claimed.give_up_at,
        };
        return sending_marketing::send(outside, batch, claimed)
            .await
            .map(Some);
    }
    let result = if let Effect::SendAutoEmail(id) = &claimed.effect {
        auto_sending::send(outside, id, claimed).await?
    } else if let Effect::SendTestEmail { .. } = &claimed.effect {
        test_emails::send(outside, claimed).await?
    } else {
        return Ok(None);
    };
    let says = Says::of(&result);
    Ok(Some((result, says)))
}

/// What is asked about a payment or a refund. Most of these plan the next question themselves.
async fn ask_of_money(
    outside: Outside<'_>,
    claimed: &ClaimedEffect,
) -> Result<Option<(EffectResult, Says)>, DbFault> {
    let (asked, answered) = if let Effect::FollowPayment { payment, asked } = &claimed.effect {
        (asked, follow::ask_about(outside, payment, *asked).await?)
    } else if let Effect::FollowRefund { refund, asked } = &claimed.effect {
        (asked, give_back::ask_about(outside, refund, *asked).await?)
    } else {
        return Ok(None);
    };
    let now = outside.clock.now();
    Ok(Some(match answered {
        None => (EffectResult::Dropped, Says::Nothing),
        Some(Answered::Nothing) => (EffectResult::Done, Says::Nothing),
        Some(Answered::Well) => (EffectResult::Done, Says::Works),
        Some(Answered::Badly(fault)) => {
            let result = if asked.is_some() {
                EffectResult::Replaced(fault)
            } else {
                result(outcome(fault), now, claimed.attempt)
            };
            let says = Says::of(&result);
            (result, says)
        }
    }))
}

async fn run(
    outside: Outside<'_>,
    claimed: &ClaimedEffect,
) -> Result<(EffectResult, Says), DbFault> {
    if let Some(asked) = ask_of_money(outside, claimed).await? {
        return Ok(asked);
    }
    if let Some(sent) = send_marketing(outside, claimed).await? {
        return Ok(sent);
    }
    let result = carry_out(outside, claimed).await?;
    let says = Says::of(&result);
    Ok((result, says))
}

async fn carry_out(outside: Outside<'_>, claimed: &ClaimedEffect) -> Result<EffectResult, DbFault> {
    if let Effect::SendText {
        person,
        merchant,
        about,
    } = &claimed.effect
    {
        let wanted = Wanted {
            person,
            merchant,
            about,
        };
        return sending_texts::send(outside, wanted, claimed).await;
    }
    if let Effect::TellOldSide { address } = &claimed.effect {
        return tell_old(outside, address, claimed).await;
    }
    if let Some(written) = act_outside(outside, claimed).await? {
        let now = outside.clock.now();
        return Ok(written.map_or(EffectResult::Dropped, |written| {
            result(written, now, claimed.attempt)
        }));
    }
    if is_news(&claimed.effect) && claimed.give_up_at <= outside.clock.now() {
        return Ok(EffectResult::Dropped);
    }
    if let Effect::ForgetVisitors(experiment) = &claimed.effect {
        outside.store.change(&mut |repos| {
            repos.experiments().forget_units(experiment)?;
            Ok(Ending::Keep)
        })?;
        return Ok(EffectResult::Done);
    }
    let message = if let Effect::SendNumbers { person, until } = &claimed.effect {
        match write_numbers(outside, person, *until).await? {
            Ok(message) => message,
            Err(fault) => {
                let not_now = Written::Not(fault);
                return Ok(result(not_now, outside.clock.now(), claimed.attempt));
            }
        }
    } else {
        let mut message = None;
        outside.store.change(&mut |repos| {
            message = write(repos, outside, &for_whom(claimed, repos)?)?;
            Ok(Ending::Keep)
        })?;
        message
    };
    let Some(message) = message else {
        return Ok(EffectResult::Dropped);
    };
    let written = outside.messages.send(&message).await;
    Ok(result(written, outside.clock.now(), claimed.attempt))
}

/// Read in rounds like a report, and from the copy if there is one. Every round asks again what they may
/// see.
async fn write_numbers(
    outside: Outside<'_>,
    person: &Id<Person>,
    until: Date,
) -> Result<Result<Option<OutgoingMessage>, ServiceFault>, DbFault> {
    let pieces = outside
        .copy
        .map_or_else(Pieces::default, |_| Pieces::beside_a_copy(AT_ONCE));
    let now = outside.clock.now();
    loop {
        let mut message = None;
        let read = outside.store.look(&mut |repos| {
            message = telling::numbers::letter(repos, person, until, (now, Some(&pieces)))?;
            Ok(())
        });
        if !pieces.go_on() {
            return read.map(|()| Ok(message));
        }
        let was_asked = pieces.ask_copy(outside.copy).await;
        if outside.clock.now().duration_since(now) > READ_FOR {
            return Ok(Err(TOO_LONG));
        }
        if !was_asked {
            outside.pause.pause(BETWEEN_PIECES).await;
        }
    }
}

/// The same for the record that theirs went into, if it was joined with another meanwhile.
pub(crate) fn for_whom(
    claimed: &ClaimedEffect,
    repos: &dyn Repos,
) -> Result<ClaimedEffect, DbFault> {
    let mut claimed = claimed.clone();
    if let Effect::SendNotice { person, .. }
    | Effect::TellOfBookings(person)
    | Effect::TellOfRequest { person, .. }
    | Effect::RemindOfCard { person, .. }
    | Effect::SendTestEmail { person, .. } = &mut claimed.effect
    {
        *person = repos.joining().now_of(person)?;
    }
    Ok(claimed)
}

/// For the texts that go beside an email.
fn beside<'a>(claimed: &'a ClaimedEffect, outside: Outside<'a>) -> Beside<'a> {
    Beside {
        email: &claimed.id,
        ids: outside.ids,
        now: outside.clock.now(),
    }
}

/// The message, from what is true now. `None` when there is nothing to say.
fn write(
    repos: &dyn Repos,
    outside: Outside<'_>,
    claimed: &ClaimedEffect,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let now = outside.clock.now();
    let beside = beside(claimed, outside);
    match &claimed.effect {
        Effect::SendSignInCode(challenge) => sign_in_code(repos, outside, challenge),
        Effect::SendSiteCode(challenge) => site_code(repos, outside, challenge),
        Effect::SendAddressCode(challenge) => address_code(repos, outside, challenge),
        Effect::SendCardCode(challenge) => card_code(repos, outside, challenge),
        Effect::SendNotice { person, notice } => notice_to(repos, person, notice.clone()),
        Effect::SendLastNotice { .. } => last_notice(repos, outside, &claimed.effect),
        Effect::TellOfBookings(person) => sending::news(repos, person, &beside),
        Effect::RemindOfVisit {
            booking,
            starts_at,
            at,
        } => sending::reminder(repos, booking, (*starts_at, *at), &beside),
        Effect::TellOfRequest {
            person,
            request,
            version,
        } => telling::requests::letter(repos, person, (request, *version), now),
        Effect::TellOfSubstitute { .. } => substitute_letter(repos, &claimed.effect, &beside),
        Effect::SendReceipt { .. } | Effect::TellOfBill { .. } | Effect::RemindOfCard { .. } => {
            letter_about_money(repos, &claimed.effect, now)
        }
        Effect::TellOfTrouble { person, at } => watch::telling::letter(repos, person, *at, now),
        Effect::SendTaskDay { .. }
        | Effect::SendTeamWeek { .. }
        | Effect::TellOfPutOff { .. }
        | Effect::TellOfLongWeek { .. } => telling::board::letter(repos, &claimed.effect, now),
        Effect::RemindToPost { post, at } => time_to_post(repos, outside, post, *at),
        Effect::TellOfFlag { test, person } => news_of_flag(repos, test, person),
        Effect::SendNumbers { .. }
        | Effect::DeleteFile { .. }
        | Effect::SendCampaign { .. }
        | Effect::SendAutoEmail(_)
        | Effect::SendTestEmail { .. }
        | Effect::SendText { .. }
        | Effect::GiveUpClip(_)
        | Effect::ForgetVisitors(_)
        | Effect::SetUpCardAccount { .. }
        | Effect::FollowPayment { .. }
        | Effect::FollowRefund { .. }
        | Effect::ReadBalance(_)
        | Effect::ReadCards { .. }
        | Effect::EraseOutside { .. }
        | Effect::RemoveCard(_)
        | Effect::RebuildSite(_)
        | Effect::TellServer(_)
        | Effect::FollowVideo { .. }
        | Effect::RemoveVideo(_)
        | Effect::TendLiveRoom { .. }
        | Effect::CatchUpApp(_)
        | Effect::GiveBackAccess { .. }
        | Effect::TellOldSide { .. } => Ok(None),
        Effect::SendLive(mail) => online::letters::write(repos, &outside.secrets.root, now, mail),
    }
}

/// What someone hears about a class that needs someone else.
fn substitute_letter(
    repos: &dyn Repos,
    effect: &Effect,
    beside: &Beside<'_>,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let Effect::TellOfSubstitute {
        person,
        substitution,
        news,
    } = effect
    else {
        return Ok(None);
    };
    telling::substitutes::letter(repos, person, (substitution, *news), beside)
}

/// What was paid, what is to be paid, and a card that no longer pays.
fn letter_about_money(
    repos: &dyn Repos,
    effect: &Effect,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    if let Effect::SendReceipt { order, refund } = effect {
        return telling::receipts::letter(repos, order, refund.as_ref(), now);
    }
    if let Effect::TellOfBill { order, nth } = effect {
        return telling::bills::letter(repos, (order, *nth), now);
    }
    if let Effect::RemindOfCard {
        person,
        merchant,
        page,
    } = effect
    {
        return saved_cards::letter(repos, (person, merchant), page);
    }
    Ok(None)
}

fn news_of_flag(
    repos: &dyn Repos,
    test: &Id<FlagTest>,
    person: &Id<Person>,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let letter = flags::telling::letter(repos, test, person)?;
    Ok(letter.map(|(mailbox, letter)| message(mailbox.email, letter)))
}

/// The same for one order that a saved card is to pay.
fn card_code(
    repos: &dyn Repos,
    outside: Outside<'_>,
    challenge: &Id<Challenge>,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let root = &outside.secrets.root;
    telling::card_code::message(repos, challenge, root, outside.clock.now())
}

/// It waited so long, such as for a merchant that was paused, that it helps no one any more.
fn is_news(effect: &Effect) -> bool {
    match effect {
        Effect::TellOfBookings(_)
        | Effect::RemindOfVisit { .. }
        | Effect::TellOfRequest { .. }
        | Effect::TellOfSubstitute { .. }
        | Effect::TellOfBill { .. }
        | Effect::SendTaskDay { .. }
        | Effect::SendTeamWeek { .. }
        | Effect::TellOfPutOff { .. }
        | Effect::TellOfLongWeek { .. }
        | Effect::TellOfFlag { .. }
        | Effect::SendNumbers { .. }
        | Effect::TellOfTrouble { .. }
        | Effect::SendReceipt { .. }
        | Effect::SendTestEmail { .. } => true,
        Effect::SendSignInCode(_)
        | Effect::SendSiteCode(_)
        | Effect::SendAddressCode(_)
        | Effect::SendCardCode(_)
        | Effect::SendNotice { .. }
        | Effect::SendLastNotice { .. }
        | Effect::RemindOfCard { .. }
        | Effect::DeleteFile { .. }
        | Effect::GiveUpClip(_)
        | Effect::ForgetVisitors(_)
        | Effect::SetUpCardAccount { .. }
        | Effect::FollowPayment { .. }
        | Effect::FollowRefund { .. }
        | Effect::ReadBalance(_)
        | Effect::ReadCards { .. }
        | Effect::EraseOutside { .. }
        | Effect::RemoveCard(_)
        | Effect::RebuildSite(_)
        | Effect::CatchUpApp(_)
        | Effect::GiveBackAccess { .. }
        | Effect::TellServer(_)
        | Effect::FollowVideo { .. }
        | Effect::RemoveVideo(_)
        | Effect::TendLiveRoom { .. }
        // Each looks itself at how late it is.
        | Effect::SendLive(_)
        | Effect::SendCampaign { .. }
        | Effect::SendAutoEmail(_)
        | Effect::SendText { .. }
        | Effect::RemindToPost { .. }
        | Effect::TellOldSide { .. } => false,
    }
}

/// What is more than a message. `None` for a message, and `Some(None)` when there is nothing to do
/// any more.
async fn act_outside(
    outside: Outside<'_>,
    claimed: &ClaimedEffect,
) -> Result<Option<Option<Written<()>>>, DbFault> {
    Ok(Some(match &claimed.effect {
        Effect::DeleteFile { file, parts } => Some(delete(outside.files, file, *parts).await),
        Effect::GiveUpClip(file) => {
            Some(clips::give_up((outside.store, outside.files), file).await?)
        }
        Effect::SetUpCardAccount {
            connection,
            address,
            also_with_secret,
        } => set_up_card(outside, claimed, connection, address, *also_with_secret).await?,
        Effect::ReadCards { person, merchant } => read_cards(outside, person, merchant).await?,
        Effect::ReadBalance(account) => balance::read_balance(outside, account).await?,
        Effect::RemoveCard(card) => saved_cards::remove(outside, card).await?,
        Effect::RebuildSite(_)
        | Effect::FollowVideo { .. }
        | Effect::RemoveVideo(_)
        | Effect::TendLiveRoom { .. }
        | Effect::TellServer(_)
        | Effect::CatchUpApp(_)
        | Effect::GiveBackAccess { .. }
        | Effect::EraseOutside { .. } => call_theirs(outside, &claimed.effect).await?,
        Effect::SendSignInCode(_)
        | Effect::SendSiteCode(_)
        | Effect::SendAddressCode(_)
        | Effect::SendCardCode(_)
        | Effect::SendNotice { .. }
        | Effect::SendLastNotice { .. }
        | Effect::TellOfBookings(_)
        | Effect::RemindOfVisit { .. }
        | Effect::TellOfRequest { .. }
        | Effect::TellOfSubstitute { .. }
        | Effect::TellOfBill { .. }
        | Effect::RemindOfCard { .. }
        | Effect::SendNumbers { .. }
        | Effect::TellOfTrouble { .. }
        | Effect::SendReceipt { .. }
        | Effect::SendTaskDay { .. }
        | Effect::SendTeamWeek { .. }
        | Effect::TellOfPutOff { .. }
        | Effect::TellOfLongWeek { .. }
        | Effect::RemindToPost { .. }
        | Effect::TellOfFlag { .. }
        | Effect::SendCampaign { .. }
        | Effect::SendAutoEmail(_)
        | Effect::SendTestEmail { .. }
        | Effect::SendText { .. }
        | Effect::SendLive(_)
        | Effect::ForgetVisitors(_)
        | Effect::FollowPayment { .. }
        | Effect::FollowRefund { .. }
        | Effect::TellOldSide { .. } => return Ok(None),
    }))
}

async fn set_up_card(
    outside: Outside<'_>,
    claimed: &ClaimedEffect,
    connection: &Id<Connection>,
    address: &str,
    also_with_secret: bool,
) -> Result<Option<Written<()>>, DbFault> {
    card_accounts::set_up(
        outside,
        (connection, address),
        claimed.id.as_str(),
        also_with_secret,
    )
    .await
}

async fn read_cards(
    outside: Outside<'_>,
    person: &Id<Person>,
    merchant: &Id<Merchant>,
) -> Result<Option<Written<()>>, DbFault> {
    let payer = Payer {
        person: person.clone(),
        merchant: merchant.clone(),
    };
    saved_cards::read_cards(outside, &payer).await
}

/// Tells the old side that this one works. A clear refusal ends it, as does being told.
async fn tell_old(
    outside: Outside<'_>,
    address: &str,
    claimed: &ClaimedEffect,
) -> Result<EffectResult, DbFault> {
    let mut found = None;
    outside.store.look(&mut |repos| {
        found = repos
            .moves()
            .came_from()?
            .into_iter()
            .find(|row| row.address == address);
        Ok(())
    })?;
    let Some(row) = found else {
        return Ok(EffectResult::Dropped);
    };
    if row.is_told {
        return Ok(EffectResult::Dropped);
    }
    let Some(sealed) = row.claim_sealed else {
        return Ok(EffectResult::Dropped);
    };
    let Ok(claim) = outside.secrets.root.open(Purpose::MoveClaim, "", &sealed) else {
        return Ok(EffectResult::Dropped);
    };
    let told = outside.old_sides.at(address, &claim).live().await;
    match told {
        Ok(()) | Err(OldFault::Refused(_)) => {
            outside.store.change(&mut |repos| {
                repos.moves().tell_came_from(address)?;
                Ok(Ending::Keep)
            })?;
            Ok(EffectResult::Done)
        }
        Err(OldFault::Service(fault)) => Ok(EffectResult::TryAgain {
            at: after(outside.clock.now(), wait(claimed.attempt)),
            fault,
        }),
    }
}

/// What goes to a website of the studio's own, to an app it uses, or to where its videos and its live
/// rooms are.
async fn call_theirs(
    outside: Outside<'_>,
    effect: &Effect,
) -> Result<Option<Written<()>>, DbFault> {
    if let Effect::RebuildSite(site) = effect {
        return builds::start(outside, site).await;
    }
    if let Effect::TellServer(target) = effect {
        return sending_news::tell(outside, target).await;
    }
    if let Effect::FollowVideo { video, asked } = effect {
        return videos::following::follow(outside, video, *asked).await;
    }
    if let Effect::RemoveVideo(video) = effect {
        return videos::following::remove(outside, video).await;
    }
    if let Effect::TendLiveRoom { event, work } = effect {
        return online::rooms::carry_out(outside, event, work.clone()).await;
    }
    if let Effect::EraseOutside { person } = effect {
        return Ok(Some(crate::erasing::erase_outside(outside, person).await?));
    }
    linked::carry_out(outside, effect).await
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
    let to: Email = address(&outside.secrets.root, row.data.sealed.as_deref())?;
    let language: Option<Locale> = row.data.language.and_then(|language| language.parse().ok());
    let language = language.unwrap_or(company.default_locale);
    let letter = words::sign_in_code(
        &language,
        (&company.name, row.data.typed_at.as_deref()),
        &code(&outside.secrets.root, challenge),
    );
    Ok(Some(message(to, letter)))
}

/// Proves a new address of someone who is signed in.
fn address_code(
    repos: &dyn Repos,
    outside: Outside<'_>,
    challenge: &Id<Challenge>,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let row = repos
        .sign_in()
        .challenge(ChallengeKind::NewAddress, challenge)?;
    let (Some(row), Some(company)) = (row, repos.company().get()?) else {
        return Ok(None);
    };
    if row.facts.used == Used::Yes || row.facts.expires_at <= outside.clock.now() {
        return Ok(None);
    }
    let root = &outside.secrets.root;
    let to = address(root, row.data.sealed.as_deref())?;
    let language: Option<Locale> = row.data.language.and_then(|language| language.parse().ok());
    let language = language.unwrap_or(company.default_locale);
    let letter = words::address_code(&language, &company.name, &code(root, challenge));
    Ok(Some(message(to, letter)))
}

/// A code to sign in on a website of the studio, which it names.
fn site_code(
    repos: &dyn Repos,
    outside: Outside<'_>,
    challenge: &Id<Challenge>,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let row = repos.site_sessions().code(challenge)?;
    let (Some(row), Some(company)) = (row, repos.company().get()?) else {
        return Ok(None);
    };
    if row.facts.used == Used::Yes || row.facts.expires_at <= outside.clock.now() {
        return Ok(None);
    }
    let to = address(&outside.secrets.root, Some(&row.address_sealed))?;
    let language: Option<Locale> = row.language.and_then(|language| language.parse().ok());
    let letter = words::sign_in_code(
        &language.unwrap_or(company.default_locale),
        (&company.name, Some(row.place.origin.as_str())),
        &code(&outside.secrets.root, challenge),
    );
    Ok(Some(message(to, letter)))
}

/// `None` for someone who has no email address any more.
fn notice_to(
    repos: &dyn Repos,
    person: &Id<Person>,
    notice: Notice,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let (mailbox, company) = (repos.people().mailbox(person)?, repos.company().get()?);
    let Some((mailbox, company)) = mailbox.zip(company) else {
        return Ok(None);
    };
    let language = mailbox.language.unwrap_or(company.default_locale);
    let letter = words::notice(&language, &company.name, notice);
    Ok(Some(message(mailbox.email, letter)))
}

/// To the one address that opens the account now: which role it is, and where to sign in. Any other
/// address of theirs hears only that it opens nothing any more.
fn role_given(
    repos: &dyn Repos,
    (person, to): (&Id<Person>, &Email),
    (language, company): (&Locale, &str),
) -> Result<Option<words::Letter>, DbFault> {
    if repos
        .people()
        .mailbox(person)?
        .map(|own| own.email)
        .as_ref()
        != Some(to)
    {
        return Ok(None);
    }
    let (roles, address) = (repos.people().roles(person)?, repos.company().address()?);
    let letter = words::works_here(language, company, &roles, address.as_deref());
    Ok(Some(letter))
}

/// To an address that is or was theirs. Whoever reads it may be the only one who knows that this is
/// wrong.
fn last_notice(
    repos: &dyn Repos,
    outside: Outside<'_>,
    effect: &Effect,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let Effect::SendLastNotice {
        person,
        address: sealed,
        language,
        notice,
    } = effect
    else {
        return Ok(None);
    };
    let Some(company) = repos.company().get()? else {
        return Ok(None);
    };
    let fault = DbFault::Corrupt {
        column: "effect_json",
    };
    let opened = outside
        .secrets
        .root
        .open(Purpose::OldAddress, person.as_str(), sealed);
    let to: Option<Email> = opened.ok().and_then(|to| to.reveal().parse().ok());
    let language = language.as_ref().and_then(|language| language.parse().ok());
    let language = language.unwrap_or(company.default_locale);
    let to = to.ok_or(fault)?;
    let role = if *notice == Notice::WorksHere {
        role_given(repos, (person, &to), (&language, &company.name))?
    } else {
        None
    };
    let letter = role.unwrap_or_else(|| words::notice(&language, &company.name, notice.clone()));
    Ok(Some(message(to, letter)))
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

pub(crate) fn message(to: Email, letter: words::Letter) -> OutgoingMessage {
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
pub(crate) fn result(written: Written<()>, now: Timestamp, attempt: u32) -> EffectResult {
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
pub(crate) fn wait(attempt: u32) -> SignedDuration {
    let doubled = 1_i64.checked_shl(attempt.saturating_sub(1)).unwrap_or(360);
    SignedDuration::from_secs(doubled.min(360).saturating_mul(10))
}
