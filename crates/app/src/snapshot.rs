//! What a website needs when it is built, so that its pages are whole without any script.

use std::collections::BTreeMap;

use jiff::ToSpan;
use openmind_contract::courses::{ListCourses, PublicCourse};
use openmind_contract::places::{Address, StudioInfo};
use openmind_contract::schedule::{GetSchedule, PublicSession};
use openmind_contract::services::{ServiceCopy, ServiceInfo};
use openmind_contract::site_facts::SiteFacts;
use openmind_contract::snapshot::{GetSnapshot, Snapshot, StudioSchedule};
use openmind_core::access::{ApiScope, Need};
use openmind_core::id::{Id, Service};
use openmind_core::locale::Locale;
use openmind_core::service::Delivery;
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use serde_json::{Map, Value, json};

use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::form::Form;
use crate::site_facts::GetSiteFacts;

/// With today.
const DAYS: i64 = 60;

impl Query for GetSnapshot {
    type Answer = Snapshot;
    const FACTS: Facts = Facts {
        name: "get_snapshot",
        path: "/api/v1/public/snapshot",
        title: "Everything for a build",
        description: "The facts for a website with the classes and courses of the next 60 days of every studio, in one answer, and ready schema.org data for search engines. For whatever builds the pages of a website. Everything in it is public.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self { language: None }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Snapshot, Stop> {
        let mut form = Form::default();
        let wanted = self.language.as_deref();
        let wanted = wanted.map(|language| form.read::<Locale>("language", language));
        form.finish()?;
        let wanted = wanted.transpose()?;
        let facts = GetSiteFacts {}.run(repos, ask)?;
        let mut schedules = Vec::new();
        let mut schema_org = BTreeMap::new();
        let words = Words {
            facts: &facts,
            languages: languages(wanted.as_ref(), &facts),
        };
        for studio in &facts.studios.items {
            let zone = zone(studio)?;
            let schedule = schedule(studio, &zone, repos, ask)?;
            let of = Teller {
                words: &words,
                studio,
                zone: &zone,
            };
            of.tell(&schedule, &mut schema_org);
            schedules.push(schedule);
        }
        Ok(Snapshot {
            schedules,
            schema_org,
            facts,
        })
    }
}

/// The best one first.
fn languages<'a>(wanted: Option<&'a Locale>, facts: &'a SiteFacts) -> Vec<&'a str> {
    let own = facts.company.languages.iter().map(String::as_str);
    wanted.map(Locale::as_str).into_iter().chain(own).collect()
}

fn zone(studio: &StudioInfo) -> Result<Zone, DbFault> {
    let column = "time_zone";
    studio
        .time_zone
        .parse()
        .map_err(|_| DbFault::Corrupt { column })
}

fn schedule(
    studio: &StudioInfo,
    zone: &Zone,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<StudioSchedule, Stop> {
    let from = zone.day(ask.now);
    let to = from.saturating_add(DAYS.saturating_sub(1).days());
    let asked = GetSchedule {
        studio_id: studio.studio_id.clone(),
        from: from.to_string().into(),
        to: to.to_string().into(),
        service_id: None,
        instructor_id: None,
    };
    let courses = ListCourses {
        studio_id: studio.studio_id.clone(),
    };
    Ok(StudioSchedule {
        studio_id: studio.studio_id.clone(),
        from,
        to,
        sessions: asked.run(repos, ask)?.items,
        courses: courses.run(repos, ask)?.items,
    })
}

struct Words<'a> {
    facts: &'a SiteFacts,
    /// The best one first.
    languages: Vec<&'a str>,
}

impl Words<'_> {
    fn of(&self, id: &Id<Service>) -> Option<(&ServiceInfo, &ServiceCopy)> {
        let mut services = self.facts.services.items.iter();
        let service = services.find(|service| service.service_id == *id)?;
        let mut languages = self.languages.iter();
        let copy = languages.find_map(|language| service.copy.get(*language));
        Some((service, copy?))
    }

    fn organizer(&self) -> Value {
        json!({ "@type": "Organization", "name": self.facts.company.name })
    }
}

/// Says in the words of schema.org what a studio holds.
struct Teller<'a> {
    words: &'a Words<'a>,
    studio: &'a StudioInfo,
    zone: &'a Zone,
}

impl Teller<'_> {
    fn tell(&self, schedule: &StudioSchedule, into: &mut BTreeMap<String, Value>) {
        into.insert(self.studio.studio_id.to_string(), self.business());
        for session in &schedule.sessions {
            if let Some(event) = self.event(session) {
                into.insert(session.session_id.to_string(), event);
            }
        }
        for course in &schedule.courses {
            if let Some(told) = self.course(course) {
                into.insert(course.course_run_id.to_string(), told);
            }
        }
    }

    fn business(&self) -> Value {
        self.place("LocalBusiness", true)
    }

    /// With an address only if there is no doubt which one it is.
    fn place(&self, kind: &str, is_whole: bool) -> Value {
        let mut place = Map::new();
        if is_whole {
            place.insert("@context".to_owned(), "https://schema.org".into());
        }
        place.insert("@type".to_owned(), kind.into());
        place.insert("name".to_owned(), self.studio.name.as_str().into());
        if let [only] = self.studio.locations.as_slice() {
            place.insert("address".to_owned(), address(&only.address));
        }
        Value::Object(place)
    }

    /// Who joins online does it on our pages.
    fn location(&self, delivery: Delivery) -> (&'static str, Value) {
        let room = self.place("Place", false);
        let online = json!({ "@type": "VirtualLocation", "url": self.words.facts.address });
        match delivery {
            Delivery::InPerson => ("https://schema.org/OfflineEventAttendanceMode", room),
            Delivery::OnlineOneToOne | Delivery::OnlineGroup => {
                ("https://schema.org/OnlineEventAttendanceMode", online)
            }
            Delivery::Hybrid => (
                "https://schema.org/MixedEventAttendanceMode",
                json!([room, online]),
            ),
        }
    }

    fn event(&self, session: &PublicSession) -> Option<Value> {
        let (service, copy) = self.words.of(&session.service_id)?;
        let (mode, location) = self.location(service.delivery);
        let status = if session.cancelled {
            "https://schema.org/EventCancelled"
        } else {
            "https://schema.org/EventScheduled"
        };
        Some(json!({
            "@context": "https://schema.org",
            "@type": "Event",
            "name": copy.name,
            "description": copy.summary,
            "startDate": self.zone.stamp(session.when.starts_at),
            "endDate": self.zone.stamp(session.when.ends_at),
            "eventStatus": status,
            "eventAttendanceMode": mode,
            "location": location,
            "organizer": self.words.organizer(),
        }))
    }

    fn course(&self, course: &PublicCourse) -> Option<Value> {
        let (service, copy) = self.words.of(&course.service_id)?;
        let (_, location) = self.location(service.delivery);
        let mut held = course.sessions.iter().filter(|one| !one.cancelled);
        let first = held.next()?;
        let last = held.next_back().unwrap_or(first);
        Some(json!({
            "@context": "https://schema.org",
            "@type": "Course",
            "name": copy.name,
            "description": copy.summary,
            "provider": self.words.organizer(),
            "hasCourseInstance": {
                "@type": "CourseInstance",
                "startDate": self.zone.stamp(first.when.starts_at),
                "endDate": self.zone.stamp(last.when.ends_at),
                "location": location,
            },
        }))
    }
}

fn address(address: &Address) -> Value {
    json!({
        "@type": "PostalAddress",
        "streetAddress": address.street().join(", "),
        "addressLocality": address.city,
        "addressRegion": address.region,
        "postalCode": address.postal_code,
        "addressCountry": address.country,
    })
}
