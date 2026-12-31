//! What a guest of a webinar does before and after it: they sign up, say that they can't come, and
//! ask for what they were promised.

use openmind_contract::me::Done;
use openmind_contract::online::{
    ClaimLiveGift, LeaveWebinar, LiveGiftClaimed, SignUpForWebinar, SignUpState,
    SignedUpForWebinar, WebinarShown, Webinars,
};
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::{ApiScope, Need};
use openmind_core::contact::Email;
use openmind_core::id::Id;
use openmind_core::locale::Locale;
use openmind_core::online::{
    ClaimState, Door, LINK_AGAIN_AFTER, LinkOf, LiveKind, LiveLetter, LiveRole, MOST_LINKS,
    is_a_name,
};
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_core::studio::StudioState;
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::online::{LiveEventRow, LiveGuestRow, NewsYes};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::entry::is_like_ours;
use super::{gifts, guests_changed, must_open, plans, studio_of, without_handout};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::form::{Form, LONGEST_NAME};

const LONGEST_CONSENT: usize = 1_000;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListWebinars {}

fn is_full(event: &LiveEventRow, repos: &dyn Repos) -> Result<bool, DbFault> {
    let taken = repos.live().seats_taken(&event.id)?;
    Ok(event.seats.is_some_and(|seats| taken >= seats))
}

impl Query for ListWebinars {
    type Answer = Webinars;
    const FACTS: Facts = Facts {
        name: "list_webinars",
        path: "/api/v1/webinars",
        title: "Webinars to come",
        description: "The studio's webinars that someone can sign up for, the next one first, each in all languages it is described in.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Webinars, Stop> {
        let mut items = Vec::new();
        for event in repos.live().webinars_to_come(ask.now)? {
            items.push(WebinarShown {
                time_zone: studio_of(&event, repos)?.time_zone.name().to_owned(),
                is_full: is_full(&event, repos)?,
                gift_name: gifts::name_of(&event, repos)?,
                live_event_id: event.id,
                studio_id: event.studio,
                copy: without_handout(event.copy),
                language: event.language.as_str().to_owned(),
                starts_at: event.times.starts_at,
                ends_at: event.times.ends_at,
                gift: event.gift,
            });
        }
        Ok(Webinars { items })
    }
}

/// What they typed, once it is known to be in order.
struct Typed {
    given_name: String,
    family_name: String,
    email: Email,
    language: Locale,
    news_words: Option<String>,
}

fn news_words(form: &mut Form, typed: Option<&str>) -> Option<String> {
    typed.map(|words| form.text("news_words", words, LONGEST_CONSENT))
}

/// A name that is one, and that nobody takes for the studio.
fn is_fine(name: &str, repos: &dyn Repos) -> Result<bool, DbFault> {
    let company = repos.company().get()?.map(|company| company.name);
    Ok(is_a_name(name) && !is_like_ours(name, &company.unwrap_or_default(), repos)?)
}

fn checked(typed: &SignUpForWebinar, repos: &dyn Repos) -> Result<Typed, Stop> {
    let mut form = Form::default();
    let given_name = form.text("given_name", &typed.given_name, LONGEST_NAME);
    let family_name = form.maybe_text("family_name", &typed.family_name, LONGEST_NAME);
    let email = form.read("email", &typed.email);
    let language = form.read("language", &typed.language);
    let news_words = news_words(&mut form, typed.news_words.as_deref());
    form.check("given_name", is_fine(&given_name, repos)?);
    form.check("family_name", is_fine(&family_name, repos)?);
    form.finish()?;
    Ok(Typed {
        given_name,
        family_name,
        email: email?,
        language: language?,
        news_words,
    })
}

/// The link again, and what comes before it starts.
fn tell(
    event: &LiveEventRow,
    guest: &LiveGuestRow,
    zone: &Zone,
    all: (&dyn Repos, &Ask<'_>),
) -> Result<(), DbFault> {
    let at = guest.link_sent_at;
    let link = (LiveLetter::Link, at.as_millisecond());
    plans::letter((event, guest), link, at, all)?;
    plans::remind(event, guest, zone, all)
}

/// Someone who was there before gets the link once more. Nothing else of theirs changes but a new yes,
/// because anyone could have typed their address.
fn again(
    event: &LiveEventRow,
    mut guest: LiveGuestRow,
    typed: Typed,
    zone: &Zone,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<SignUpState, Stop> {
    let was_stopped = guest.stopped_at.is_some();
    if was_stopped {
        if is_full(event, repos)? {
            return Ok(SignUpState::Full);
        }
        guest.stopped_at = None;
        guests_changed(&event.id, repos, ask)?;
    }
    let at = ask.now;
    let is_time = after(guest.link_sent_at, LINK_AGAIN_AFTER) <= ask.now;
    // Only they can have said that they can't come, so whoever did gets the link once more.
    let may_go = was_stopped || (guest.links_sent < MOST_LINKS && is_time);
    if may_go {
        guest.link_sent_at = ask.now;
        guest.links_sent = guest.links_sent.saturating_add(1);
        // The email says that the box was ticked. Without it, they would never hear so.
        if guest.news.is_none() {
            guest.news = typed.news_words.map(|words| NewsYes { at, words });
        }
    }
    repos.live().keep_guest(&guest)?;
    if may_go {
        tell(event, &guest, zone, (repos, ask))?;
    }
    Ok(SignUpState::In)
}

fn sign_up(
    event: &LiveEventRow,
    typed: Typed,
    zone: &Zone,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<SignUpState, Stop> {
    if !event.state().takes_guests(ask.now) {
        return Ok(SignUpState::Over);
    }
    let is_full = is_full(event, repos)?;
    if let Some(guest) = repos.live().guest_at(&event.id, &typed.email)? {
        let state = again(event, guest, typed, zone, (repos, ask))?;
        // The same for everyone, so it never says who is in.
        return Ok(if is_full { SignUpState::Full } else { state });
    }
    if is_full {
        return Ok(SignUpState::Full);
    }
    let at = ask.now;
    let guest = LiveGuestRow {
        id: ask.new_id()?,
        event: event.id.clone(),
        person: None,
        given_name: typed.given_name,
        family_name: typed.family_name,
        email: typed.email,
        language: typed.language,
        news: typed.news_words.map(|words| NewsYes { at, words }),
        signed_up_at: at,
        link_sent_at: at,
        links_sent: 1,
        stopped_at: None,
        opened_at: None,
        minutes: None,
        claim: None,
    };
    repos.live().keep_guest(&guest)?;
    tell(event, &guest, zone, (repos, ask))?;
    guests_changed(&event.id, repos, ask)?;
    Ok(SignUpState::In)
}

impl Command for SignUpForWebinar {
    type Done = SignedUpForWebinar;
    const FACTS: Facts = Facts {
        name: "sign_up_for_webinar",
        path: "/api/v1/webinars/sign-up",
        title: "Sign up for a webinar",
        description: "Takes a seat for someone, who gets their own link to the live room by email, and reminders before it starts. The answer never says whether the address had signed up before.",
        from: CalledFrom::StudioSites,
        // It writes to whatever address was typed.
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            live_event_id: Id::example(1),
            given_name: "Eve".to_owned(),
            family_name: "Hill".to_owned(),
            email: "eve@example.com".to_owned(),
            language: "en".to_owned(),
            news_words: None,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SignedUpForWebinar, Stop> {
        let event = repos.live().event(&self.live_event_id)?;
        let event = event.filter(|event| event.kind == LiveKind::Webinar);
        let event = event.ok_or(ProblemCode::NotFound)?;
        let studio = studio_of(&event, repos)?;
        if studio.state != StudioState::Open {
            return Err(ProblemCode::NotFound.into());
        }
        let state = sign_up(
            &event,
            checked(self, repos)?,
            &studio.time_zone,
            (repos, ask),
        )?;
        Ok(SignedUpForWebinar { state })
    }
}

/// The guest whose own link this is. `None` for the links of others.
pub(super) fn whose(of: &LinkOf, repos: &dyn Repos) -> Result<Option<LiveGuestRow>, DbFault> {
    match of {
        LinkOf::Guest(guest) => repos.live().guest(guest),
        LinkOf::Host(_) | LinkOf::Helper(_) | LinkOf::Invited => Ok(None),
    }
}

/// The same, where nothing can be done with the links of others.
fn guest_with(
    link: &Token,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(LiveEventRow, LiveGuestRow), Stop> {
    let (link, event) = must_open(link.0.reveal(), repos, ask)?;
    let guest = whose(&link.of, repos)?.ok_or(ProblemCode::NotFound)?;
    Ok((event, guest))
}

pub(super) fn example_link() -> Token {
    Token(Secret::new("a-link-from-an-email".to_owned()))
}

impl Command for LeaveWebinar {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "leave_webinar",
        path: "/api/v1/live/cannot-come",
        title: "Say that I can't come to a webinar",
        description: "Frees the seat of the guest whose link this is, and stops all emails about the webinar. It can be taken back while there is a seat.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            link: example_link(),
            cannot_come: true,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let (event, mut guest) = guest_with(&self.link, repos, ask)?;
        if self.cannot_come == guest.stopped_at.is_some() {
            return Ok(Done {});
        }
        if self.cannot_come {
            guest.stopped_at = Some(ask.now);
        } else {
            // Once it is over, there is no seat to take, but there are emails to get.
            if event.state().takes_guests(ask.now) && is_full(&event, repos)? {
                return Err(ProblemCode::SessionFull.into());
            }
            guest.stopped_at = None;
        }
        repos.live().keep_guest(&guest)?;
        if guest.stopped_at.is_none() {
            let zone = studio_of(&event, repos)?.time_zone;
            plans::remind(&event, &guest, &zone, (repos, ask))?;
        }
        guests_changed(&event.id, repos, ask)?;
        Ok(Done {})
    }
}

impl Command for ClaimLiveGift {
    type Done = LiveGiftClaimed;
    const FACTS: Facts = Facts {
        name: "claim_live_gift",
        path: "/api/v1/live/gift",
        title: "Ask for what guests of a webinar are promised",
        description: "For a guest who stayed long enough. How it went comes by email only. The answer is the same for everyone who may ask.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            link: example_link(),
            news_words: None,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<LiveGiftClaimed, Stop> {
        let (event, mut guest) = guest_with(&self.link, repos, ask)?;
        let mut form = Form::default();
        let words = news_words(&mut form, self.news_words.as_deref());
        form.finish()?;
        if !can_ask(&event, ask) {
            return Err(ProblemCode::WrongMoment.into());
        }
        let at = ask.now;
        if guest.news.is_none() {
            guest.news = words.map(|words| NewsYes { at, words });
        }
        let needs_news = event.gift.as_ref().is_some_and(|gift| gift.needs_news);
        if needs_news && guest.news.is_none() {
            return Ok(LiveGiftClaimed { needs_news: true });
        }
        if guest.claim.is_none() {
            guest.claim = Some((ClaimState::Asked, at));
            gifts::adopt(&mut guest, repos, ask)?;
            if event.counted_at.is_some() {
                gifts::settle(&event, &mut guest, repos, ask)?;
                plans::note_who_waits(&event, &guest, (repos, ask))?;
            } else {
                gifts::look_early(&event.id, &guest, repos, ask)?;
            }
            guests_changed(&event.id, repos, ask)?;
        }
        Ok(LiveGiftClaimed { needs_news: false })
    }
}

/// Whether someone can have been there long enough by now.
fn can_ask(event: &LiveEventRow, ask: &Ask<'_>) -> bool {
    let is_in_time = match event.state().door(LiveRole::Guest, ask.now) {
        Door::Open | Door::Over => true,
        Door::Early | Door::Gone | Door::CalledOff => false,
    };
    let from = event
        .gift
        .as_ref()
        .map(|gift| gift_from(event, gift.stays_for));
    is_in_time && event.elsewhere.is_none() && from.is_some_and(|from| from <= ask.now)
}

pub(super) fn gift_from(event: &LiveEventRow, stays_for: u32) -> jiff::Timestamp {
    let long = jiff::SignedDuration::from_mins(i64::from(stays_for));
    after(event.times.starts_at, long)
}
