//! Mindbody: what a studio has there, read page by page with the sign-in of someone on its staff.
//!
//! Written from what programs that already work with its interface (version 6) send and get. The
//! fields that no such program used are marked where they are read, in `said`. Not tried against
//! Mindbody itself yet: docs/design/13-open-points.md.

use async_trait::async_trait;
use jiff::civil::Date;
use openmind_core::import::ImportPart;
use openmind_core::import::columns::Field;
use openmind_core::import::fetch::{BookedClass, Days, Want};
use openmind_core::secret::Secret;
use openmind_ports::http::{HeaderText, Method, Request, Url};
use openmind_ports::old_system::{NotGenuine, OldAccount, OldDoor, OldNews, OldSystem, Page};
use openmind_ports::service::{FaultKind, Resend, Service, ServiceFault, Step, Written};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::client::{Outside, Profile, ServiceClient};

mod news;
mod said;
#[cfg(test)]
mod tests;

use said::{
    AppointmentList, ClassAnswer, ClassList, ClientList, Counted, KindList, Names, Paged, SaleList,
    ServiceList, StaffList, VisitList,
};

const API: &str = "https://api.mindbodyonline.com/public/v6";

const SIGN_IN: Step = Step("mindbody.sign_in");
const CLIENTS: Step = Step("mindbody.read_clients");
const CLASSES: Step = Step("mindbody.read_classes");
const CLASS_VISITS: Step = Step("mindbody.read_class_visits");
const APPOINTMENTS: Step = Step("mindbody.read_appointments");
const STAFF: Step = Step("mindbody.read_staff");
const KINDS: Step = Step("mindbody.read_session_types");
const SALES: Step = Step("mindbody.read_sales");
const SERVICES: Step = Step("mindbody.read_client_services");
const VISITS: Step = Step("mindbody.read_client_visits");

/// Mindbody gives up to 200.
const PAGE: u32 = 200;
/// Fewer, because the ids of the booked ones are kept until each was read.
const CLASSES_AT_ONCE: u32 = 50;
/// What moves up while we read is met again on the next page.
const PAGE_OVERLAP: u32 = 5;
/// Its own default is today alone.
const FIRST_DAY: &str = "2001-01-01";

#[derive(Clone, Debug)]
pub struct Mindbody(ServiceClient);

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Login<'a> {
    username: &'a str,
    password: &'a str,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Token {
    access_token: String,
}

fn fault(step: Step, kind: FaultKind) -> ServiceFault {
    ServiceFault {
        service: Service::Mindbody,
        step,
        kind,
        status: None,
        code: None,
        retry_after: None,
    }
}

fn url(path: [&str; 2]) -> Url {
    let [group, name] = path;
    Url::fixed(API).step(group).step(name)
}

fn opened(request: Request, app_key: &Secret, site: &str) -> Request {
    request
        .header("api-key", HeaderText::Secret(app_key.clone()))
        .header("siteid", HeaderText::Plain(site.to_owned()))
        .header("accept", HeaderText::Plain("application/json".to_owned()))
        .header("user-agent", HeaderText::Plain("Openmind".to_owned()))
}

/// Where the next page begins. An empty page that is not the last would never end.
fn next(step: Step, from: u32, page: Counted) -> Result<Option<u32>, ServiceFault> {
    let end = from.saturating_add(page.rows);
    if end >= page.total {
        return Ok(None);
    }
    let next = end.saturating_sub(PAGE_OVERLAP);
    if next <= from {
        return Err(fault(step, FaultKind::ChangedFormat));
    }
    Ok(Some(next))
}

fn paged(url: Url, from: u32, most: u32) -> Url {
    url.query("request.limit", &most.to_string())
        .query("request.offset", &from.to_string())
}

fn between(url: Url, days: Days) -> Url {
    url.query("request.startDate", &days.from.to_string())
        .query("request.endDate", &days.to.to_string())
}

/// From the first moment of the first day to the last of the last.
fn moments(url: Url, (first, last): (&str, &str), days: Days) -> Url {
    url.query(first, &format!("{}T00:00:00", days.from))
        .query(last, &format!("{}T23:59:59", days.to))
}

impl Mindbody {
    pub fn new(outside: Outside) -> Self {
        Self(ServiceClient::new(outside, Profile::of(Service::Mindbody)))
    }

    async fn get<T: DeserializeOwned>(
        &self,
        door: OldDoor<'_>,
        step: Step,
        url: Url,
    ) -> Result<T, ServiceFault> {
        let request = opened(Request::new(Method::Get, url), door.app_key, door.site);
        let access = HeaderText::Secret(door.access.clone());
        self.0
            .read(step, request.header("authorization", access))
            .await
    }

    /// One page of a list, and where the next one begins.
    async fn list<T: DeserializeOwned + Paged>(
        &self,
        door: OldDoor<'_>,
        (step, url): (Step, Url),
        (from, most): (u32, u32),
    ) -> Result<(T, Option<u32>), ServiceFault> {
        let list: T = self.get(door, step, paged(url, from, most)).await?;
        let next = next(step, from, list.counted())?;
        Ok((list, next))
    }

    async fn clients(&self, door: OldDoor<'_>, from: u32) -> Result<Page, ServiceFault> {
        let url = url(["client", "clients"]).query("request.includeInactive", "true");
        let read = self.list::<ClientList>(door, (CLIENTS, url), (from, PAGE));
        let (list, next) = read.await?;
        Ok(Page {
            rows: list.rows(),
            next,
            booked: Vec::new(),
        })
    }

    async fn classes(
        &self,
        door: OldDoor<'_>,
        (days, from, ids): (Days, u32, Option<&[String]>),
        today: Date,
    ) -> Result<Page, ServiceFault> {
        let names = ("request.startDateTime", "request.endDateTime");
        let base = url(["class", "classes"]);
        let base = match ids {
            Some(ids) => ids
                .iter()
                .fold(base, |url, id| url.query("request.classIds", id)),
            None => base,
        };
        let url = moments(base, names, days);
        let read = self.list::<ClassList>(door, (CLASSES, url), (from, CLASSES_AT_ONCE));
        let (list, next) = read.await?;
        if let Some(ids) = ids
            && !list.is_of(ids)
        {
            return Err(fault(CLASSES, FaultKind::ChangedFormat));
        }
        let booked = list.booked(today);
        let rows = list.rows();
        let is_read =
            |fault_of: Option<_>| fault_of.ok_or(fault(CLASSES, FaultKind::ChangedFormat));
        Ok(Page {
            rows,
            next,
            booked: is_read(booked)?,
        })
    }

    async fn bookings(
        &self,
        door: OldDoor<'_>,
        class: &BookedClass,
        today: Date,
    ) -> Result<Page, ServiceFault> {
        let url = url(["class", "classvisits"]).query("request.classID", &class.id);
        let answer: ClassAnswer = self.get(door, CLASS_VISITS, url).await?;
        let rows = answer.rows(class, today);
        Ok(Page {
            rows: rows.ok_or(fault(CLASS_VISITS, FaultKind::ChangedFormat))?,
            ..Page::default()
        })
    }

    /// Its staff and what they do there, by id. Private sessions name both by number only.
    async fn names(&self, door: OldDoor<'_>) -> Result<Names, ServiceFault> {
        let mut names = Names::default();
        let mut from = Some(0);
        while let Some(now) = from {
            let url = url(["staff", "staff"]);
            let page = (now, PAGE);
            let (list, next) = self.list::<StaffList>(door, (STAFF, url), page).await?;
            names.staff.extend(list.names());
            from = next;
        }
        let mut from = Some(0);
        while let Some(now) = from {
            let url = url(["site", "sessiontypes"]);
            let page = (now, PAGE);
            let (list, next) = self.list::<KindList>(door, (KINDS, url), page).await?;
            names.kinds.extend(list.names());
            from = next;
        }
        Ok(names)
    }

    async fn appointments(
        &self,
        door: OldDoor<'_>,
        (days, from): (Days, u32),
        today: Date,
    ) -> Result<Page, ServiceFault> {
        let url = between(url(["appointment", "staffappointments"]), days);
        let read = self.list::<AppointmentList>(door, (APPOINTMENTS, url), (from, PAGE));
        let (list, next) = read.await?;
        let names = if list.is_empty() {
            Names::default()
        } else {
            self.names(door).await?
        };
        let rows = list.rows(&names, today);
        Ok(Page {
            rows: rows.ok_or(fault(APPOINTMENTS, FaultKind::ChangedFormat))?,
            next,
            booked: Vec::new(),
        })
    }

    async fn sales(
        &self,
        door: OldDoor<'_>,
        (days, from): (Days, u32),
    ) -> Result<Page, ServiceFault> {
        // This group takes its names without `request.`.
        let names = ("StartSaleDateTime", "EndSaleDateTime");
        let url = moments(url(["sale", "sales"]), names, days)
            .query("Limit", &PAGE.to_string())
            .query("Offset", &from.to_string());
        let list: SaleList = self.get(door, SALES, url).await?;
        let next = next(SALES, from, list.counted())?;
        Ok(Page {
            rows: list.rows(),
            next,
            booked: Vec::new(),
        })
    }

    async fn passes(
        &self,
        door: OldDoor<'_>,
        (person, from): (&str, u32),
        today: Date,
    ) -> Result<Page, ServiceFault> {
        // The days are those on which they were bought.
        let url = url(["client", "clientservices"])
            .query("request.clientId", person)
            .query("request.startDate", FIRST_DAY)
            .query("request.endDate", &today.to_string());
        let read = self.list::<ServiceList>(door, (SERVICES, url), (from, PAGE));
        let (list, next) = read.await?;
        let rows = list.rows(person, today);
        Ok(Page {
            rows: rows.ok_or(fault(SERVICES, FaultKind::ChangedFormat))?,
            next,
            booked: Vec::new(),
        })
    }

    async fn visits(
        &self,
        door: OldDoor<'_>,
        (person, days, from): (&str, Days, u32),
    ) -> Result<Page, ServiceFault> {
        let url = url(["client", "clientvisits"]).query("request.clientId", person);
        let read = self.list::<VisitList>(door, (VISITS, between(url, days)), (from, PAGE));
        let (list, next) = read.await?;
        let rows = list.rows(person);
        Ok(Page {
            rows: rows.ok_or(fault(VISITS, FaultKind::ChangedFormat))?,
            next,
            booked: Vec::new(),
        })
    }
}

#[async_trait(?Send)]
impl OldSystem for Mindbody {
    fn tells(&self, part: ImportPart) -> &'static [Field] {
        said::fields(part)
    }

    async fn sign_in(&self, account: &OldAccount) -> Result<Secret, ServiceFault> {
        let login = Login {
            username: &account.user,
            password: account.password.reveal(),
        };
        let request = Request::new(Method::Post, url(["usertoken", "issue"]));
        let request = opened(request, &account.app_key, &account.site)
            .json(&login)
            .map_err(|_| fault(SIGN_IN, FaultKind::Refused))?;
        // A wrong password that is sent again and again would lock the person out.
        match self.0.write::<Token>(SIGN_IN, request, Resend::Never).await {
            Written::Done(token) if !token.access_token.is_empty() => {
                Ok(Secret::new(token.access_token))
            }
            Written::Done(_) => Err(fault(SIGN_IN, FaultKind::ChangedFormat)),
            Written::Maybe(fault) | Written::Not(fault) if fault.status == Some(400) => {
                let kind = FaultKind::SignIn;
                Err(ServiceFault { kind, ..fault })
            }
            Written::Maybe(fault) | Written::Not(fault) => Err(fault),
        }
    }

    async fn ask(&self, door: OldDoor<'_>, want: &Want, today: Date) -> Result<Page, ServiceFault> {
        match want {
            Want::People { from } => self.clients(door, *from).await,
            Want::Sessions { days, from } => self.classes(door, (*days, *from, None), today).await,
            Want::Classes { ids, days, from } => {
                self.classes(door, (*days, *from, Some(ids.as_slice())), today)
                    .await
            }
            Want::Bookings(class) => self.bookings(door, class, today).await,
            Want::Appointments { days, from } => {
                self.appointments(door, (*days, *from), today).await
            }
            Want::Sales { days, from } => self.sales(door, (*days, *from)).await,
            Want::Passes { person, from } => self.passes(door, (person, *from), today).await,
            Want::Visits { person, days, from } => self.visits(door, (person, *days, *from)).await,
        }
    }

    fn signature_header(&self) -> &'static str {
        news::SIGNATURE_HEADER
    }

    fn read_news(&self, key: &Secret, signature: &str, body: &[u8]) -> Result<OldNews, NotGenuine> {
        news::read_news(key, signature, body)
    }
}
