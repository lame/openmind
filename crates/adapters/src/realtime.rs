//! Cloudflare `RealtimeKit`, whose rooms webinars and meetings take place in.
//!
//! Written from Cloudflare's API description, `cloudflare/api-schemas`, and from what an earlier
//! project learned from the real service. This code itself was not tried against it yet:
//! docs/design/13-open-points.md.

use std::collections::BTreeMap;
use std::rc::Rc;

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::cloud::CloudAccess;
use openmind_core::locale::Locale;
use openmind_core::online::Stay;
use openmind_core::secret::Secret;
use openmind_ports::http::{Method, Request, Url};
use openmind_ports::rooms::{Entrant, NewRoom, RoomAt, RoomHost, RoomHosts, Stays};
use openmind_ports::service::{FaultKind, Resend, Service, ServiceFault, Step, Written};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::client::{Outside, ServiceClient};
use crate::cloudflare::{account, map, profile, request, unwritable};

mod roles;

const PLACES: Step = Step("realtime.list_apps");
const MAKE_PLACE: Step = Step("realtime.make_app");
const ROLES: Step = Step("realtime.list_roles");
const MAKE_ROLE: Step = Step("realtime.make_role");
const MAKE_ROOM: Step = Step("realtime.make_room");
const LISTEN: Step = Step("realtime.set_captions");
const ADMIT: Step = Step("realtime.admit");
const LOCK: Step = Step("realtime.lock_room");
const CLOSE: Step = Step("realtime.close_room");
const WHO_CAME: Step = Step("realtime.who_came");
const WHO_IS_LISTED: Step = Step("realtime.who_is_listed");
const FORGET: Step = Step("realtime.forget");

const PAGE: usize = 100;
/// Each one is a call of its own.
const FORGET_AT_ONCE: usize = 20;
/// Far more than one room can have. It ends a list that never does.
const MOST_PAGES: usize = 100;

#[derive(Clone)]
pub struct RealtimeHosts {
    client: ServiceClient,
}

impl std::fmt::Debug for RealtimeHosts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RealtimeHosts")
    }
}

impl RealtimeHosts {
    pub fn new(outside: Outside) -> Self {
        Self {
            client: ServiceClient::new(outside, profile(Service::RealtimeKit)),
        }
    }
}

impl RoomHosts for RealtimeHosts {
    fn open(&self, access: CloudAccess) -> Rc<dyn RoomHost> {
        Rc::new(Realtime {
            client: self.client.clone(),
            access,
        })
    }
}

struct Realtime {
    client: ServiceClient,
    access: CloudAccess,
}

#[derive(Deserialize)]
struct Told<T> {
    data: T,
}

#[derive(Deserialize)]
struct Named {
    id: String,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct NewApp {
    app: Named,
}

#[derive(Deserialize)]
struct WithId {
    id: String,
}

#[derive(Deserialize)]
struct Pass {
    token: String,
}

#[derive(Deserialize)]
struct Paged<T> {
    data: T,
    paging: Paging,
}

#[derive(Deserialize)]
struct Paging {
    total_count: usize,
}

#[derive(Deserialize)]
struct Sessions {
    sessions: Vec<Session>,
}

#[derive(Deserialize)]
struct Session {
    id: String,
    associated_id: Option<String>,
    ended_at: Option<Timestamp>,
}

#[derive(Deserialize)]
struct Participants {
    participants: Vec<Participant>,
}

#[derive(Deserialize)]
struct Participant {
    custom_participant_id: Option<String>,
    joined_at: Option<Timestamp>,
    left_at: Option<Timestamp>,
    #[serde(default)]
    peer_events: Vec<PeerEvent>,
}

#[derive(Deserialize)]
struct PeerEvent {
    event_name: String,
    peer_id: String,
    created_at: Timestamp,
}

/// One person's times in one session. Each connection has a number of its own.
fn stays_of(person: &Participant, ended: Option<Timestamp>) -> Vec<Stay> {
    let mut stays: BTreeMap<&str, Stay> = BTreeMap::new();
    let of = |name: &'static str| {
        let events = person.peer_events.iter();
        events.filter(move |event| event.event_name == name)
    };
    for event in of("PEER_JOINING") {
        let stay = Stay {
            from: event.created_at,
            until: ended,
        };
        stays.entry(&event.peer_id).or_insert(stay);
    }
    // After every arrival, because nothing promises the order of the list.
    for event in of("PEER_LEAVING") {
        if let Some(stay) = stays.get_mut(event.peer_id.as_str()) {
            stay.until = Some(event.created_at);
        }
    }
    if stays.is_empty() {
        let whole = person.joined_at.map(|from| Stay {
            from,
            until: person.left_at.or(ended),
        });
        return whole.into_iter().collect();
    }
    stays.into_values().collect()
}

/// The language that Cloudflare listens for.
fn heard_as(language: &Locale) -> &'static str {
    match language.as_str().split('-').next() {
        Some("es") => "es-419",
        Some(_) | None => "en-US",
    }
}

/// What was wanted is so already.
fn gone_is_fine(written: Written<()>) -> Written<()> {
    match written {
        Written::Not(fault) if fault.kind == FaultKind::NotFound => Written::Done(()),
        written @ (Written::Done(()) | Written::Maybe(_) | Written::Not(_)) => written,
    }
}

fn changed_format(step: Step) -> ServiceFault {
    ServiceFault {
        kind: FaultKind::ChangedFormat,
        ..unwritable(Service::RealtimeKit, step)
    }
}

impl Realtime {
    fn url(&self) -> Url {
        account(&self.access).step("realtime").step("kit")
    }

    fn room(&self, room: RoomAt<'_>) -> Url {
        self.url().step(room.place).step("meetings").step(room.room)
    }

    async fn get<T: DeserializeOwned>(&self, step: Step, url: Url) -> Result<T, ServiceFault> {
        let request = request(&self.access, Method::Get, url);
        self.client.read(step, request).await
    }

    fn change(
        &self,
        step: Step,
        (method, url): (Method, Url),
        body: &Value,
    ) -> Result<Request, ServiceFault> {
        let request = request(&self.access, method, url).json(body);
        request.map_err(|_| unwritable(Service::RealtimeKit, step))
    }

    /// For what is the same when it is done twice. Only that it went well matters.
    async fn set(&self, step: Step, to: (Method, Url), body: &Value) -> Written<()> {
        let request = match self.change(step, to, body) {
            Ok(request) => request,
            Err(fault) => return Written::Not(fault),
        };
        let change = (request, Resend::SameResult);
        self.client.write_for(step, change, |_| Some(())).await
    }

    async fn make<T: DeserializeOwned>(
        &self,
        step: Step,
        url: Url,
        body: &Value,
        resend: Resend,
    ) -> Written<T> {
        match self.change(step, (Method::Post, url), body) {
            Ok(request) => {
                let made = self.client.write::<Told<T>>(step, request, resend).await;
                map(made, |told| told.data)
            }
            Err(fault) => Written::Not(fault),
        }
    }

    /// The place of a company, by its name. A second one of the same name would be harmless.
    async fn place(&self, company: &str) -> Written<String> {
        let name = format!("Openmind {company}");
        let url = self.url().step("apps");
        let known: Told<Vec<Named>> = match self.get(PLACES, url.clone()).await {
            Ok(known) => known,
            Err(fault) => return Written::Not(fault),
        };
        if let Some(place) = known.data.into_iter().find(|place| place.name == name) {
            return Written::Done(place.id);
        }
        let body = json!({ "name": name });
        let made = self.make::<NewApp>(MAKE_PLACE, url, &body, Resend::OnlyIfBusy);
        map(made.await, |made| made.app.id)
    }

    async fn roles(&self, place: &str) -> Written<()> {
        let url = self.url().step(place).step("presets");
        let list = url.clone().query("per_page", "100");
        let known: Told<Vec<Named>> = match self.get(ROLES, list).await {
            Ok(known) => known,
            Err(fault) => return Written::Not(fault),
        };
        for role in roles::ROLES {
            let name = roles::name(role);
            if known.data.iter().any(|known| known.name == name) {
                continue;
            }
            let body = roles::role(role);
            let made = self.make::<Value>(MAKE_ROLE, url.clone(), &body, Resend::OnlyIfBusy);
            match made.await {
                Written::Done(_) => {}
                Written::Maybe(fault) => return Written::Maybe(fault),
                Written::Not(fault) => return Written::Not(fault),
            }
        }
        Written::Done(())
    }

    /// A whole list. One that ends before its own count is an error, and never a short list.
    async fn whole<T: DeserializeOwned, I>(
        &self,
        url: &Url,
        items: impl Fn(T) -> Vec<I>,
    ) -> Result<Vec<I>, ServiceFault> {
        let mut all = Vec::new();
        for page in 1..=MOST_PAGES {
            let url = url
                .clone()
                .query("page_no", &page.to_string())
                .query("per_page", &PAGE.to_string());
            let told: Paged<T> = self.get(WHO_CAME, url).await?;
            let some = items(told.data);
            let is_last = some.is_empty();
            all.extend(some);
            if all.len() >= told.paging.total_count {
                return Ok(all);
            }
            if is_last {
                break;
            }
        }
        Err(changed_format(WHO_CAME))
    }
}

#[async_trait(?Send)]
impl RoomHost for Realtime {
    async fn prepare(&self, company: &str) -> Written<String> {
        let place = match self.place(company).await {
            Written::Done(place) => place,
            written @ (Written::Maybe(_) | Written::Not(_)) => return written,
        };
        map(self.roles(&place).await, |()| place)
    }

    async fn make_room(&self, place: &str, room: &NewRoom) -> Written<String> {
        let url = self.url().step(place).step("meetings");
        let body = json!({ "title": room.title });
        // A second one that nobody has a link to costs nothing.
        let made = self.make::<WithId>(MAKE_ROOM, url, &body, Resend::SameResult);
        let made = match made.await {
            Written::Done(made) => made.id,
            Written::Maybe(fault) => return Written::Maybe(fault),
            Written::Not(fault) => return Written::Not(fault),
        };
        let listen = json!({ "ai_config": { "transcription": {
            "language": heard_as(&room.language),
            "keywords": room.words,
            // It would leave out words about the body.
            "profanity_filter": false,
        } } });
        let at = RoomAt { place, room: &made };
        // Without it the room is still a room, and its captions are for English.
        let _listens = self
            .set(LISTEN, (Method::Patch, self.room(at)), &listen)
            .await;
        Written::Done(made)
    }

    async fn admit(&self, room: RoomAt<'_>, who: &Entrant) -> Written<Secret> {
        let body = json!({
            "name": who.name,
            "preset_name": roles::name(who.role),
            "custom_participant_id": who.id,
            "token": { "expires_on": who.until.to_string() },
        });
        let url = self.room(room).step("participants");
        let made = self.make::<Pass>(ADMIT, url, &body, Resend::SameResult);
        map(made.await, |pass| Secret::new(pass.token))
    }

    async fn close(&self, room: RoomAt<'_>) -> Written<()> {
        let url = self.room(room);
        let shut = json!({ "status": "INACTIVE" });
        // First the door, or whoever is sent home comes back.
        let locked = self.set(LOCK, (Method::Patch, url.clone()), &shut).await;
        let locked = gone_is_fine(locked);
        if locked != Written::Done(()) {
            return locked;
        }
        let all = (Method::Post, url.step("active-session").step("kick-all"));
        gone_is_fine(self.set(CLOSE, all, &json!({})).await)
    }

    async fn stays(&self, room: RoomAt<'_>) -> Result<Stays, ServiceFault> {
        let sessions = self.url().step(room.place).step("sessions");
        let of_room = sessions
            .clone()
            .query("associated_id", room.room)
            .query("sort_by", "createdAt")
            .query("sort_order", "ASC");
        let mut stays = Stays::new();
        let all = self.whole(&of_room, |told: Sessions| told.sessions).await?;
        for session in all {
            if session.associated_id.as_deref() != Some(room.room) {
                continue;
            }
            let people = sessions.clone().step(&session.id).step("participants");
            let people = people.query("include_peer_events", "true");
            let people = self.whole(&people, |told: Participants| told.participants);
            for person in people.await? {
                let theirs = stays_of(&person, session.ended_at);
                if let Some(id) = person.custom_participant_id {
                    stays.entry(id).or_default().extend(theirs);
                }
            }
        }
        Ok(stays)
    }

    async fn forget(&self, room: RoomAt<'_>) -> Written<bool> {
        let url = self.room(room).step("participants");
        let some = url.clone().query("per_page", &FORGET_AT_ONCE.to_string());
        let listed: Told<Vec<WithId>> = match self.get(WHO_IS_LISTED, some).await {
            Ok(listed) => listed,
            Err(fault) if fault.kind == FaultKind::NotFound => return Written::Done(true),
            Err(fault) => return Written::Not(fault),
        };
        for person in listed.data.iter().take(FORGET_AT_ONCE) {
            let request = request(&self.access, Method::Delete, url.clone().step(&person.id));
            let change = (request, Resend::SameResult);
            let gone = self.client.write_for(FORGET, change, |_| Some(()));
            match gone_is_fine(gone.await) {
                Written::Done(()) => {}
                Written::Maybe(fault) => return Written::Maybe(fault),
                Written::Not(fault) => return Written::Not(fault),
            }
        }
        Written::Done(listed.data.is_empty())
    }
}

#[cfg(test)]
mod tests;
