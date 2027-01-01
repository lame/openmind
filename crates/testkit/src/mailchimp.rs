//! A made-up Mailchimp that keeps accounts, keys and lists of people in memory.
//!
//! It does what the descriptions in Mailchimp's own library say. It has not been compared with
//! Mailchimp itself.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

use async_trait::async_trait;
use jiff::Timestamp;
use md5::{Digest, Md5};
use openmind_core::keys::hex;
use openmind_ports::ambient::Clock;
use openmind_ports::http::{Http, Limits, Method, NoAnswer, Request};
use serde_json::{Value, json};

use crate::ambient::SetClock;
use crate::http::{Reply, answer};
use crate::stripe::{Fields, Mishap};

pub const APP_ID: &str = "100200300400";
pub const APP_SECRET: &str = "mailchimp-example";
const LOGIN: &str = "https://login.mailchimp.com/oauth2/";
const API: &str = "https://us19.api.mailchimp.com/3.0";
const LIST: &str = "a1b2c3";

type Refusal = (u16, Value);
type Outcome = Result<Value, Refusal>;

/// Someone on the list of an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub address: String,
    /// `subscribed`, `unsubscribed` or `archived`.
    pub status: String,
    pub name: (String, String),
    pub language: String,
    opted_in: Timestamp,
    changed: Timestamp,
    left: Option<Timestamp>,
    /// They left with their own hands, so nobody else can bring them back.
    by_themselves: bool,
}

#[derive(Debug)]
pub struct FakeMailchimp {
    clock: Rc<SetClock>,
    mishaps: RefCell<VecDeque<Mishap>>,
    codes: RefCell<BTreeMap<String, String>>,
    /// The account that each key opens.
    keys: RefCell<BTreeMap<String, String>>,
    /// By account and address.
    people: RefCell<BTreeMap<(String, String), Listed>>,
    without_list: RefCell<BTreeSet<String>>,
    /// Nobody can take these out by the interface.
    fixed: RefCell<BTreeSet<String>>,
    is_down: Cell<bool>,
    made: Cell<u32>,
    asked: Cell<u32>,
}

fn refusal(status: u16, title: &str) -> Refusal {
    let body = json!({ "type": "about:blank", "title": title, "status": status, "detail": "Said in words" });
    (status, body)
}

fn word<'a>(value: &'a Value, at: &str) -> &'a str {
    value
        .pointer(at)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn md5(address: &str) -> String {
    let digest: [u8; 16] = Md5::digest(address.to_lowercase()).into();
    hex(&digest)
}

fn shown(one: &Listed) -> Value {
    json!({
        "email_address": one.address,
        "status": one.status,
        "last_changed": one.changed.to_string(),
        "timestamp_opt": one.opted_in.to_string(),
    })
}

impl FakeMailchimp {
    pub fn new(clock: Rc<SetClock>, mishaps: impl IntoIterator<Item = Mishap>) -> Self {
        Self {
            clock,
            mishaps: RefCell::new(mishaps.into_iter().collect()),
            codes: RefCell::default(),
            keys: RefCell::default(),
            people: RefCell::default(),
            without_list: RefCell::default(),
            fixed: RefCell::default(),
            is_down: Cell::default(),
            made: Cell::default(),
            asked: Cell::default(),
        }
    }

    fn number(&self) -> u32 {
        self.made.set(self.made.get().saturating_add(1));
        self.made.get()
    }

    /// Someone signs in as this account and says yes. Answers the code that they bring back.
    ///
    /// # Panics
    ///
    /// If the address asks for a visit that Mailchimp would not begin.
    pub fn says_yes(&self, address: &str, account: &str) -> String {
        let query = address.strip_prefix("https://login.mailchimp.com/oauth2/authorize?");
        let query = query.and_then(Fields::read).unwrap_or_default();
        assert_eq!(query.get("client_id").as_deref(), Some(APP_ID));
        assert_eq!(query.get("response_type").as_deref(), Some("code"));
        let code = format!("code-{}", self.number());
        let mut codes = self.codes.borrow_mut();
        codes.insert(code.clone(), account.to_owned());
        code
    }

    /// A key that a person makes on Mailchimp's own page.
    pub fn makes_key(&self, account: &str) -> String {
        let key = format!("{:032x}-us19", self.number());
        let mut keys = self.keys.borrow_mut();
        keys.insert(key.clone(), account.to_owned());
        key
    }

    pub fn meets(&self, mishaps: &[Mishap]) {
        self.mishaps.borrow_mut().extend(mishaps.iter().copied());
    }

    pub fn is_down(&self, is_down: bool) {
        self.is_down.set(is_down);
    }

    /// The person ends all keys, on Mailchimp's own page.
    pub fn takes_back(&self) {
        self.keys.borrow_mut().clear();
    }

    pub fn deletes_list(&self, account: &str) {
        self.without_list.borrow_mut().insert(account.to_owned());
        self.people.borrow_mut().retain(|(of, _), _| of != account);
    }

    /// It refuses to take this one out.
    pub fn keeps(&self, address: &str) {
        self.fixed.borrow_mut().insert(address.to_owned());
    }

    /// The studio puts someone away, on Mailchimp's own page.
    pub fn puts_away(&self, account: &str, address: &str) {
        let key = (account.to_owned(), address.to_owned());
        if let Some(one) = self.people.borrow_mut().get_mut(&key) {
            "archived".clone_into(&mut one.status);
        }
    }

    /// How many requests came.
    pub fn asked(&self) -> u32 {
        self.asked.get()
    }

    /// Someone comes to the list by a form of the studio at Mailchimp.
    pub fn joins(&self, account: &str, address: &str) {
        let now = self.clock.now();
        let one = Listed {
            address: address.to_owned(),
            status: "subscribed".to_owned(),
            name: Default::default(),
            language: String::new(),
            opted_in: now,
            changed: now,
            left: None,
            by_themselves: false,
        };
        let mut people = self.people.borrow_mut();
        people.insert((account.to_owned(), address.to_lowercase()), one);
    }

    /// Someone presses "unsubscribe" in an email of the studio.
    pub fn leaves(&self, account: &str, address: &str) {
        let key = (account.to_owned(), address.to_owned());
        if let Some(one) = self.people.borrow_mut().get_mut(&key) {
            "unsubscribed".clone_into(&mut one.status);
            one.changed = self.clock.now();
            one.left = Some(self.clock.now());
            one.by_themselves = true;
        }
    }

    /// All on the list of an account, by address.
    pub fn list(&self, account: &str) -> Vec<Listed> {
        let people = self.people.borrow();
        let all = people.iter().filter(|((of, _), _)| of == account);
        all.map(|(_, one)| one.clone()).collect()
    }

    /// Those who get news.
    pub fn on(&self, account: &str) -> Vec<String> {
        let all = self.list(account).into_iter();
        all.filter(|one| one.status == "subscribed")
            .map(|one| one.address)
            .collect()
    }

    fn token(&self, form: &Fields) -> Outcome {
        let is = |name: &str, wanted: &str| form.get(name).as_deref() == Some(wanted);
        if !is("client_id", APP_ID) || !is("client_secret", APP_SECRET) {
            return Err((401, json!({ "error": "invalid_client" })));
        }
        let code = form.get("code").unwrap_or_default();
        let account = self.codes.borrow_mut().remove(&code);
        let account = account.ok_or_else(|| (400, json!({ "error": "invalid_grant" })))?;
        let token = format!("token-{}", self.number());
        self.keys.borrow_mut().insert(token.clone(), account);
        Ok(json!({ "access_token": token, "expires_in": 0, "scope": null }))
    }

    fn account(&self, request: &Request, before: &str) -> Result<String, Refusal> {
        let mut headers = request.headers.iter();
        let key = headers.find(|(name, _)| *name == "authorization");
        let key = key.and_then(|(_, text)| text.reveal().strip_prefix(before));
        let known = key.and_then(|key| self.keys.borrow().get(key).cloned());
        known.ok_or_else(|| refusal(401, "API Key Invalid"))
    }

    fn page(&self, account: &str, query: &Fields) -> Outcome {
        let has = |name: &str| query.get(name).unwrap_or_default();
        let count: usize = has("count").parse().map_err(|_| refusal(400, "Bad"))?;
        let from: usize = has("offset").parse().map_err(|_| refusal(400, "Bad"))?;
        let since = |name: &str| query.get(name).and_then(|at| at.parse::<Timestamp>().ok());
        let (changed, left) = (since("since_last_changed"), since("unsubscribed_since"));
        let mut all = self.list(account);
        all.sort_by_key(|one| one.changed);
        let all = all.into_iter().filter(|one| {
            one.status == has("status")
                && changed.is_none_or(|since| one.changed >= since)
                && left.is_none_or(|since| one.left.is_some_and(|at| at >= since))
        });
        let members: Vec<Value> = all.skip(from).take(count).map(|one| shown(&one)).collect();
        Ok(json!({ "members": members }))
    }

    fn member(&self, (method, key): (Method, (String, String)), sent: &Value) -> Outcome {
        let now = self.clock.now();
        let mut people = self.people.borrow_mut();
        let known = people.get_mut(&key);
        let missing = || refusal(404, "Resource Not Found");
        if matches!(method, Method::Patch | Method::Delete) && self.fixed.borrow().contains(&key.1)
        {
            return Err(refusal(405, "Method Not Allowed"));
        }
        match method {
            Method::Delete => {
                "archived".clone_into(&mut known.ok_or_else(missing)?.status);
                return Ok(json!({}));
            }
            Method::Patch => {
                let one = known.ok_or_else(missing)?;
                // Mailchimp is asked twice after a lost answer. The first time counts.
                if one.status != "unsubscribed" {
                    word(sent, "/status").clone_into(&mut one.status);
                    (one.changed, one.left) = (now, Some(now));
                }
                return Ok(shown(one));
            }
            Method::Put => {}
            Method::Get => return Ok(shown(known.ok_or_else(missing)?)),
            Method::Post => return Err(refusal(405, "Method Not Allowed")),
        }
        let address = word(sent, "/email_address");
        // Mailchimp refuses what is surely no address of a person.
        if address.ends_with("@refused.example") {
            return Err(refusal(400, "Invalid Resource"));
        }
        let known = known.map(|one| one.clone());
        let status = sent.get("status").and_then(Value::as_str);
        let was_out = known.as_ref().is_some_and(|one| one.by_themselves);
        if was_out && status == Some("subscribed") {
            return Err(refusal(400, "Member In Compliance State"));
        }
        let now_so = match (status, &known) {
            (Some(status), _) => status.to_owned(),
            (None, Some(known)) => known.status.clone(),
            (None, None) => word(sent, "/status_if_new").to_owned(),
        };
        let one = Listed {
            address: address.to_owned(),
            status: now_so,
            name: (
                word(sent, "/merge_fields/FNAME").to_owned(),
                word(sent, "/merge_fields/LNAME").to_owned(),
            ),
            language: word(sent, "/language").to_owned(),
            opted_in: known.as_ref().map_or(now, |one| one.opted_in),
            changed: now,
            left: known.as_ref().and_then(|one| one.left),
            by_themselves: was_out,
        };
        people.insert(key, one.clone());
        Ok(shown(&one))
    }

    fn erase(&self, account: &str, hash: &str) -> Outcome {
        let mut people = self.people.borrow_mut();
        let found = people
            .keys()
            .find(|(of, address)| of == account && md5(address) == hash)
            .cloned();
        let Some(key) = found else {
            return Err(refusal(404, "Resource Not Found"));
        };
        if self.fixed.borrow().contains(&key.1) {
            return Err(refusal(405, "Method Not Allowed"));
        }
        people.remove(&key);
        Ok(json!({}))
    }

    fn api(&self, request: &Request, path: &str) -> Outcome {
        let account = self.account(request, "Bearer ")?;
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let query = Fields::read(query).unwrap_or_default();
        let steps: Vec<&str> = path.split('/').filter(|step| !step.is_empty()).collect();
        let has_list = !self.without_list.borrow().contains(&account);
        let sent = request.body.as_ref().map_or(&b"{}"[..], |body| &body.bytes);
        let sent: Value = serde_json::from_slice(sent).map_err(|_| refusal(400, "Bad"))?;
        match (request.method, steps.as_slice()) {
            (Method::Get, []) => Ok(json!({
                "account_id": format!("id-of-{account}"),
                "account_name": account,
            })),
            (Method::Get, ["lists"]) if has_list => Ok(json!({ "lists": [{ "id": LIST }] })),
            (Method::Get, ["lists"]) => Ok(json!({ "lists": [] })),
            (Method::Get, ["lists", LIST, "members"]) if has_list => self.page(&account, &query),
            (Method::Post, ["lists", LIST, "members", one, "actions", "delete-permanent"])
                if has_list =>
            {
                self.erase(&account, one)
            }
            (method, ["lists", LIST, "members", one]) if has_list => {
                let address = word(&sent, "/email_address").to_lowercase();
                let mut known = self.list(&account).into_iter().map(|one| one.address);
                let known = known.find(|known| md5(known) == *one);
                let address = known.unwrap_or(address);
                self.member((method, (account, address)), &sent)
            }
            _ => Err(refusal(404, "Resource Not Found")),
        }
    }

    fn carry_out(&self, request: &Request) -> Reply {
        if self.is_down.get() {
            return answer(503, "{}");
        }
        let form = request.body.as_ref().map_or(&[][..], |body| &body.bytes);
        let form = std::str::from_utf8(form).ok().and_then(Fields::read);
        let address = request.url.as_str();
        let outcome = match (address.strip_prefix(LOGIN), address.strip_prefix(API)) {
            (Some("token"), _) => self.token(&form.unwrap_or_default()),
            (Some("metadata"), _) => self
                .account(request, "OAuth ")
                .map(|_| json!({ "dc": "us19" })),
            (_, Some(path)) => self.api(request, path),
            _ => Err(refusal(404, "Resource Not Found")),
        };
        match outcome {
            Ok(_) if request.method == Method::Delete => answer(204, ""),
            Ok(body) => answer(200, &body.to_string()),
            Err((status, body)) => answer(status, &body.to_string()),
        }
    }
}

impl FakeMailchimp {
    /// What comes back for one request, for a test that puts several providers side by side.
    pub fn reply(&self, request: &Request) -> Reply {
        self.asked.set(self.asked.get().saturating_add(1));
        let mishap = self.mishaps.borrow_mut().pop_front();
        match mishap.unwrap_or(Mishap::None) {
            Mishap::LoseRequest => Err(NoAnswer::ConnectionLost),
            Mishap::LoseAnswer => {
                self.carry_out(request).ok();
                Err(NoAnswer::ConnectionLost)
            }
            Mishap::Fail => answer(503, "{}"),
            Mishap::None => self.carry_out(request),
        }
    }
}

#[async_trait(?Send)]
impl Http for FakeMailchimp {
    async fn send(&self, request: &Request, _: Limits) -> Reply {
        self.reply(request)
    }
}
