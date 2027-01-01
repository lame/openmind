//! Sends an approved email to everyone it is for, a few at a time, so that a code to sign in with
//! does not wait for the whole list.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::places::Address;
use openmind_core::access::{Actor, OwnWork};
use openmind_core::campaign::{
    CampaignState, CampaignStep, DeliveryState, in_language, may_hand_over_again,
};
use openmind_core::consent::Agreed;
use openmind_core::id::{Campaign, EffectRow, Id, Merchant, Person, Studio};
use openmind_core::locale::Locale;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{ClaimedEffect, Effect, EffectResult, NewEffect};
use openmind_ports::messages::MarketingMessage;
use openmind_ports::repos::campaigns::{CampaignRow, Moment, WaitingPerson};
use openmind_ports::repos::{DomainEvent, Ending as Keeping, Repos, Saved};
use openmind_ports::service::{FaultKind, IdempotencyKey, ServiceFault, Written};

use crate::checkout::follow::own_ask;
use crate::effects::{Outside, wait};
use crate::marketing::campaigns::ONE_PERSON;
use crate::marketing::email_pictures;
use crate::marketing::writing::{self, CampaignFacts};
use crate::outages::Says;
use crate::passes::worth::earliest_today;
use crate::pieces::AT_ONCE;

const PEOPLE_IN_A_BATCH: u8 = 10;
/// Between two parts of a list of people.
const PAUSE: SignedDuration = SignedDuration::from_secs(1);
/// Well within the time after which another copy of the runner would begin the same batch.
const TIME_FOR_A_BATCH: SignedDuration = SignedDuration::from_secs(25);
/// News that is a day late is no news. The email service forgets our keys about then, too.
const GIVE_UP_AFTER: SignedDuration = SignedDuration::from_hours(24);

/// Where the way out at the end of an email leads.
pub const STOP_PAGE: &str = "/stop/";
/// Where an email program can stop them by itself.
pub const STOP_AT_ONCE: &str = "/u/";

/// The next few people of an email.
#[derive(Clone, Copy, Debug)]
pub struct Batch<'a> {
    pub campaign: &'a Id<Campaign>,
    /// The time it was approved for. If it has another one by now, this batch is not wanted.
    pub at: Timestamp,
    pub number: u32,
    /// What is let go long after its time, as after a restore, gets its own day for all batches.
    pub give_up_at: Timestamp,
}

/// Until when a campaign that was approved for this time is still news.
pub fn is_news_until(at: Timestamp) -> Timestamp {
    after(at, GIVE_UP_AFTER)
}

impl Batch<'_> {
    pub fn plan(
        self,
        (merchant, id): (Id<Merchant>, Id<EffectRow>),
        repos: &dyn Repos,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        let (campaign, at, number) = (self.campaign, self.at, self.number);
        let effect = NewEffect {
            id,
            once_key: format!("send_campaign:{campaign}:{}:{number}", at.as_millisecond()),
            lane: format!("campaign:{campaign}"),
            effect: Effect::SendCampaign {
                campaign: campaign.clone(),
                at,
                batch: number,
            },
            merchant: Some(merchant),
            run_after: at.max(now),
            give_up_at: self.give_up_at,
        };
        repos.effects().add(&effect, now)
    }
}

/// How each of these emails ends, but for the link.
#[derive(Clone, Debug)]
pub struct EndOfLetter {
    pub company: String,
    pub company_language: Locale,
    pub studio: String,
    pub address: Address,
}

/// `None` for a studio without a postal address, which the law asks for.
pub fn ending_of(id: &Id<Studio>, repos: &dyn Repos) -> Result<Option<EndOfLetter>, DbFault> {
    let mut studios = repos.places().studios()?.into_iter();
    let studio = studios.find(|studio| studio.id == *id);
    let mut locations = repos.places().locations()?.into_iter();
    let location = locations.find(|location| location.studio == *id);
    let company = repos.company().get()?;
    let parts = studio.zip(location).zip(company);
    Ok(parts.map(|((studio, location), company)| EndOfLetter {
        company: company.name,
        company_language: company.default_locale,
        studio: studio.name,
        address: location.address,
    }))
}

/// One step of our own.
pub(super) struct Work<'a> {
    pub repos: &'a dyn Repos,
    pub now: Timestamp,
}

impl Work<'_> {
    fn step(&self, mut row: CampaignRow, step: CampaignStep) -> Result<(), DbFault> {
        // Read in the same transaction, so the step fits and nobody else has changed it.
        let Ok(state) = row.state.after(step) else {
            return Ok(());
        };
        row.state = state;
        if self.repos.campaigns().change(&row)? == Saved::SomeoneElseChangedIt {
            return Ok(());
        }
        let event = DomainEvent::CampaignChanged {
            campaign: row.id,
            state,
        };
        let job = Actor::Job(OwnWork::SendCampaigns);
        self.repos.events().add(&event, &job, self.now)
    }

    /// Puts some more people in line, and plans the next batch for a moment later, so that others get
    /// their turn. `false` once everyone is in line.
    fn line_up(&self, outside: Outside<'_>, batch: Batch<'_>) -> Result<bool, DbFault> {
        let Some(row) = self.repos.campaigns().get(batch.campaign)? else {
            return Ok(false);
        };
        let (now, today) = (self.now, earliest_today(self.repos, self.now)?);
        let most = AT_ONCE / ONE_PERSON;
        let moment = Moment { now, today };
        let has_more = self.repos.campaigns().line_up(&row, moment, most)?;
        if has_more {
            plan_next(outside, batch, self, after(now, PAUSE))?;
        }
        Ok(has_more)
    }

    /// Begins when the time has come. Whether there is something to send.
    fn begin(&self, batch: Batch<'_>) -> Result<bool, DbFault> {
        let campaigns = self.repos.campaigns();
        let row = campaigns.get(batch.campaign)?;
        let Some(row) = row.filter(|row| row.send_at == Some(batch.at)) else {
            return Ok(false);
        };
        let is_late = self.now >= batch.give_up_at;
        match row.state {
            CampaignState::Scheduled if is_late => {
                self.step(row, CampaignStep::Cancel)?;
                Ok(false)
            }
            CampaignState::Scheduled => {
                campaigns.open_line(&row.id)?;
                self.step(row, CampaignStep::Begin)?;
                Ok(true)
            }
            CampaignState::Sending if is_late => {
                self.give_up(row)?;
                Ok(false)
            }
            CampaignState::Sending => Ok(true),
            CampaignState::Draft | CampaignState::Sent | CampaignState::Cancelled => Ok(false),
        }
    }

    /// Ends one that is on its way, for whoever has not got it yet.
    fn close(&self, campaign: &Id<Campaign>) -> Result<(), DbFault> {
        let row = self.repos.campaigns().get(campaign)?;
        match row.filter(|row| row.state == CampaignState::Sending) {
            Some(row) => self.give_up(row),
            None => Ok(()),
        }
    }

    fn give_up(&self, row: CampaignRow) -> Result<(), DbFault> {
        self.repos.campaigns().give_up(&row.id, self.now)?;
        self.step(row, CampaignStep::Finish)
    }

    fn settle(
        &self,
        campaign: &Id<Campaign>,
        person: &Id<Person>,
        state: DeliveryState,
    ) -> Result<(), DbFault> {
        let campaigns = self.repos.campaigns();
        campaigns.settle(campaign, person, state, self.now)
    }

    /// The email, whose turn it is, and how it ends. Closes one that has nobody left, or can't go
    /// on.
    fn in_line(&self, campaign: &Id<Campaign>) -> Result<Option<InLine>, DbFault> {
        let row = self.repos.campaigns().get(campaign)?;
        let Some(row) = row.filter(|row| row.state == CampaignState::Sending) else {
            return Ok(None);
        };
        let Some(waiting) = self.repos.campaigns().next_in_line(campaign)? else {
            self.step(row, CampaignStep::Finish)?;
            return Ok(None);
        };
        let Some(ending) = ending_of(&row.studio, self.repos)? else {
            self.repos.campaigns().let_go(campaign, self.now)?;
            self.step(row, CampaignStep::Cancel)?;
            return Ok(None);
        };
        Ok(Some((row, waiting, ending)))
    }

    /// Whose turn it is, with their email. What is true now counts, not what was when it began.
    fn next(&self, outside: Outside<'_>, campaign: &Id<Campaign>) -> Result<Turn, DbFault> {
        let Some((row, waiting, ending)) = self.in_line(campaign)? else {
            return Ok(Turn::Over);
        };
        let person = &waiting.person;
        let message = match self.may_get(&waiting, outside)? {
            Ok(agreed) => self.message((&row, &ending), agreed, outside)?,
            Err(state) => Err(state),
        };
        match message {
            Ok(message) => {
                let campaigns = self.repos.campaigns();
                campaigns.hand_over(campaign, person, self.now)?;
                let is_first = waiting.first_sent_at.is_none();
                Ok(Turn::Theirs(Box::new((message, is_first))))
            }
            Err(state) => {
                self.settle(campaign, person, state)?;
                Ok(Turn::NotThem)
            }
        }
    }

    /// Their yes, read right before the email goes out, or what becomes of it instead.
    fn may_get(
        &self,
        waiting: &WaitingPerson,
        outside: Outside<'_>,
    ) -> Result<Result<Agreed, DeliveryState>, DbFault> {
        let is_known = outside.messages.knows_marketing_again();
        let is_too_late = |first| !(is_known && may_hand_over_again(first, self.now));
        if waiting.first_sent_at.is_some_and(is_too_late) {
            return Ok(Err(DeliveryState::Failed));
        }
        if self.repos.consents().comes_back(&waiting.person)?.is_some() {
            return Ok(Err(DeliveryState::Skipped));
        }
        let consent = self.repos.consents().marketing_email(&waiting.person)?;
        let agreed = Agreed::read(waiting.person.clone(), consent.as_ref());
        Ok(agreed.ok_or(DeliveryState::Skipped))
    }

    /// Skipped, for someone who has no address any more.
    fn message(
        &self,
        (row, ending): (&CampaignRow, &EndOfLetter),
        agreed: Agreed,
        outside: Outside<'_>,
    ) -> Result<Result<MarketingMessage, DeliveryState>, DbFault> {
        let people = self.repos.people();
        let mailbox = people.mailbox(agreed.person())?;
        let name = people.name(agreed.person())?;
        let Some((mailbox, name)) = mailbox.zip(name) else {
            return Ok(Err(DeliveryState::Skipped));
        };
        let own = mailbox.language.as_ref();
        let found = in_language(&row.letters, own, &ending.company_language);
        let (language, letter) = found.ok_or(DbFault::Corrupt {
            column: "letters_json",
        })?;
        let language: Locale = language.parse().map_err(|_| DbFault::Corrupt {
            column: "letters_json",
        })?;
        let token = agreed.stop_token(&outside.secrets.root);
        let origin = row.origin.as_deref().unwrap_or_default();
        let stop_page = format!("{origin}{STOP_PAGE}{token}");
        let root = &outside.secrets.root;
        let pictures = email_pictures::shown(&row.pictures, self.repos, (origin, root))?;
        let written = writing::campaign(CampaignFacts {
            letter,
            language: &language,
            given: &name.given,
            ending,
            stop: &stop_page,
            pictures: &pictures,
            is_test: false,
        });
        Ok(Ok(MarketingMessage {
            to: mailbox.email,
            subject: written.subject,
            text: written.text,
            html: written.html,
            stop_at: format!("{origin}{STOP_AT_ONCE}{token}"),
            once: IdempotencyKey(format!("{}/{}", row.id, agreed.person())),
            agreed,
        }))
    }
}

type InLine = (CampaignRow, WaitingPerson, EndOfLetter);

enum Turn {
    /// Also whether it is the first time, so it can't have arrived before.
    Theirs(Box<(MarketingMessage, bool)>),
    NotThem,
    /// Nobody waits any more, or it was cancelled.
    Over,
}

/// Does something in one transaction.
pub(super) fn work<T>(
    outside: Outside<'_>,
    mut act: impl FnMut(&Work<'_>) -> Result<T, DbFault>,
) -> Result<Option<T>, DbFault> {
    let now = outside.clock.now();
    let mut answer = None;
    outside.store.change(&mut |repos| {
        answer = Some(act(&Work { repos, now })?);
        Ok(Keeping::Keep)
    })?;
    Ok(answer)
}

/// What became of one that was handed over.
pub(super) enum Became {
    Taken,
    /// The service wants nothing of this one. If it says so of one after the other, the fault is
    /// not theirs.
    Refused(ServiceFault),
    /// It can go out later. So can the rest.
    Waits {
        fault: ServiceFault,
        /// It did not arrive, for sure.
        is_nowhere: bool,
    },
    /// It may have arrived, and the service would send it twice, so it is left at that. The rest
    /// waits.
    Lost(ServiceFault),
}

/// A lost answer is asked for again with the same key, if the service knows keys, so nobody gets
/// it twice.
pub(super) fn became(written: Written<()>, is_known_again: bool) -> Became {
    let (is_nowhere, fault) = match written {
        Written::Done(()) => return Became::Taken,
        Written::Maybe(fault) if !is_known_again => return Became::Lost(fault),
        Written::Maybe(fault) => (false, fault),
        Written::Not(fault) => (true, fault),
    };
    let is_refused = matches!(
        fault.kind,
        FaultKind::Refused | FaultKind::NotFound | FaultKind::ChangedFormat
    );
    if is_nowhere && is_refused {
        Became::Refused(fault)
    } else {
        Became::Waits { fault, is_nowhere }
    }
}

/// So many that failed one after the other are no accident any more.
pub(super) const TOO_MANY_REFUSED: u32 = 3;

/// How long the rest waits when each try costs someone their email: five minutes at first, then
/// twice as long each time, up to an hour. `tries` begins at one.
pub(super) fn costly_wait(tries: u32) -> SignedDuration {
    wait(tries.saturating_add(5))
}

/// How it went with one of a list.
enum Handed {
    Taken,
    Refused(ServiceFault),
    Stopped(Halt),
}

/// Why the rest of a list waits.
struct Halt {
    fault: ServiceFault,
    /// Someone went without, and with each try one more would.
    is_costly: bool,
}

/// How a batch went.
enum Went {
    /// There may be more people.
    On,
    Over,
    Stopped(Halt),
}

/// Hands one over, and notes how it went.
async fn hand_over(
    outside: Outside<'_>,
    campaign: &Id<Campaign>,
    (message, is_first): &(MarketingMessage, bool),
) -> Result<Handed, DbFault> {
    let person = message.agreed.person();
    let settle = |state| work(outside, |work| work.settle(campaign, person, state));
    let written = outside.messages.send_marketing(message).await;
    let (fault, is_costly) = match became(written, outside.messages.knows_marketing_again()) {
        Became::Taken => {
            settle(DeliveryState::Sent)?;
            return Ok(Handed::Taken);
        }
        Became::Refused(fault) => {
            settle(DeliveryState::Failed)?;
            return Ok(Handed::Refused(fault));
        }
        Became::Lost(fault) => {
            settle(DeliveryState::Failed)?;
            (fault, true)
        }
        Became::Waits { fault, is_nowhere } => {
            if is_nowhere && *is_first {
                work(outside, |work| {
                    work.repos.campaigns().take_back(campaign, person)
                })?;
            }
            (fault, false)
        }
    };
    Ok(Handed::Stopped(Halt { fault, is_costly }))
}

async fn send_some(outside: Outside<'_>, campaign: &Id<Campaign>) -> Result<Went, DbFault> {
    let until = after(outside.clock.now(), TIME_FOR_A_BATCH);
    let mut refused = 0_u32;
    for _ in 0..PEOPLE_IN_A_BATCH {
        if outside.clock.now() >= until {
            break;
        }
        let message = match work(outside, |work| work.next(outside, campaign))? {
            Some(Turn::Theirs(message)) => message,
            Some(Turn::NotThem) => continue,
            Some(Turn::Over) | None => return Ok(Went::Over),
        };
        match hand_over(outside, campaign, &message).await? {
            Handed::Taken => refused = 0,
            Handed::Stopped(halt) => return Ok(Went::Stopped(halt)),
            Handed::Refused(fault) => {
                refused = refused.saturating_add(1);
                if refused >= TOO_MANY_REFUSED {
                    let is_costly = true;
                    return Ok(Went::Stopped(Halt { fault, is_costly }));
                }
            }
        }
    }
    Ok(Went::On)
}

/// Sends one batch, and plans the next.
pub async fn send(
    outside: Outside<'_>,
    batch: Batch<'_>,
    claimed: &ClaimedEffect,
) -> Result<(EffectResult, Says), DbFault> {
    let begun = work(outside, |work| work.begin(batch))?;
    if begun != Some(true) {
        return Ok((EffectResult::Dropped, Says::Nothing));
    }
    if work(outside, |work| work.line_up(outside, batch))? == Some(true) {
        // The service was not asked.
        return Ok((EffectResult::Done, Says::Nothing));
    }
    let result = match send_some(outside, batch.campaign).await? {
        Went::Over => EffectResult::Done,
        Went::On => {
            work(outside, |work| plan_next(outside, batch, work, work.now))?;
            EffectResult::Done
        }
        Went::Stopped(Halt { fault, is_costly }) => {
            let now = outside.clock.now();
            let usual = if is_costly { costly_wait } else { wait };
            let pause = fault.retry_after.unwrap_or_else(|| usual(claimed.attempt));
            let at = after(now, pause);
            if at < batch.give_up_at {
                EffectResult::TryAgain { at, fault }
            } else {
                work(outside, |work| work.close(batch.campaign))?;
                EffectResult::Failed(fault)
            }
        }
    };
    let says = Says::of(&result);
    Ok((result, says))
}

fn plan_next(
    outside: Outside<'_>,
    batch: Batch<'_>,
    work: &Work<'_>,
    from: Timestamp,
) -> Result<(), DbFault> {
    let row = work.repos.campaigns().get(batch.campaign)?;
    let rules = match row {
        Some(row) => work.repos.places().rules(&row.studio)?,
        None => None,
    };
    let Some(rules) = rules else {
        return Ok(());
    };
    let id = own_ask(outside).new_id()?;
    let next = Batch {
        number: batch.number.saturating_add(1),
        ..batch
    };
    next.plan((rules.merchant, id), work.repos, from)
}
