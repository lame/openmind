//! What staff do with webinars and meetings: plan, change and stop them, and see who signed up.

use std::collections::BTreeMap;

use jiff::civil::{Date, Time};
use jiff::{SignedDuration, Timestamp};
use openmind_contract::me::Done;
use openmind_contract::online::{
    ChangeLive, LiveCopy, LiveGift, LiveGuestInfo, LiveGuests, LiveLinks, LivePlan, LivePlanned,
    LiveStanding, LiveWhen, OfficeLive, OfficeLiveEvent, PlanLive, StopLive,
};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sign_in::Token;
use openmind_contract::videos::NamedPerson;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::cloud::CloudAccess;
use openmind_core::id::{Id, LiveEvent, Person, Studio};
use openmind_core::locale::Locale;
use openmind_core::merchant::MerchantState;
use openmind_core::online::{
    Door, LONGEST, LinkOf, LiveKind, LiveLetter, LiveRole, LiveTimes, MOST_SEATS, NOW_LASTS,
};
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::repos::online::{LiveEventRow, LiveGuestRow};
use openmind_ports::repos::{Repos, Saved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::rooms::totals;
use super::{address, changed, manages, plans, studio_of};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::form::Form;
use crate::passes::right_of;
use crate::plan::slot_on;
use crate::sign_in::may_sign_in;

const LONGEST_TITLE: usize = 120;
const LONGEST_DESCRIPTION: usize = 2_000;
const SHORTEST: u32 = 5;
const MOST_LISTED: u32 = 100;
/// Nobody plans further ahead, so a wrong year is noticed.
const FURTHEST: SignedDuration = SignedDuration::from_hours(400 * 24);

/// A plan that is in order.
struct Checked {
    copy: BTreeMap<String, LiveCopy>,
    language: Locale,
    times: LiveTimes,
    seats: Option<u32>,
    host: Option<Id<Person>>,
    elsewhere: Option<String>,
    gift: Option<LiveGift>,
}

struct Setting<'a> {
    kind: LiveKind,
    zone: Zone,
    /// What it was, if it is changed.
    before: Option<&'a LiveEventRow>,
}

fn checked_copy(
    form: &mut Form,
    typed: &BTreeMap<String, LiveCopy>,
    own: &Locale,
) -> BTreeMap<String, LiveCopy> {
    form.languages("copy", typed, own);
    let words = typed.iter().map(|(language, words)| {
        let words = LiveCopy {
            title: form.text("copy.title", &words.title, LONGEST_TITLE),
            description: form.lines("copy.description", &words.description, LONGEST_DESCRIPTION),
            handout: form.web_address("copy.handout", words.handout.as_deref()),
        };
        (language.clone(), words)
    });
    words.collect()
}

/// Someone from the team, or whoever makes a meeting that has no other host.
fn checked_host(
    form: &mut Form,
    plan: &LivePlan,
    setting: &Setting<'_>,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<Option<Id<Person>>, DbFault> {
    let Some(host) = &plan.host_id else {
        let is_needed = setting.kind == LiveKind::Meeting;
        let before = setting.before.and_then(|before| before.host.clone());
        return Ok(before
            .or_else(|| ask.person().ok().cloned())
            .filter(|_| is_needed));
    };
    let works_here = may_sign_in(host, repos)? && !repos.people().roles(host)?.is_empty();
    form.check("host_id", works_here);
    Ok(Some(host.clone()))
}

fn check_gift(
    form: &mut Form,
    plan: &LivePlan,
    setting: &Setting<'_>,
    minutes: i64,
    repos: &dyn Repos,
) -> Result<(), DbFault> {
    let Some(gift) = &plan.gift else {
        return Ok(());
    };
    form.check("gift", setting.kind == LiveKind::Webinar);
    form.check(
        "gift.stays_for",
        (1..=minutes).contains(&i64::from(gift.stays_for)),
    );
    let mut products = repos.products().all()?.into_iter();
    let product = products.find(|row| row.id == gift.product_id);
    let product = product.filter(|row| right_of(&row.terms).is_some());
    let merchants = repos.books().merchants()?;
    // The old system may still say who has what. Then no pass is given here.
    let can_give = product.is_some_and(|product| {
        merchants.iter().any(|one| {
            one.id == product.merchant
                && matches!(one.state, MerchantState::Setup | MerchantState::Live)
        })
    });
    form.check("gift.product_id", can_give);
    Ok(())
}

/// By the clock of the studio. A meeting that is open at once has no other time later.
fn times(plan: &LivePlan, setting: &Setting<'_>, ask: &Ask<'_>) -> Result<LiveTimes, Stop> {
    let LiveWhen::At { day, time, minutes } = &plan.when else {
        let mut form = Form::default();
        form.check("when", setting.kind == LiveKind::Meeting);
        if let Some(before) = setting.before {
            form.check("when", before.times.is_at_once);
            form.finish()?;
            return Ok(before.times);
        }
        form.finish()?;
        return Ok(LiveTimes {
            starts_at: ask.now,
            ends_at: after(ask.now, SignedDuration::from_mins(i64::from(NOW_LASTS))),
            is_at_once: true,
        });
    };
    let mut form = Form::default();
    let day: Result<Date, _> = form.read("when.day", day);
    let time: Result<Time, _> = form.read("when.time", time);
    form.check("when.minutes", (SHORTEST..=LONGEST).contains(minutes));
    let was_at_once = setting.before.is_some_and(|before| before.times.is_at_once);
    form.check("when", !was_at_once);
    form.finish()?;
    let slot = slot_on(&setting.zone, day?, time?, *minutes)?;
    let times = LiveTimes {
        starts_at: slot.starts_at,
        ends_at: slot.ends_at,
        is_at_once: false,
    };
    let is_as_before = setting.before.is_some_and(|before| before.times == times);
    let is_ahead = slot.starts_at > ask.now && slot.starts_at < after(ask.now, FURTHEST);
    let mut form = Form::default();
    form.check("when.day", is_as_before || is_ahead);
    form.finish()?;
    Ok(times)
}

fn checked(
    plan: &LivePlan,
    setting: &Setting<'_>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Checked, Stop> {
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    let times = times(plan, setting, ask)?;
    let mut form = Form::default();
    let copy = checked_copy(&mut form, &plan.copy, &company.default_locale);
    let language: Result<Locale, _> = form.read("language", &plan.language);
    let is_webinar = setting.kind == LiveKind::Webinar;
    match plan.seats {
        Some(seats) => form.check("seats", is_webinar && (1..=MOST_SEATS).contains(&seats)),
        None if is_webinar => form.refuse("seats", FieldCode::Missing),
        None => {}
    }
    let host = checked_host(&mut form, plan, setting, (repos, ask))?;
    let elsewhere = form.web_address("elsewhere", plan.elsewhere.as_deref());
    let minutes = times.ends_at.duration_since(times.starts_at).as_mins();
    check_gift(&mut form, plan, setting, minutes, repos)?;
    form.finish()?;
    if elsewhere.is_none() && CloudAccess::for_rooms(&ask.secrets.variables).is_none() {
        return Err(ProblemCode::NotSetUpHere.into());
    }
    Ok(Checked {
        copy,
        language: language?,
        times,
        seats: plan.seats,
        host,
        elsewhere,
        gift: plan.gift.clone(),
    })
}

/// One of this studio.
fn of_studio(
    id: &Id<LiveEvent>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
) -> Result<LiveEventRow, Stop> {
    let event = repos.live().event(id)?;
    let event = event.filter(|event| event.studio == *studio);
    Ok(event.ok_or(ProblemCode::NotFound)?)
}

/// That it is off. Where it ran early for some, the others were still to come.
fn tell_who_was_to_come(
    event: &LiveEventRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    if ask.now >= event.times.starts_at {
        return Ok(());
    }
    let is_for_all = event.state().was_called_off();
    for guest in repos.live().guests(&event.id)? {
        if is_for_all || guest.opened_at.is_none() {
            let news = (LiveLetter::CalledOff, 0);
            plans::letter((event, &guest), news, ask.now, (repos, ask))?;
        }
    }
    Ok(())
}

fn is_done(event: &LiveEventRow, now: Timestamp) -> bool {
    match event.state().door(LiveRole::Host, now) {
        Door::Over | Door::Gone | Door::CalledOff => true,
        Door::Early | Door::Open => false,
    }
}

fn example_plan() -> LivePlan {
    let copy = LiveCopy {
        title: "Sleep, and how to get more of it".to_owned(),
        description: "An hour with time for questions.".to_owned(),
        handout: None,
    };
    LivePlan {
        copy: BTreeMap::from([("en".to_owned(), copy)]),
        language: "en".to_owned(),
        when: LiveWhen::At {
            day: "2027-01-28".to_owned(),
            time: "19:30".to_owned(),
            minutes: 60,
        },
        seats: Some(100),
        host_id: None,
        elsewhere: None,
        gift: None,
    }
}

impl Command for PlanLive {
    type Done = LivePlanned;
    const FACTS: Facts = Facts {
        name: "plan_live",
        path: "/api/v1/live/plan",
        title: "Plan a webinar or a meeting",
        description: "Makes a live room. For a webinar, guests sign up, get a link of their own by email and are reminded of it. For a meeting there is one link for everyone, and it can be open at once.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            kind: LiveKind::Webinar,
            plan: example_plan(),
        }
    }

    fn needs(&self) -> Need {
        manages(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<LivePlanned, Stop> {
        let mut studios = repos.places().studios()?.into_iter();
        let studio = studios.find(|one| one.id == self.studio_id);
        let setting = Setting {
            kind: self.kind,
            zone: studio.ok_or(ProblemCode::NotFound)?.time_zone,
            before: None,
        };
        let plan = checked(&self.plan, &setting, repos, ask)?;
        let event = LiveEventRow {
            id: ask.new_id()?,
            studio: self.studio_id.clone(),
            kind: self.kind,
            copy: plan.copy,
            language: plan.language,
            times: plan.times,
            seats: plan.seats,
            host: plan.host,
            elsewhere: plan.elsewhere,
            gift: plan.gift,
            origin: ask.origin.to_owned(),
            made_by: ask.person()?.clone(),
            stopped_at: None,
            room: None,
            host_seen_at: None,
            guest_seen_at: None,
            closed_at: None,
            counted_at: None,
            entries: None,
            invites: 0,
            troubles: BTreeMap::new(),
            totals: None,
            forgotten_at: None,
            created_at: ask.now,
            version: 1,
        };
        repos.live().add_event(&event)?;
        plans::room(&event, event.version, repos, ask)?;
        plans::end(&event, repos, ask)?;
        plans::notes(&event, false, repos, ask)?;
        changed(&event.id, repos, ask)?;
        Ok(LivePlanned {
            live_event_id: event.id,
        })
    }
}

/// What follows from another time: everything that was planned for the old one lapses by itself.
fn moved(event: &LiveEventRow, zone: &Zone, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    plans::end(event, repos, ask)?;
    for mut guest in repos.live().guests(&event.id)? {
        if guest.stopped_at.is_some() {
            continue;
        }
        guest.link_sent_at = ask.now;
        repos.live().keep_guest(&guest)?;
        let news = (LiveLetter::Moved, i64::from(event.version));
        plans::letter((event, &guest), news, ask.now, (repos, ask))?;
        plans::remind(event, &guest, zone, (repos, ask))?;
    }
    Ok(())
}

impl Command for ChangeLive {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_live",
        path: "/api/v1/live/change",
        title: "Change a webinar or a meeting",
        description: "Changes what was planned, before it is over. Links stay the same. If it has another time, every guest hears so by email.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            live_event_id: Id::example(1),
            plan: example_plan(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        manages(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let before = of_studio(&self.live_event_id, &self.studio_id, repos)?;
        if is_done(&before, ask.now) {
            return Err(ProblemCode::WrongMoment.into());
        }
        let zone = studio_of(&before, repos)?.time_zone;
        let setting = Setting {
            kind: before.kind,
            zone: zone.clone(),
            before: Some(&before),
        };
        let plan = checked(&self.plan, &setting, repos, ask)?;
        let has_moved = plan.times != before.times;
        let speaks_otherwise = plan.language != before.language;
        // Nobody who is in the room is left behind in it.
        if has_begun(&before, ask.now) && (has_moved || speaks_otherwise) {
            return Err(ProblemCode::WrongMoment.into());
        }
        let mut event = LiveEventRow {
            copy: plan.copy,
            language: plan.language,
            times: plan.times,
            seats: plan.seats,
            host: plan.host,
            elsewhere: plan.elsewhere,
            gift: plan.gift,
            origin: ask.origin.to_owned(),
            version: self.version,
            ..before
        };
        if repos.live().change_event(&event)? == Saved::SomeoneElseChangedIt {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        event.version = event.version.saturating_add(1);
        // A room writes down what is said in one language only.
        if speaks_otherwise && let Some(room) = event.room.take() {
            repos.live().note_event(&event)?;
            plans::leave(&event.id, room, repos, ask)?;
        }
        plans::room(&event, event.version, repos, ask)?;
        if has_moved {
            moved(&event, &zone, repos, ask)?;
        }
        plans::notes(&event, false, repos, ask)?;
        changed(&event.id, repos, ask)?;
        Ok(Done {})
    }
}

/// Whether someone can be in the room now. That the host tried it out before is no beginning.
fn has_begun(event: &LiveEventRow, now: Timestamp) -> bool {
    event.state().door(LiveRole::Guest, now) == Door::Open
}

impl Command for StopLive {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "stop_live",
        path: "/api/v1/live/stop",
        title: "Call off or end a webinar or a meeting",
        description: "Before it began, it is called off and every guest hears so by email. While it goes on, it ends for everyone in the room. Neither can be taken back.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditSchedule),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            live_event_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        manages(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut event = of_studio(&self.live_event_id, &self.studio_id, repos)?;
        if is_done(&event, ask.now) {
            return Err(ProblemCode::WrongMoment.into());
        }
        event.stopped_at = Some(ask.now);
        repos.live().note_event(&event)?;
        plans::end(&event, repos, ask)?;
        tell_who_was_to_come(&event, repos, ask)?;
        changed(&event.id, repos, ask)?;
        Ok(Done {})
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListOfficeLive {
    pub studio_id: Id<Studio>,
}

fn standing(event: &LiveEventRow, now: Timestamp) -> LiveStanding {
    match event.state().door(LiveRole::Guest, now) {
        Door::Early => LiveStanding::Planned,
        Door::Open => LiveStanding::Open,
        // One that was called off long ago still was.
        Door::Gone if event.state().was_called_off() => LiveStanding::CalledOff,
        Door::Over | Door::Gone => LiveStanding::Over,
        Door::CalledOff => LiveStanding::CalledOff,
    }
}

/// For whoever asks. None once nobody comes in any more.
fn links(event: &LiveEventRow, ask: &Ask<'_>) -> Option<LiveLinks> {
    let person = ask.person().ok().filter(|_| !is_done(event, ask.now))?;
    let link = |of| Token(Secret::new(address(event, of, &ask.secrets.root)));
    let is_webinar = event.kind == LiveKind::Webinar;
    Some(LiveLinks {
        host: link(LinkOf::Host(person.clone())),
        helper: is_webinar.then(|| link(LinkOf::Helper(person.clone()))),
        invite: (!is_webinar).then(|| link(LinkOf::Invited)),
    })
}

fn named(person: &Id<Person>, repos: &dyn Repos) -> Result<Option<NamedPerson>, DbFault> {
    let name = repos.people().name(person)?;
    Ok(name.map(|name| NamedPerson {
        person_id: person.clone(),
        name: format!("{} {}", name.given, name.family).trim().to_owned(),
    }))
}

fn info(event: LiveEventRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OfficeLiveEvent, DbFault> {
    let host = event.host.as_ref();
    let numbers = match (&event.totals, event.kind) {
        (Some(totals), LiveKind::Webinar) => Some(totals.clone()),
        (None, LiveKind::Webinar) => Some(totals(&event, &repos.live().guests(&event.id)?)),
        (_, LiveKind::Meeting) => None,
    };
    Ok(OfficeLiveEvent {
        standing: standing(&event, ask.now),
        links: links(&event, ask),
        host: host.map_or(Ok(None), |host| named(host, repos))?,
        totals: numbers,
        has_room: event.room.is_some(),
        live_event_id: event.id,
        kind: event.kind,
        copy: event.copy,
        language: event.language.as_str().to_owned(),
        starts_at: event.times.starts_at,
        ends_at: event.times.ends_at,
        is_at_once: event.times.is_at_once,
        seats: event.seats,
        elsewhere: event.elsewhere,
        gift: event.gift,
        troubles: event.troubles,
        version: event.version,
    })
}

impl Query for ListOfficeLive {
    type Answer = OfficeLive;
    const FACTS: Facts = Facts {
        name: "list_office_live",
        path: "/api/v1/live/office",
        title: "Webinars and meetings of a studio",
        description: "What is planned and what is over, the latest first, with the numbers of each webinar and the links for whoever asks.",
        from: CalledFrom::OwnPages,
        // The links let whoever has them into the room.
        scope: None,
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        manages(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OfficeLive, Stop> {
        let rows = repos.live().events(&self.studio_id, MOST_LISTED)?;
        let items: Result<_, DbFault> = rows.into_iter().map(|row| info(row, repos, ask)).collect();
        Ok(OfficeLive {
            is_set_up: CloudAccess::for_rooms(&ask.secrets.variables).is_some(),
            items: items?,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetLiveGuests {
    pub studio_id: Id<Studio>,
    pub live_event_id: Id<LiveEvent>,
}

fn guest_info(guest: LiveGuestRow) -> LiveGuestInfo {
    let name = format!("{} {}", guest.given_name, guest.family_name);
    LiveGuestInfo {
        live_guest_id: guest.id,
        person_id: guest.person,
        name: name.trim().to_owned(),
        email: guest.email.as_str().to_owned(),
        language: guest.language.as_str().to_owned(),
        signed_up_at: guest.signed_up_at,
        cannot_come: guest.stopped_at.is_some(),
        said_yes_to_news: guest.news.is_some(),
        opened: guest.opened_at.is_some(),
        minutes: guest.minutes,
        claim: guest.claim.map(|(state, _)| state),
    }
}

impl Query for GetLiveGuests {
    type Answer = LiveGuests;
    const FACTS: Facts = Facts {
        name: "get_live_guests",
        path: "/api/v1/live/guests",
        title: "Who signed up for a webinar",
        description: "The guests with their addresses, and once it is over, how long each was there. The list is deleted 90 days after the webinar.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            live_event_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        // Names and addresses, so making the schedule is not enough.
        Need::Can(
            Permission::PeopleView,
            Scope::Studio(self.studio_id.clone()),
        )
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<LiveGuests, Stop> {
        let event = of_studio(&self.live_event_id, &self.studio_id, repos)?;
        let guests = repos.live().guests(&event.id)?.into_iter();
        Ok(LiveGuests {
            items: guests.map(guest_info).collect(),
            kept_until: event.times.guests_until(),
        })
    }
}
