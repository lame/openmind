//! The door of the live page: who may come in with which link, and what someone in the room does.

use std::rc::Rc;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::me::Done;
use openmind_contract::online::{
    EnterLive, GiftClaim, InviteToMeeting, LiveEntry, LiveEntryState, LiveEventInfo, LiveGiftState,
    LiveTrouble, ReportLiveTrouble, SayHostIsHere,
};
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::Need;
use openmind_core::cloud::CloudAccess;
use openmind_core::contact::Email;
use openmind_core::keys::Purpose;
use openmind_core::online::{
    Door, LinkOf, LiveKind, LiveLink, LiveRole, MOST_ENTRIES, MOST_INVITES, sounds_like_the_studio,
};
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, LiveMail};
use openmind_ports::repos::online::{LiveEventRow, LiveGuestRow, RoomRef};
use openmind_ports::repos::{Repos, Store};
use openmind_ports::rooms::{Entrant, RoomAt, RoomHost, RoomHosts};
use openmind_ports::service::Written;

use super::guests::{example_link, gift_from, whose};
use super::{gifts, guests_changed, must_open, opened, plans, studio_of, token, without_handout};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, Said, Secrets, Stop};
use crate::actions::Input;
use crate::checkout::follow::plan;
use crate::form::{Form, too_many};
use crate::run::read;
use crate::videos::asking::look;

const HOUR: SignedDuration = SignedDuration::from_hours(1);
const LONGEST_NAME_IN_ROOM: usize = 40;
/// More of the same tells nobody more.
const MOST_TROUBLES: u32 = 9_999;

/// The account with the live rooms.
pub(super) fn open(hosts: &dyn RoomHosts, secrets: &Secrets) -> Option<Rc<dyn RoomHost>> {
    CloudAccess::for_rooms(&secrets.variables).map(|access| hosts.open(access))
}

/// Someone at the door, and what we know of them.
struct AtDoor {
    entry: LiveEntry,
    event: Option<LiveEventRow>,
    guest: Option<LiveGuestRow>,
    link: Option<LiveLink>,
    /// Set for whoever can go in now, if there is a room.
    goes_in: Option<(RoomRef, Entrant)>,
}

fn nothing(state: LiveEntryState) -> LiveEntry {
    LiveEntry {
        state,
        role: None,
        name: None,
        name_refused: false,
        event: None,
        pass: None,
        elsewhere: None,
        invite_link: None,
        cannot_come: false,
        came: false,
        gift: None,
    }
}

fn shut(state: LiveEntryState) -> AtDoor {
    AtDoor {
        entry: nothing(state),
        event: None,
        guest: None,
        link: None,
        goes_in: None,
    }
}

/// How whoever has this link is called in the room.
enum Called {
    As(String),
    /// They say it first.
    NotYet,
    /// It would pass for the studio.
    Refused,
}

fn called(
    link: &LiveLink,
    guest: Option<&LiveGuestRow>,
    typed: Option<&str>,
    repos: &dyn Repos,
) -> Result<Called, DbFault> {
    let company = repos.company().get()?.map(|company| company.name);
    let company = company.unwrap_or_default();
    let name = match &link.of {
        LinkOf::Host(person) => repos
            .people()
            .name(person)?
            .map(|name| format!("{} {}", name.given, name.family).trim().to_owned()),
        LinkOf::Helper(_) => Some(company.clone()),
        LinkOf::Guest(_) => guest.map(|guest| guest.given_name.clone()),
        LinkOf::Invited => {
            return called_as_typed(typed.map(str::trim), &company, repos);
        }
    };
    Ok(Called::As(
        name.filter(|name| !name.is_empty()).unwrap_or(company),
    ))
}

/// Whether others would take whoever has this name for the studio.
pub(super) fn is_like_ours(name: &str, company: &str, repos: &dyn Repos) -> Result<bool, DbFault> {
    let studios = repos.places().studios()?;
    let mut ours: Vec<_> = studios.iter().map(|studio| studio.name.as_str()).collect();
    ours.push(company);
    Ok(sounds_like_the_studio(name, &ours))
}

fn called_as_typed(
    typed: Option<&str>,
    company: &str,
    repos: &dyn Repos,
) -> Result<Called, DbFault> {
    let Some(name) = typed.filter(|name| !name.is_empty()) else {
        return Ok(Called::NotYet);
    };
    let fits = name.chars().count() <= LONGEST_NAME_IN_ROOM
        && !name.contains(char::is_control)
        && !is_like_ours(name, company, repos)?;
    Ok(if fits {
        Called::As(name.to_owned())
    } else {
        Called::Refused
    })
}

/// Theirs in the room. The same person is one there, however often they come in.
fn id_in_room(link: &LiveLink, ask: &Ask<'_>) -> String {
    match &link.of {
        LinkOf::Host(person) => format!("host.{person}"),
        LinkOf::Helper(person) => format!("helper.{person}"),
        LinkOf::Guest(guest) => guest.to_string(),
        // Nobody knows who that is, so nobody is taken for somebody else.
        LinkOf::Invited => {
            let drawn: [u8; 12] = ask.random();
            let hex = drawn.iter().map(|byte| format!("{byte:02x}"));
            format!("invited.{}", hex.collect::<String>())
        }
    }
}

fn about(
    event: &LiveEventRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<LiveEventInfo, DbFault> {
    let company = repos.company().get()?.map(|company| company.name);
    Ok(LiveEventInfo {
        kind: event.kind,
        copy: without_handout(event.copy.clone()),
        language: event.language.as_str().to_owned(),
        company: company.unwrap_or_default(),
        starts_at: event.times.starts_at,
        ends_at: event.times.ends_at,
        opens_at: event.times.opens_at(),
        now,
        time_zone: studio_of(event, repos)?.time_zone.name().to_owned(),
    })
}

fn gift(
    event: &LiveEventRow,
    guest: &LiveGuestRow,
    repos: &dyn Repos,
) -> Result<Option<LiveGiftState>, DbFault> {
    let Some(gift) = event.gift.as_ref().filter(|_| event.elsewhere.is_none()) else {
        return Ok(None);
    };
    Ok(Some(LiveGiftState {
        name: gifts::name_of(event, repos)?,
        stays_for: gift.stays_for,
        only_new: gift.only_new,
        from: gift_from(event, gift.stays_for),
        needs_news: gift.needs_news && guest.news.is_none(),
        claim: match guest.claim {
            None => GiftClaim::NotAsked,
            Some((state, _)) if state.is_settled() => GiftClaim::Told,
            Some(_) => GiftClaim::Asked,
        },
    }))
}

fn state_at(door: Door) -> LiveEntryState {
    match door {
        Door::Early => LiveEntryState::Early,
        // Until there is a pass.
        Door::Open => LiveEntryState::TryAgain,
        Door::Over => LiveEntryState::Over,
        Door::Gone => LiveEntryState::Gone,
        Door::CalledOff => LiveEntryState::CalledOff,
    }
}

/// The links everyone in the world may have are used no more than so often in an hour.
fn check_not_too_many(event: &LiveEventRow, now: Timestamp) -> Result<(), Stop> {
    match event.entries {
        Some((from, count)) if after(from, HOUR) > now && count >= MOST_ENTRIES => {
            Err(too_many(HOUR))
        }
        Some(_) | None => Ok(()),
    }
}

fn at_door(typed: &EnterLive, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AtDoor, Stop> {
    let Some((link, event)) = opened(typed.link.0.reveal(), repos, ask)? else {
        return Ok(shut(LiveEntryState::Unknown));
    };
    let role = link.role();
    let door = event.state().door(role, ask.now);
    if door == Door::Gone {
        return Ok(shut(LiveEntryState::Gone));
    }
    let guest = whose(&link.of, repos)?;
    if guest.is_none() && matches!(link.of, LinkOf::Guest(_)) {
        return Ok(shut(LiveEntryState::Gone));
    }
    let mut entry = nothing(state_at(door));
    entry.role = Some(role);
    entry.event = Some(about(&event, repos, ask.now)?);
    if let Some(guest) = &guest {
        entry.cannot_come = guest.stopped_at.is_some();
        entry.came = guest.opened_at.is_some();
        entry.gift = gift(&event, guest, repos)?;
    }
    let mut goes_in = None;
    if door == Door::Open {
        goes_in = let_in(
            &mut entry,
            (&link, &event, guest.as_ref(), typed),
            repos,
            ask,
        )?;
    }
    Ok(AtDoor {
        entry,
        event: Some(event),
        guest,
        link: Some(link),
        goes_in,
    })
}

type Coming<'a> = (
    &'a LiveLink,
    &'a LiveEventRow,
    Option<&'a LiveGuestRow>,
    &'a EnterLive,
);

/// Decides what someone gets for whom the door is open.
fn let_in(
    entry: &mut LiveEntry,
    (link, event, guest, typed): Coming<'_>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<(RoomRef, Entrant)>, Stop> {
    let root = &ask.secrets.root;
    if event.kind == LiveKind::Meeting && link.role() == LiveRole::Host {
        let link = token(&event.id, LinkOf::Invited, root);
        entry.invite_link = Some(Token(Secret::new(link)));
    }
    if let Some(elsewhere) = &event.elsewhere {
        entry.state = LiveEntryState::Elsewhere;
        entry.elsewhere = Some(elsewhere.clone());
        return Ok(None);
    }
    let name = match called(link, guest, typed.name.as_deref(), repos)? {
        Called::As(name) => name,
        Called::NotYet => {
            entry.state = LiveEntryState::NeedsName;
            return Ok(None);
        }
        Called::Refused => {
            entry.state = LiveEntryState::NeedsName;
            entry.name_refused = true;
            return Ok(None);
        }
    };
    if link.of == LinkOf::Invited {
        check_not_too_many(event, ask.now)?;
    }
    entry.name = Some(name.clone());
    Ok(event.room.clone().map(|room| {
        let who = Entrant {
            id: id_in_room(link, ask),
            name,
            role: link.role(),
            until: event.times.closes_at(),
        };
        (room, who)
    }))
}

/// Asks for a pass before the change begins, because a transaction waits for nothing. `None` for an
/// action that needs nothing from there.
pub(crate) async fn said(
    hosts: &dyn RoomHosts,
    store: &dyn Store,
    ask: &Ask<'_>,
    (path, input): (&str, &str),
) -> Result<Option<Said>, Stop> {
    if path != EnterLive::FACTS.path {
        return Ok(None);
    }
    let typed: EnterLive = read(Input::Json(input))?;
    let mut goes_in = None;
    look(store, &mut |repos| {
        goes_in = at_door(&typed, repos, ask)?.goes_in;
        Ok(())
    })?;
    let Some((room, who)) = goes_in else {
        return Ok(None);
    };
    let Some(host) = open(hosts, ask.secrets) else {
        return Ok(Some(Said::LivePass(None)));
    };
    let room = RoomAt {
        place: &room.place,
        room: &room.room,
    };
    let pass = match host.admit(room, &who).await {
        Written::Done(pass) => Some(pass),
        Written::Maybe(_) | Written::Not(_) => None,
    };
    Ok(Some(Said::LivePass(pass)))
}

fn count(event: &mut LiveEventRow, what: LiveTrouble) {
    let times = event.troubles.entry(what).or_default();
    *times = times.saturating_add(1).min(MOST_TROUBLES);
}

fn note_guest(
    event: &LiveEventRow,
    guest: &mut LiveGuestRow,
    is_in: bool,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(), Stop> {
    // Whoever comes after all has their seat again, and hears from us again.
    if is_in && (guest.opened_at.is_none() || guest.stopped_at.is_some()) {
        guest.opened_at = guest.opened_at.or(Some(ask.now));
        guest.stopped_at = None;
        repos.live().keep_guest(guest)?;
        guests_changed(&event.id, repos, ask)?;
    }
    // They read the email, so the mailbox is theirs, and so is the yes. One whom the studio has to let
    // in first comes in all the same, without a record.
    if guest.news.is_some()
        && guest.person.is_none()
        && !repos.people().waits_for_studio(&guest.email)?
    {
        gifts::adopt(guest, repos, ask)?;
    }
    Ok(())
}

/// What it changes that someone came in, or did not.
fn note(
    door: &mut AtDoor,
    pass: Option<&Option<Secret>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let (Some(event), Some(link)) = (&mut door.event, &door.link) else {
        return Ok(());
    };
    let is_in = pass.is_some_and(Option::is_some) || door.entry.elsewhere.is_some();
    if let Some(guest) = &mut door.guest {
        note_guest(event, guest, is_in, (repos, ask))?;
    }
    if is_in && link.role() == LiveRole::Guest {
        event.guest_seen_at = Some(ask.now);
        repos.live().note_event(event)?;
    }
    match pass {
        Some(None) => count(event, LiveTrouble::Service),
        Some(Some(_)) if link.of == LinkOf::Invited => {
            let hour = event
                .entries
                .filter(|(from, _)| after(*from, HOUR) > ask.now);
            let (from, count) = hour.unwrap_or((ask.now, 0));
            event.entries = Some((from, count.saturating_add(1)));
        }
        Some(Some(_)) | None => return Ok(()),
    }
    Ok(repos.live().note_event(event)?)
}

impl Command for EnterLive {
    type Done = LiveEntry;
    const FACTS: Facts = Facts {
        name: "enter_live",
        path: "/api/v1/live/enter",
        title: "Open a link of the live page",
        description: "Says how a webinar or a meeting stands for whoever has this link, and lets them into the room when its doors are open.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            link: example_link(),
            name: None,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<LiveEntry, Stop> {
        let mut door = at_door(self, repos, ask)?;
        // A room may have been made since the pass was asked for. Then they ask again.
        let pass = match (&door.goes_in, ask.outside) {
            (Some(_), Some(Said::LivePass(pass))) => Some(pass),
            _ => None,
        };
        note(&mut door, pass, repos, ask)?;
        let has_no_room = |event: &&LiveEventRow| event.room.is_none();
        let is_waiting = door.entry.state == LiveEntryState::TryAgain;
        if let Some(event) = door
            .event
            .as_ref()
            .filter(|_| is_waiting)
            .filter(has_no_room)
        {
            plans::room_for_who_waits(event, repos, ask)?;
        }
        let mut entry = door.entry;
        if let Some(Some(pass)) = pass {
            entry.state = LiveEntryState::Open;
            entry.pass = Some(Token(pass.clone()));
        }
        Ok(entry)
    }
}

/// The host in their room, now.
fn host_with(link: &Token, repos: &dyn Repos, ask: &Ask<'_>) -> Result<LiveEventRow, Stop> {
    let (link, event) = must_open(link.0.reveal(), repos, ask)?;
    if link.role() != LiveRole::Host {
        return Err(ProblemCode::NotFound.into());
    }
    if event.state().door(LiveRole::Host, ask.now) != Door::Open {
        return Err(ProblemCode::WrongMoment.into());
    }
    Ok(event)
}

impl Command for SayHostIsHere {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "say_host_is_here",
        path: "/api/v1/live/host-is-here",
        title: "Say that the host is in the room",
        description: "The live page of the host says so twice a minute, and guests can come in before the start.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            link: example_link(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut event = host_with(&self.link, repos, ask)?;
        event.host_seen_at = Some(ask.now);
        repos.live().note_event(&event)?;
        Ok(Done {})
    }
}

impl Command for InviteToMeeting {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "invite_to_meeting",
        path: "/api/v1/live/invite",
        title: "Send the link of a meeting to someone",
        description: "Its host does so from inside the room. The address goes into this one email and is not kept.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            link: example_link(),
            email: "gus@example.com".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut form = Form::default();
        let email = form.read::<Email>("email", &self.email);
        form.finish()?;
        let mut event = host_with(&self.link, repos, ask)?;
        if event.kind != LiveKind::Meeting {
            return Err(ProblemCode::NotFound.into());
        }
        if event.invites >= MOST_INVITES {
            return Err(too_many(HOUR));
        }
        event.invites = event.invites.saturating_add(1);
        repos.live().note_event(&event)?;
        let plain = Secret::new(email?.as_str().to_owned());
        let (root, about) = (&ask.secrets.root, event.id.as_str());
        let sealed = root.seal(Purpose::LiveInvite, about, &plain, ask.random());
        let id = &event.id;
        let effect = Effect::SendLive(LiveMail::Invite {
            event: id.clone(),
            address: sealed.map_err(|_| DbFault::TooLarge)?,
            language: event.language.as_str().to_owned(),
        });
        let once = format!("send_live_invite:{id}:{}", event.invites);
        let lane = format!("live_invite:{id}:{}", event.invites);
        plan(effect, (once, lane), ask.now, (repos, ask))?;
        Ok(Done {})
    }
}

impl Command for ReportLiveTrouble {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "report_live_trouble",
        path: "/api/v1/live/trouble",
        title: "Say that the live room did not work",
        description: "The live page counts how often someone did not get in or lost the room. Staff see only the number.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            link: example_link(),
            what: LiveTrouble::Join,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let (_, mut event) = must_open(self.link.0.reveal(), repos, ask)?;
        // The page can't know what the service said to us.
        if self.what != LiveTrouble::Service {
            count(&mut event, self.what);
            repos.live().note_event(&event)?;
        }
        Ok(Done {})
    }
}
