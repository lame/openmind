//! A made-up Google that keeps accounts, keys and calendars in memory, and that can lose requests
//! and answers.
//!
//! It does what the types and descriptions in Google's own libraries say. It has not been compared
//! with Google itself.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use openmind_core::outside::code_challenge;
use openmind_ports::ambient::Clock;
use openmind_ports::http::{Http, Limits, Method, NoAnswer, Request};
use serde_json::{Value, json};

use crate::ambient::SetClock;
use crate::http::{Reply, answer};
use crate::stripe::{Fields, Mishap};

const CALENDARS: &str = "https://www.googleapis.com/calendar/v3/calendars";
const BUSY: &str = "https://www.googleapis.com/calendar/v3/freeBusy";
const FILES: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
/// How long an access key lasts, in seconds.
const LASTS: i64 = 3_599;

pub const APP_ID: &str = "studio.apps.example";
pub const APP_SECRET: &str = "GOCSPX-example";

/// What a person agreed to, before the code is brought back.
#[derive(Debug)]
struct Yes {
    account: String,
    rights: String,
    challenge: String,
    back_to: String,
}

#[derive(Debug, Default)]
struct Calendar {
    account: String,
    name: String,
    events: BTreeMap<String, Value>,
    /// Google keeps the ids of deleted events, and does not add one with such an id again.
    deleted: BTreeSet<String>,
}

/// A file or a folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DriveFile {
    account: String,
    pub name: String,
    pub kind: String,
    parent: Option<String>,
    is_in_bin: bool,
    pub content: String,
}

#[derive(Debug)]
struct Access {
    account: String,
    rights: String,
    until: i64,
}

#[derive(Debug)]
pub struct FakeGoogle {
    clock: Rc<SetClock>,
    mishaps: RefCell<VecDeque<Mishap>>,
    codes: RefCell<BTreeMap<String, Yes>>,
    /// The account and the rights of each lasting key.
    lasting: RefCell<BTreeMap<String, (String, String)>>,
    access: RefCell<BTreeMap<String, Access>>,
    calendars: RefCell<BTreeMap<String, Calendar>>,
    /// What people have in their main calendar.
    busy: RefCell<Vec<Value>>,
    files: RefCell<BTreeMap<String, DriveFile>>,
    refuses: RefCell<BTreeMap<String, (u16, &'static str)>>,
    is_down: Cell<bool>,
    is_turned_off: Cell<bool>,
    made: Cell<u32>,
    asked: Cell<u32>,
}

type Refusal = (u16, Value);
type Outcome = Result<Value, Refusal>;

fn refusal(status: u16, reason: &str) -> Refusal {
    let errors = json!([{ "domain": "global", "reason": reason, "message": "Said in words" }]);
    let error = json!({ "code": status, "message": "Said in words", "errors": errors });
    (status, json!({ "error": error }))
}

/// The sign-in answers in a shorter form than the rest of Google.
fn no_grant(status: u16, word: &str) -> Refusal {
    let body = json!({ "error": word, "error_description": "Said in words" });
    (status, body)
}

fn word<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

impl Calendar {
    fn change(&mut self, (method, rest): (Method, &[&str]), sent: Value) -> Outcome {
        match (method, rest) {
            (Method::Get, []) => {
                let all: Vec<&Value> = self.events.values().collect();
                Ok(json!({ "items": all }))
            }
            (Method::Post, []) => self.add(sent),
            (Method::Put, [event]) => {
                self.deleted.remove(*event);
                self.events.insert((*event).to_owned(), sent.clone());
                Ok(sent)
            }
            (Method::Delete, [event]) => match self.events.remove(*event) {
                Some(_) => {
                    self.deleted.insert((*event).to_owned());
                    Ok(json!({}))
                }
                None => Err(refusal(410, "deleted")),
            },
            _ => Err(refusal(404, "notFound")),
        }
    }

    fn add(&mut self, sent: Value) -> Outcome {
        let event = word(&sent, "id").to_owned();
        let is_good = |letter: char| matches!(letter, 'a'..='v' | '0'..='9');
        if event.len() < 5 || !event.chars().all(is_good) {
            return Err(refusal(400, "invalid"));
        }
        if self.events.contains_key(&event) || self.deleted.contains(&event) {
            return Err(refusal(409, "duplicate"));
        }
        self.events.insert(event, sent.clone());
        Ok(sent)
    }
}

impl FakeGoogle {
    pub fn new(clock: Rc<SetClock>, mishaps: impl IntoIterator<Item = Mishap>) -> Self {
        Self {
            clock,
            mishaps: RefCell::new(mishaps.into_iter().collect()),
            codes: RefCell::default(),
            lasting: RefCell::default(),
            access: RefCell::default(),
            calendars: RefCell::default(),
            busy: RefCell::default(),
            files: RefCell::default(),
            refuses: RefCell::default(),
            is_down: Cell::default(),
            is_turned_off: Cell::default(),
            made: Cell::default(),
            asked: Cell::default(),
        }
    }

    fn number(&self) -> u32 {
        self.made.set(self.made.get().saturating_add(1));
        self.made.get()
    }

    /// Someone signs in as this account and says yes, but not to rights with this word in them.
    /// Answers the code that they bring back.
    ///
    /// # Panics
    ///
    /// If the address asks for a visit that Google would not begin.
    pub fn says_yes(&self, address: &str, account: &str, but_not: Option<&str>) -> String {
        let query = address.strip_prefix("https://accounts.google.com/o/oauth2/v2/auth?");
        let query = query.and_then(Fields::read).unwrap_or_default();
        let has = |name: &str| query.get(name).unwrap_or_default();
        assert_eq!(has("client_id"), APP_ID);
        assert_eq!(has("access_type"), "offline");
        assert_eq!(has("code_challenge_method"), "S256");
        let asked = has("scope");
        let given = asked.split(' ');
        let given = given.filter(|right| but_not.is_none_or(|word| !right.contains(word)));
        let code = format!("4/code-{}", self.number());
        let yes = Yes {
            account: account.to_owned(),
            rights: given.collect::<Vec<_>>().join(" "),
            challenge: has("code_challenge"),
            back_to: has("redirect_uri"),
        };
        self.codes.borrow_mut().insert(code.clone(), yes);
        code
    }

    /// These go wrong next, one for each request.
    pub fn meets(&self, mishaps: &[Mishap]) {
        self.mishaps.borrow_mut().extend(mishaps.iter().copied());
    }

    pub fn is_down(&self, is_down: bool) {
        self.is_down.set(is_down);
    }

    /// The registered app may not use the calendar.
    pub fn is_turned_off(&self, is_turned_off: bool) {
        self.is_turned_off.set(is_turned_off);
    }

    /// The person takes back all that they allowed us, on Google's own page.
    pub fn takes_back(&self) {
        self.lasting.borrow_mut().clear();
        self.access.borrow_mut().clear();
    }

    /// Ends the short keys before their time. The lasting ones still work.
    pub fn ends_access(&self) {
        self.access.borrow_mut().clear();
    }

    pub fn deletes_calendars(&self) {
        self.calendars.borrow_mut().clear();
    }

    /// The person has something to do in their main calendar.
    pub fn is_busy(&self, from: &str, until: &str) {
        let taken = json!({ "start": from, "end": until });
        self.busy.borrow_mut().push(taken);
    }

    /// The person adds or moves something in a calendar of ours.
    pub fn moves(&self, event: &str, from: &str, until: &str) {
        for calendar in self.calendars.borrow_mut().values_mut() {
            let sent = json!({
                "id": event,
                "summary": "Moved",
                "start": { "dateTime": from },
                "end": { "dateTime": until },
            });
            calendar.events.insert(event.to_owned(), sent);
        }
    }

    /// The person removes something from a calendar of ours.
    pub fn removes(&self, event: &str) {
        for calendar in self.calendars.borrow_mut().values_mut() {
            calendar.events.remove(event);
            calendar.deleted.insert(event.to_owned());
        }
    }

    /// Every file and folder, by its id, also those in the bin.
    pub fn files(&self) -> Vec<DriveFile> {
        self.files.borrow().values().cloned().collect()
    }

    /// The person puts everything with this in its name in the bin, and what is in a folder with it.
    pub fn bins(&self, name: &str) {
        for file in self.files.borrow_mut().values_mut() {
            file.is_in_bin |= file.name.contains(name);
        }
    }

    /// The person deletes everything with this in its name for good.
    pub fn deletes(&self, name: &str) {
        let mut files = self.files.borrow_mut();
        files.retain(|_, file| !file.name.contains(name));
    }

    /// Never takes an event or a file with this title.
    pub fn refuses(&self, title: &str) {
        self.refuses_with(title, (400, "invalid"));
    }

    /// The same, with an answer and a reason of its own.
    pub fn refuses_with(&self, title: &str, answer: (u16, &'static str)) {
        self.refuses.borrow_mut().insert(title.to_owned(), answer);
    }

    /// Takes every title again.
    pub fn takes_all(&self) {
        self.refuses.borrow_mut().clear();
    }

    /// How many requests came.
    pub fn asked(&self) -> u32 {
        self.asked.get()
    }

    /// How many accounts still allow us something.
    pub fn allows(&self) -> usize {
        self.lasting.borrow().len()
    }

    /// The names of all calendars, and how many events each has.
    pub fn calendars(&self) -> Vec<(String, usize)> {
        let calendars = self.calendars.borrow();
        let all = calendars.values();
        all.map(|one| (one.name.clone(), one.events.len()))
            .collect()
    }

    /// All events as they are there, by time.
    pub fn events(&self) -> Vec<Value> {
        let calendars = self.calendars.borrow();
        let mut all: Vec<Value> = calendars
            .values()
            .flat_map(|one| one.events.values().cloned())
            .collect();
        all.sort_by_key(|event| event.pointer("/start/dateTime").map(Value::to_string));
        all
    }

    fn allow(&self, account: &str, rights: &str) -> String {
        let key = format!("ya29.{}", self.number());
        let access = Access {
            account: account.to_owned(),
            rights: rights.to_owned(),
            until: self.clock.now().as_second().saturating_add(LASTS),
        };
        self.access.borrow_mut().insert(key.clone(), access);
        key
    }

    fn token(&self, form: &Fields) -> Outcome {
        let is = |name: &str, wanted: &str| form.get(name).as_deref() == Some(wanted);
        if !is("client_id", APP_ID) || !is("client_secret", APP_SECRET) {
            return Err(no_grant(401, "invalid_client"));
        }
        if is("grant_type", "refresh_token") {
            let lasting = form.get("refresh_token").unwrap_or_default();
            let known = self.lasting.borrow().get(&lasting).cloned();
            let (account, rights) = known.ok_or_else(|| no_grant(400, "invalid_grant"))?;
            let access = self.allow(&account, &rights);
            return Ok(json!({
                "access_token": access,
                "expires_in": LASTS,
                "scope": rights,
                "token_type": "Bearer",
            }));
        }
        let code = form.get("code").unwrap_or_default();
        let yes = self.codes.borrow_mut().remove(&code);
        let yes = yes.ok_or_else(|| no_grant(400, "invalid_grant"))?;
        let verifier = form.get("code_verifier").unwrap_or_default();
        if code_challenge(&verifier) != yes.challenge || !is("redirect_uri", &yes.back_to) {
            return Err(no_grant(400, "invalid_grant"));
        }
        let lasting = format!("1//{}", self.number());
        let of = (yes.account.clone(), yes.rights.clone());
        self.lasting.borrow_mut().insert(lasting.clone(), of);
        let claims = json!({ "sub": format!("sub-of-{}", yes.account), "email": yes.account });
        let claims = URL_SAFE_NO_PAD.encode(claims.to_string());
        Ok(json!({
            "access_token": self.allow(&yes.account, &yes.rights),
            "expires_in": LASTS,
            "refresh_token": lasting,
            "scope": yes.rights,
            "token_type": "Bearer",
            "id_token": format!("e30.{claims}.c2lnbmVk"),
        }))
    }

    /// Ends all that the account allowed, whichever of its keys is brought.
    fn revoke(&self, form: &Fields) -> Outcome {
        let key = form.get("token").unwrap_or_default();
        let known = self.lasting.borrow().get(&key).cloned();
        let (account, _) = known.ok_or_else(|| no_grant(400, "invalid_token"))?;
        self.lasting
            .borrow_mut()
            .retain(|_, (other, _)| *other != account);
        self.access
            .borrow_mut()
            .retain(|_, access| access.account != account);
        Ok(json!({}))
    }

    /// The account that the request may work in.
    fn account(&self, request: &Request, right: &str) -> Result<String, Refusal> {
        let mut headers = request.headers.iter();
        let key = headers.find(|(name, _)| *name == "authorization");
        let key = key.and_then(|(_, text)| text.reveal().strip_prefix("Bearer "));
        let access = self.access.borrow();
        let access = key.and_then(|key| access.get(key));
        let now = self.clock.now().as_second();
        let access = access.filter(|access| access.until > now);
        let access = access.ok_or_else(|| refusal(401, "authError"))?;
        if !access.rights.contains(right) {
            return Err(refusal(403, "insufficientPermissions"));
        }
        Ok(access.account.clone())
    }

    fn calendar(&self, request: &Request, steps: &[&str]) -> Outcome {
        if self.is_turned_off.get() {
            return Err(refusal(403, "accessNotConfigured"));
        }
        let account = self.account(request, "calendar.app.created")?;
        let sent = request.body.as_ref().map_or(&b"{}"[..], |body| &body.bytes);
        let sent: Value = serde_json::from_slice(sent).map_err(|_| refusal(400, "parseError"))?;
        let mut calendars = self.calendars.borrow_mut();
        if (request.method, steps) == (Method::Post, &[]) {
            let id = format!("c_{}@group.calendar.example", self.number());
            let made = Calendar {
                account,
                name: word(&sent, "summary").to_owned(),
                ..Calendar::default()
            };
            calendars.insert(id.clone(), made);
            return Ok(json!({ "id": id }));
        }
        let [id, "events", rest @ ..] = steps else {
            return Err(refusal(404, "notFound"));
        };
        let id = id.replace("%40", "@");
        let calendar = calendars.get_mut(&id);
        let calendar = calendar.filter(|calendar| calendar.account == account);
        let calendar = calendar.ok_or_else(|| refusal(404, "notFound"))?;
        let title = word(&sent, "summary");
        if let Some((status, reason)) = self.refuses.borrow().get(title) {
            return Err(refusal(*status, reason));
        }
        calendar.change((request.method, rest), sent)
    }

    fn busy(&self, request: &Request) -> Outcome {
        self.account(request, "calendar.freebusy")?;
        let busy = self.busy.borrow().clone();
        Ok(json!({ "calendars": { "primary": { "busy": busy } } }))
    }

    fn drive(&self, request: &Request, path: &str) -> Outcome {
        if self.is_turned_off.get() {
            return Err(refusal(403, "accessNotConfigured"));
        }
        let account = self.account(request, "drive.file")?;
        let path = path.split_once('?').map_or(path, |(path, _)| path);
        let sent = request.body.as_ref().map_or(&b"{}"[..], |body| &body.bytes);
        let mut files = self.files.borrow_mut();
        match (request.method, path.trim_start_matches('/')) {
            (Method::Get, "generateIds") => {
                Ok(json!({ "ids": [format!("file-{}", self.number())] }))
            }
            (Method::Get, id) => {
                let file = files.get(id).filter(|file| file.account == account);
                let file = file.ok_or_else(|| refusal(404, "notFound"))?;
                Ok(json!({ "trashed": file.is_in_bin }))
            }
            (Method::Post, "") => {
                let sent: Value =
                    serde_json::from_slice(sent).map_err(|_| refusal(400, "parseError"))?;
                let parent = sent.pointer("/parents/0").and_then(Value::as_str);
                if parent.is_some_and(|parent| !files.contains_key(parent)) {
                    return Err(refusal(404, "notFound"));
                }
                if let Some((status, reason)) = self.refuses.borrow().get(word(&sent, "name")) {
                    return Err(refusal(*status, reason));
                }
                let id = word(&sent, "id");
                if files.contains_key(id) {
                    return Err(refusal(409, "fileIdInUse"));
                }
                let file = DriveFile {
                    account,
                    name: word(&sent, "name").to_owned(),
                    kind: word(&sent, "mimeType").to_owned(),
                    parent: parent.map(str::to_owned),
                    ..DriveFile::default()
                };
                files.insert(id.to_owned(), file);
                Ok(json!({ "id": id }))
            }
            _ => Err(refusal(404, "notFound")),
        }
    }

    fn upload(&self, request: &Request, path: &str) -> Outcome {
        let account = self.account(request, "drive.file")?;
        let path = path.split_once('?').map_or(path, |(path, _)| path);
        let mut files = self.files.borrow_mut();
        let file = files.get_mut(path.trim_start_matches('/'));
        let file = file.filter(|file| file.account == account);
        let file = file.ok_or_else(|| refusal(404, "notFound"))?;
        let sent = request.body.as_ref().map(|body| body.bytes.clone());
        let sent = sent.and_then(|sent| String::from_utf8(sent).ok());
        file.content = sent.ok_or_else(|| refusal(400, "invalid"))?;
        Ok(json!({ "id": path }))
    }

    fn carry_out(&self, request: &Request) -> Reply {
        if self.is_down.get() {
            return answer(503, "{}");
        }
        let form = request.body.as_ref().map_or(&[][..], |body| &body.bytes);
        let form = std::str::from_utf8(form).ok().and_then(Fields::read);
        let form = form.unwrap_or_default();
        let address = request.url.as_str();
        let outcome = match address {
            "https://oauth2.googleapis.com/token" => self.token(&form),
            "https://oauth2.googleapis.com/revoke" => self.revoke(&form),
            BUSY => self.busy(request),
            _ => match address.strip_prefix(CALENDARS) {
                Some(path) => {
                    let path = path.split_once('?').map_or(path, |(path, _)| path);
                    let steps = path.split('/').filter(|step| !step.is_empty());
                    self.calendar(request, &steps.collect::<Vec<_>>())
                }
                None => match (address.strip_prefix(FILES), address.strip_prefix(UPLOAD)) {
                    (Some(path), _) => self.drive(request, path),
                    (_, Some(path)) => self.upload(request, path),
                    (None, None) => Err(refusal(404, "notFound")),
                },
            },
        };
        match outcome {
            // Google answers the end of an event with no body at all.
            Ok(_) if request.method == Method::Delete => answer(204, ""),
            Ok(body) => answer(200, &body.to_string()),
            Err((status, body)) => answer(status, &body.to_string()),
        }
    }
}

impl FakeGoogle {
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
impl Http for FakeGoogle {
    async fn send(&self, request: &Request, _: Limits) -> Reply {
        self.reply(request)
    }
}
