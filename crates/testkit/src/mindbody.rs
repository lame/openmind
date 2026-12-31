//! A made-up Mindbody with one studio in it. It has the questions, the names and the pages that
//! programs which work with the real one use. It has not been compared with Mindbody itself.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use async_trait::async_trait;
use openmind_core::secret::Secret;
use openmind_core::signed::sign_text_in_base64;
use openmind_ports::http::{Http, Limits, Method, NoAnswer, Request};
use serde_json::{Map, Value, json};

use crate::ambient::SetClock;
use crate::http::{Reply, answer};
use crate::stripe::Fields;

pub const APP_KEY: &str = "0123456789abcdef";
pub const SITE: &str = "-99";
pub const USER: &str = "reader@example.com";
pub const PASSWORD: &str = "a-long-password";
pub const NEWS_KEY: &str = "made-up-news-signing-key";

/// One signed notice, as the old system sends it, with the signature header value and the body.
pub fn notice(message: &str, event: &str, at: &str, data: Value) -> (String, Vec<u8>) {
    let mut body = Map::new();
    body.insert("messageId".to_owned(), Value::String(message.to_owned()));
    body.insert("eventId".to_owned(), Value::String(event.to_owned()));
    body.insert(
        "eventInstanceOriginationDateTime".to_owned(),
        Value::String(at.to_owned()),
    );
    body.insert("eventData".to_owned(), data);
    let bytes = serde_json::to_vec(&Value::Object(body)).unwrap_or_default();
    let key = Secret::new(NEWS_KEY.to_owned());
    let signature = sign_text_in_base64(&key, &bytes).unwrap_or_default();
    (format!("sha256={signature}"), bytes)
}
const API: &str = "https://api.mindbodyonline.com/public/v6/";
/// More would be a page that the real one does not give.
const MOST: usize = 200;

type Refusal = (u16, Value);
type Outcome = Result<Value, Refusal>;

/// What the studio has there. Tests write into it as staff would.
#[derive(Clone, Debug, Default)]
pub struct Studio {
    pub clients: Vec<Value>,
    pub classes: Vec<Value>,
    /// Each with its `ClassId`, or without one for a visit of long ago.
    pub visits: Vec<Value>,
    pub appointments: Vec<Value>,
    pub services: Vec<Value>,
    pub sales: Vec<Value>,
    pub staff: Vec<Value>,
    pub kinds: Vec<Value>,
}

#[derive(Debug)]
pub struct FakeMindbody {
    clock: Rc<SetClock>,
    pub studio: RefCell<Studio>,
    password: RefCell<String>,
    /// How many times someone signed in. Only the last token works.
    signed_in: Cell<u32>,
    is_closed: Cell<bool>,
    is_down: Cell<bool>,
    /// This list answers in another shape.
    broken: RefCell<Option<&'static str>>,
    asked: RefCell<Vec<String>>,
}

fn refusal(status: u16, code: &str) -> Refusal {
    let error = json!({ "Error": { "Message": "Said in words", "Code": code } });
    (status, error)
}

fn text(value: &Value, name: &str) -> String {
    match value.get(name) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

/// Compares only the day, as the real one does for its lists of a client.
fn is_between(value: &Value, name: &str, days: (&str, &str)) -> bool {
    let at = text(value, name);
    let day = |text: &str| text.get(..10).unwrap_or_default().to_owned();
    (day(days.0)..=day(days.1)).contains(&day(&at))
}

/// One list, and the names that its questions may have.
struct List {
    name: &'static str,
    rows: Vec<Value>,
    /// How the size of a page and its start are called.
    page: (&'static str, &'static str),
    known: &'static [&'static str],
}

const TIMES: &[&str] = &["request.startDateTime", "request.endDateTime"];
const OF_CLASSES: &[&str] = &[
    "request.startDateTime",
    "request.endDateTime",
    "request.classIds",
];
const DAYS: &[&str] = &["request.startDate", "request.endDate"];
const OF_CLIENT: &[&str] = &["request.startDate", "request.endDate", "request.clientId"];
const OF_SALES: &[&str] = &["StartSaleDateTime", "EndSaleDateTime"];
const WITH_PREFIX: (&str, &str) = ("request.limit", "request.offset");

/// Only the classes that were asked for, when any were named.
fn by_ids(rows: Vec<Value>, ids: &[String]) -> Vec<Value> {
    if ids.is_empty() {
        return rows;
    }
    let is_asked = |row: &Value| ids.iter().any(|id| *id == text(row, "Id"));
    rows.into_iter().filter(is_asked).collect()
}

impl FakeMindbody {
    pub fn new(clock: Rc<SetClock>) -> Self {
        Self {
            clock,
            studio: RefCell::default(),
            password: RefCell::new(PASSWORD.to_owned()),
            signed_in: Cell::default(),
            is_closed: Cell::default(),
            is_down: Cell::default(),
            broken: RefCell::default(),
            asked: RefCell::default(),
        }
    }

    /// The token that is out there ends.
    pub fn closes(&self) {
        self.is_closed.set(true);
    }

    pub fn changes_password(&self) {
        "another".clone_into(&mut self.password.borrow_mut());
        self.closes();
    }

    pub fn is_down(&self, is_down: bool) {
        self.is_down.set(is_down);
    }

    pub fn breaks(&self, list: Option<&'static str>) {
        *self.broken.borrow_mut() = list;
    }

    pub fn signed_in(&self) -> u32 {
        self.signed_in.get()
    }

    /// The questions since the last time, without what each asked for.
    pub fn asked(&self) -> Vec<String> {
        self.asked.take()
    }

    fn token(&self) -> String {
        format!("token-{}", self.signed_in.get())
    }

    fn issue(&self, request: &Request) -> Outcome {
        let sent = request.body.as_ref().map_or(&b""[..], |body| &body.bytes);
        let sent: Value = serde_json::from_slice(sent).unwrap_or_default();
        let is_right =
            text(&sent, "Username") == USER && text(&sent, "Password") == *self.password.borrow();
        if !is_right {
            return Err(refusal(401, "DeniedAccess"));
        }
        self.signed_in.set(self.signed_in.get().saturating_add(1));
        self.is_closed.set(false);
        Ok(json!({ "TokenType": "Bearer", "AccessToken": self.token() }))
    }

    fn list(&self, path: &str, query: &Fields) -> Option<List> {
        let studio = self.studio.borrow();
        let mut page = WITH_PREFIX;
        let has = |name: &str| query.get(name).unwrap_or_default();
        let of_client = |rows: &[Value], name| {
            let rows = rows.iter();
            let rows = rows.filter(|row| text(row, name) == has("request.clientId"));
            rows.cloned().collect::<Vec<_>>()
        };
        // What lies between the two days that are asked for.
        let within = |rows: &[Value], name, ends: &[&str]| {
            let mut ends = ends.iter().map(|name| has(name));
            let (from, to) = (
                ends.next().unwrap_or_default(),
                ends.next().unwrap_or_default(),
            );
            let rows = rows.iter();
            let rows = rows.filter(|row| is_between(row, name, (&from, &to)));
            rows.cloned().collect::<Vec<_>>()
        };
        let (name, rows, known): (_, Vec<Value>, &[&str]) = match path {
            "client/clients" => (
                "Clients",
                studio.clients.clone(),
                &["request.includeInactive"],
            ),
            "class/classes" => {
                let rows = within(&studio.classes, "StartDateTime", TIMES);
                let ids = query.all("request.classIds");
                let rows = by_ids(rows, &ids);
                ("Classes", rows, OF_CLASSES)
            }
            "appointment/staffappointments" => {
                let rows = within(&studio.appointments, "StartDateTime", DAYS);
                ("Appointments", rows, DAYS)
            }
            "client/clientservices" => {
                let rows = of_client(&studio.services, "ClientID");
                let rows = within(&rows, "PaymentDate", DAYS);
                ("ClientServices", rows, OF_CLIENT)
            }
            "client/clientvisits" => {
                let rows = of_client(&studio.visits, "ClientId");
                let rows = within(&rows, "StartDateTime", DAYS);
                ("Visits", rows, OF_CLIENT)
            }
            "sale/sales" => {
                page = ("Limit", "Offset");
                let rows = within(&studio.sales, "SaleDateTime", OF_SALES);
                ("Sales", rows, OF_SALES)
            }
            "staff/staff" => ("StaffMembers", studio.staff.clone(), &[]),
            "site/sessiontypes" => ("SessionTypes", studio.kinds.clone(), &[]),
            _ => return None,
        };
        Some(List {
            name,
            rows,
            page,
            known,
        })
    }

    fn page(&self, path: &str, query: &str) -> Outcome {
        let query = Fields::read(query).unwrap_or_default();
        let has = |name: &str| query.get(name).unwrap_or_default();
        if path == "class/classvisits" {
            return Ok(self.visits_of(&has("request.classID")));
        }
        let list = self.list(path, &query);
        let list = list.ok_or_else(|| refusal(404, "NotFound"))?;
        // The real one passes over a name that it does not know, and then answers something else.
        let is_known =
            |name: &str| name == list.page.0 || name == list.page.1 || list.known.contains(&name);
        assert!(
            query.names().all(is_known),
            "a question is not understood: {path}"
        );
        if *self.broken.borrow() == Some(list.name) {
            return Ok(json!({ "Rows": list.rows }));
        }
        let most: usize = has(list.page.0).parse().unwrap_or(100);
        let from: usize = has(list.page.1).parse().unwrap_or(0);
        let total = list.rows.len();
        let rows: Vec<_> = list
            .rows
            .into_iter()
            .skip(from)
            .take(most.min(MOST))
            .collect();
        let pages = json!({
            "RequestedLimit": most, "RequestedOffset": from,
            "PageSize": rows.len(), "TotalResults": total,
        });
        Ok(json!({ "PaginationResponse": pages, list.name: rows }))
    }

    fn visits_of(&self, class: &str) -> Value {
        let studio = self.studio.borrow();
        let visits = studio.visits.iter();
        let visits: Vec<_> = visits.filter(|row| text(row, "ClassId") == class).collect();
        let id: i64 = class.parse().unwrap_or_default();
        json!({ "Class": { "Id": id, "Visits": visits } })
    }

    fn outcome(&self, request: &Request, path: &str) -> Outcome {
        let header = |wanted: &str| {
            let mut headers = request.headers.iter();
            let found = headers.find(|(name, _)| *name == wanted);
            found.map(|(_, text)| text.reveal().to_owned())
        };
        if header("api-key").as_deref() != Some(APP_KEY)
            || header("siteid").as_deref() != Some(SITE)
        {
            return Err(refusal(403, "DeniedAccess"));
        }
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        self.asked.borrow_mut().push(path.to_owned());
        if path == "usertoken/issue" {
            assert_eq!(request.method, Method::Post);
            return self.issue(request);
        }
        assert_eq!(request.method, Method::Get, "nothing is ever changed there");
        if self.is_closed.get() || header("authorization") != Some(self.token()) {
            return Err(refusal(401, "InvalidToken"));
        }
        self.page(path, query)
    }
}

#[async_trait(?Send)]
impl Http for FakeMindbody {
    async fn send(&self, request: &Request, limits: Limits) -> Reply {
        if self.is_down.get() {
            self.clock.pass(limits.deadline);
            return Err(NoAnswer::TimedOut);
        }
        let path = request.url.as_str().strip_prefix(API);
        let Some(path) = path else {
            return Err(NoAnswer::ConnectionLost);
        };
        match self.outcome(request, path) {
            Ok(body) => answer(200, &body.to_string()),
            Err((status, body)) => answer(status, &body.to_string()),
        }
    }
}
