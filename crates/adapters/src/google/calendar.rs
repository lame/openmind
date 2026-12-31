//! Google Calendar, only with calendars that we made.

use std::collections::BTreeMap;

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_core::day_blocks::Span;
use openmind_core::secret::Secret;
use openmind_ports::http::{Method, Url};
use openmind_ports::linked::{Calendar, CalendarEvent, EventThere, OurCalendar, OwnTimes, Put};
use openmind_ports::service::{FaultKind, Resend, Service, ServiceFault, Step, Written};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use super::{api_kind, changed, profile, reason, request};
use crate::client::{Outside, Profile, ServiceClient};

const CALENDARS: &str = "https://www.googleapis.com/calendar/v3/calendars";

const BUSY_TIMES: &str = "https://www.googleapis.com/calendar/v3/freeBusy";
/// The one that the account began with.
const MAIN: &str = "primary";
/// The most that Google gives on one page. It can also give fewer, with more to come.
const PAGE: &str = "2500";
const PAGES: usize = 5;

const BUSY: Step = Step("google_calendar.busy");
const LIST: Step = Step("google_calendar.list_events");
const MAKE: Step = Step("google_calendar.make");
const ADD: Step = Step("google_calendar.add_event");
const REPLACE: Step = Step("google_calendar.replace_event");
const REMOVE: Step = Step("google_calendar.remove_event");

#[derive(Clone, Debug)]
pub struct GoogleCalendar(ServiceClient);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NewCalendar<'a> {
    summary: &'a str,
    time_zone: &'a str,
}

#[derive(Deserialize)]
struct Made {
    id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Event<'a> {
    id: &'a str,
    summary: &'a str,
    location: &'a str,
    start: Moment<'a>,
    end: Moment<'a>,
    /// Brings back one that a person deleted there.
    status: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Moment<'a> {
    date_time: Timestamp,
    time_zone: &'a str,
}

fn events(calendar: OurCalendar<'_>) -> Url {
    Url::fixed(CALENDARS).step(calendar.id).step("events")
}

impl GoogleCalendar {
    pub fn new(outside: Outside) -> Self {
        let profile = Profile {
            read_kind: api_kind,
            read_code: reason,
            ..profile(Service::GoogleCalendar)
        };
        Self(ServiceClient::new(outside, profile))
    }

    async fn send(
        &self,
        step: Step,
        (method, url): (Method, Url),
        access: &Secret,
        event: &Event<'_>,
    ) -> Written<IgnoredAny> {
        match request(method, url, access).json(event) {
            Ok(request) => self.0.write(step, request, Resend::SameResult).await,
            Err(_) => Written::Not(changed(Service::GoogleCalendar, step)),
        }
    }
}

/// That the calendar is gone is an answer too.
fn put(written: Written<IgnoredAny>) -> Written<Put> {
    match written {
        Written::Done(_) => Written::Done(Put::Done),
        Written::Maybe(fault) | Written::Not(fault) if fault.kind == FaultKind::NotFound => {
            Written::Done(Put::PlaceGone)
        }
        Written::Maybe(fault) => Written::Maybe(fault),
        Written::Not(fault) => Written::Not(fault),
    }
}

fn is_there_already(fault: &ServiceFault) -> bool {
    fault.status == Some(409)
}

#[async_trait(?Send)]
impl Calendar for GoogleCalendar {
    async fn make(&self, access: &Secret, name: &str, time_zone: &str) -> Written<String> {
        let new = NewCalendar {
            summary: name,
            time_zone,
        };
        let request = request(Method::Post, Url::fixed(CALENDARS), access).json(&new);
        let Ok(request) = request else {
            return Written::Not(changed(Service::GoogleCalendar, MAKE));
        };
        match self.0.write::<Made>(MAKE, request, Resend::Never).await {
            Written::Done(made) => Written::Done(made.id),
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }

    async fn put(&self, calendar: OurCalendar<'_>, event: &CalendarEvent) -> Written<Put> {
        let time_zone = event.time_zone.as_str();
        let moment = |date_time| Moment {
            date_time,
            time_zone,
        };
        let sent = Event {
            id: &event.id,
            summary: &event.title,
            location: &event.place,
            start: moment(event.starts_at),
            end: moment(event.ends_at),
            status: "confirmed",
        };
        let to = (Method::Post, events(calendar));
        match self.send(ADD, to, calendar.access, &sent).await {
            Written::Maybe(fault) | Written::Not(fault) if is_there_already(&fault) => {
                let to = (Method::Put, events(calendar).step(&event.id));
                put(self.send(REPLACE, to, calendar.access, &sent).await)
            }
            written @ (Written::Done(_) | Written::Maybe(_) | Written::Not(_)) => put(written),
        }
    }

    async fn remove(&self, calendar: OurCalendar<'_>, event: &str) -> Written<()> {
        let url = events(calendar).step(event);
        let request = request(Method::Delete, url, calendar.access);
        let written = self
            .0
            .write::<IgnoredAny>(REMOVE, request, Resend::SameResult)
            .await;
        match put(written) {
            Written::Done(Put::Done | Put::PlaceGone) => Written::Done(()),
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct During {
    time_min: Timestamp,
    time_max: Timestamp,
    items: [Which; 1],
}

#[derive(Serialize)]
struct Which {
    id: &'static str,
}

#[derive(Deserialize)]
struct Calendars {
    calendars: BTreeMap<String, Busy>,
}

#[derive(Deserialize)]
struct Busy {
    #[serde(default)]
    busy: Vec<Taken>,
    /// Why it could not be read.
    #[serde(default)]
    errors: Vec<IgnoredAny>,
}

#[derive(Deserialize)]
struct Taken {
    start: Timestamp,
    end: Timestamp,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Events {
    #[serde(default)]
    items: Vec<Listed>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct Listed {
    id: String,
    start: Option<Edge>,
    end: Option<Edge>,
}

/// It has only a day where something takes whole days.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Edge {
    date_time: Option<Timestamp>,
}

fn there(listed: Listed) -> Option<EventThere> {
    Some(EventThere {
        id: listed.id,
        span: Span {
            starts_at: listed.start?.date_time?,
            ends_at: listed.end?.date_time?,
        },
    })
}

#[async_trait(?Send)]
impl OwnTimes for GoogleCalendar {
    async fn busy(&self, access: &Secret, during: Span) -> Result<Vec<Span>, ServiceFault> {
        let question = During {
            time_min: during.starts_at,
            time_max: during.ends_at,
            items: [Which { id: MAIN }],
        };
        let changed = || changed(Service::GoogleCalendar, BUSY);
        let asked = request(Method::Post, Url::fixed(BUSY_TIMES), access).json(&question);
        let asked = asked.map_err(|_| changed())?;
        let found: Calendars = self.0.read(BUSY, asked).await?;
        // Without an answer everything would seem free.
        let found = found.calendars.into_values().next().ok_or_else(changed)?;
        if !found.errors.is_empty() {
            return Err(changed());
        }
        let spans = found.busy.into_iter().map(|taken| Span {
            starts_at: taken.start,
            ends_at: taken.end,
        });
        Ok(spans.collect())
    }

    async fn events(
        &self,
        calendar: OurCalendar<'_>,
        during: Span,
    ) -> Result<Option<Vec<EventThere>>, ServiceFault> {
        let url = events(calendar)
            .query("timeMin", &during.starts_at.to_string())
            .query("timeMax", &during.ends_at.to_string())
            .query("singleEvents", "true")
            .query("maxResults", PAGE);
        let mut all = Vec::new();
        let mut page = url.clone();
        for _ in 0..PAGES {
            let asked = request(Method::Get, page, calendar.access);
            let found = match self.0.read::<Events>(LIST, asked).await {
                Ok(found) => found,
                Err(fault) if fault.kind == FaultKind::NotFound => return Ok(None),
                Err(fault) => return Err(fault),
            };
            all.extend(found.items.into_iter().filter_map(there));
            let Some(next) = found.next_page_token else {
                return Ok(Some(all));
            };
            page = url.clone().query("pageToken", &next);
        }
        // Whoever reads a part of it would think that the rest was removed.
        Err(changed(Service::GoogleCalendar, LIST))
    }
}
