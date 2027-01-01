//! A made-up Stripe that keeps its payments in memory, and that can lose requests and answers. What it
//! knows can be read as text and given back to it.
//!
//! It does what Stripe's API description says: the same key gives the same answer, also when that
//! was a failure; a declined card leaves the payment open; what is paid cannot be cancelled. A request that it cannot read, it refuses.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::fmt::Display;
use std::rc::Rc;
use std::str::FromStr;

use async_trait::async_trait;
use openmind_core::secret::Secret;
use openmind_core::signed::sign_hex;
use openmind_ports::ambient::Clock;
use openmind_ports::http::{Answer, Http, Limits, Method, NoAnswer, Request};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// What comes back, if anything does.
pub type Reply = Result<Answer, NoAnswer>;

fn answer(status: u16, body: String) -> Answer {
    Answer {
        status,
        headers: Vec::new(),
        body: body.into_bytes(),
    }
}

/// What goes wrong with one request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mishap {
    None,
    /// It never arrives.
    LoseRequest,
    /// It is carried out, and we never hear of it.
    LoseAnswer,
    /// Stripe itself fails before it does anything.
    Fail,
}

/// What each payment costs: 50 for Stripe and 9 for the platform.
const FEES: [(&str, i64); 2] = [("stripe_fee", 50), ("application_fee", 9)];

pub const GOOD_CARD: &str = "pm_good";
/// Declined today, and perhaps not tomorrow.
pub const EMPTY_CARD: &str = "pm_empty";
pub const STOLEN_CARD: &str = "pm_stolen";
pub const CAREFUL_BANK: &str = "pm_careful";
/// Paid, but only after a while.
pub const LATE_CARD: &str = "pm_late";
/// How many seconds the late card is on its way.
pub const LANDS_AFTER: i64 = 15;
/// That one client can save on our own pages.
const MOST_CARDS: usize = 20;

/// What became of a card that the person typed into the form of a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypedIn {
    Taken,
    /// The money is on its way. With what we call the payment.
    OnItsWay(Option<String>),
    Declined,
    BankAsks,
    /// There is no such form, or it takes nothing any more.
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Status {
    NeedsCard,
    NeedsBank,
    NeedsConfirmation,
    OnItsWay,
    Paid,
    Cancelled,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::NeedsCard => "requires_payment_method",
            Self::NeedsBank => "requires_action",
            Self::NeedsConfirmation => "requires_confirmation",
            Self::OnItsWay => "processing",
            Self::Paid => "succeeded",
            Self::Cancelled => "canceled",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Sale {
    id: String,
    amount: i64,
    currency: String,
    status: Status,
    created: i64,
    card: Option<String>,
    customer: Option<String>,
    /// Whose card is kept once it paid.
    keeps_for: Option<String>,
    ours: Option<String>,
    decline: Option<Value>,
    /// When the money of a late card is there, in seconds.
    #[serde(default)]
    arrives_at: Option<i64>,
    /// Only the secret key can confirm it.
    is_manual: bool,
    /// Only a card held to a reader pays it.
    is_at_counter: bool,
}

/// A card reader on a counter.
#[derive(Debug)]
struct Reader {
    id: String,
    name: String,
    is_online: bool,
    /// The payment it asks a card for, and how that goes.
    does: Option<(String, &'static str)>,
    /// It has a key to stop it.
    can_be_stopped: bool,
}

impl Reader {
    fn shown(&self) -> Value {
        let action = self.does.as_ref().map(|(payment, status)| {
            json!({
                "type": "process_payment_intent",
                "status": status,
                "process_payment_intent": { "payment_intent": payment },
            })
        });
        json!({
            "id": self.id,
            "object": "terminal.reader",
            "label": self.name,
            "serial_number": "123-456-789",
            "status": if self.is_online { "online" } else { "offline" },
            "action": action,
        })
    }

    fn is_at_work(&self) -> bool {
        matches!(self.does, Some((_, "in_progress")))
    }
}

impl Sale {
    fn shown(&self) -> Value {
        json!({
            "id": self.id,
            "object": "payment_intent",
            "amount": self.amount,
            "currency": self.currency,
            "status": self.status.as_str(),
            "client_secret": format!("{}_secret", self.id),
            "created": self.created,
            "last_payment_error": self.decline,
            "payment_method": self.card,
            "metadata": metadata("openmind_payment", self.ours.as_deref()),
        })
    }

    fn charge(&mut self, card: &str) -> Outcome {
        if matches!(
            self.status,
            Status::OnItsWay | Status::Paid | Status::Cancelled
        ) {
            return Err(refusal(400, "payment_intent_unexpected_state"));
        }
        let decline = match card {
            EMPTY_CARD => Some(("card_declined", "insufficient_funds")),
            STOLEN_CARD => Some(("card_declined", "stolen_card")),
            // The person is there, so the bank can ask them.
            CAREFUL_BANK if self.is_manual => {
                self.status = Status::NeedsBank;
                self.card = Some(card.to_owned());
                return Ok(self.shown());
            }
            CAREFUL_BANK => Some(("authentication_required", "authentication_required")),
            _ => None,
        };
        if let Some((code, decline_code)) = decline {
            let error = json!({ "code": code, "decline_code": decline_code });
            self.status = Status::NeedsCard;
            self.decline = Some(error.clone());
            return Err(Refusal(402, error));
        }
        self.status = Status::Paid;
        self.decline = None;
        Ok(self.shown())
    }
}

/// A line of the balance.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Line {
    id: String,
    created: i64,
    shown: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Card {
    id: String,
    last4: String,
    customer: Option<String>,
}

impl Card {
    fn shown(&self) -> Value {
        let card =
            json!({ "brand": "visa", "last4": self.last4, "exp_month": 12, "exp_year": 2030 });
        json!({ "id": self.id, "type": "card", "customer": self.customer, "card": card })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct GivenBack {
    id: String,
    amount: i64,
    payment: String,
    ours: Option<String>,
    status: String,
}

impl GivenBack {
    fn shown(&self) -> Value {
        json!({
            "id": self.id,
            "object": "refund",
            "amount": self.amount,
            "payment_intent": self.payment,
            "status": self.status,
            "metadata": metadata("openmind_refund", self.ours.as_deref()),
        })
    }
}

fn metadata(name: &str, ours: Option<&str>) -> Value {
    ours.map_or_else(|| json!({}), |ours| json!({ name: ours }))
}

/// The status, and what is under `error`.
#[derive(Debug)]
struct Refusal(u16, Value);

type Outcome = Result<Value, Refusal>;

fn refusal(status: u16, code: &str) -> Refusal {
    Refusal(status, json!({ "code": code }))
}

fn missing() -> Refusal {
    refusal(404, "resource_missing")
}

fn reply(outcome: Outcome) -> Answer {
    match outcome {
        Ok(body) => answer(200, body.to_string()),
        Err(Refusal(status, error)) => answer(status, json!({ "error": error }).to_string()),
    }
}

/// The names and values of a form, or of the question in an address.
#[derive(Debug, Default)]
pub struct Fields(BTreeMap<String, Vec<String>>);

impl Fields {
    pub fn read(text: &str) -> Option<Self> {
        let pairs = text.split('&').filter(|pair| !pair.is_empty());
        let read = |pair: &str| {
            let (name, value) = pair.split_once('=')?;
            Some((decode(name)?, decode(value)?))
        };
        let mut fields: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (name, value) in pairs.map(read).collect::<Option<Vec<_>>>()? {
            fields.entry(name).or_default().push(value);
        }
        Some(Self(fields))
    }

    pub fn get(&self, name: &str) -> Option<String> {
        self.0.get(name).and_then(|values| values.last()).cloned()
    }

    /// All values of a name that was repeated, such as a list.
    pub fn all(&self, name: &str) -> Vec<String> {
        self.0.get(name).cloned().unwrap_or_default()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// Stripe refuses a name that it does not know, such as one of an older version.
    fn only(&self, known: &[&str]) -> Result<(), Refusal> {
        let strange = self.0.keys().any(|name| !known.contains(&name.as_str()));
        if strange {
            return Err(refusal(400, "parameter_unknown"));
        }
        Ok(())
    }

    fn need<T: FromStr>(&self, name: &str) -> Result<T, Refusal> {
        let value = self.get(name).and_then(|value| value.parse().ok());
        value.ok_or_else(|| refusal(400, "parameter_invalid"))
    }
}

fn decode(text: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut rest = text.chars();
    while let Some(letter) = rest.next() {
        if letter == '%' {
            let high = rest.next()?.to_digit(16)?.checked_mul(16)?;
            let byte = high.checked_add(rest.next()?.to_digit(16)?)?;
            bytes.push(u8::try_from(byte).ok()?);
        } else {
            bytes.extend(letter.to_string().into_bytes());
        }
    }
    String::from_utf8(bytes).ok()
}

/// The newest first, two to a page, so that a reader has to turn it.
fn page(all: Vec<(&str, i64, Value)>, query: &Fields, until: i64) -> Outcome {
    let within = query.need("created[gte]")?..=until;
    let after = query.get("starting_after");
    let newest = all.into_iter().rev();
    let newest = newest.filter(|(_, created, _)| within.contains(created));
    let mut rest = newest.skip_while(|(id, ..)| after.as_ref().is_some_and(|after| id != after));
    if after.is_some() {
        rest.next();
    }
    let page: Vec<_> = rest.by_ref().take(2).map(|(.., shown)| shown).collect();
    Ok(json!({ "object": "list", "data": page, "has_more": rest.next().is_some() }))
}

/// The names that a new payment may carry, of those we use.
const CREATE: &[&str] = &[
    "amount",
    "currency",
    "customer",
    "payment_method",
    "setup_future_usage",
    "allowed_payment_method_types[]",
    "confirmation_method",
    "automatic_payment_methods[enabled]",
    "metadata[openmind_payment]",
];

/// What someone typed into the form, such as `ctoken_good`. `ctoken_saved` names a card that is kept
/// already, and `ctoken_keep` asks to keep one.
fn typed(token: &str) -> Value {
    let customer = (token == "ctoken_saved").then_some("cus_000");
    let usage = (token == "ctoken_keep").then_some("off_session");
    json!({
        "id": token,
        "object": "confirmation_token",
        "payment_method_preview": { "type": "card", "customer": customer },
        "setup_future_usage": usage,
    })
}

/// The next number in a list, which starts at 0.
fn numbered(kind: &str, number: impl Display) -> String {
    format!("{kind}_{number:0>3}")
}

fn webhook_secret(number: usize) -> String {
    format!("whsec_example_{number}")
}

/// What happens before an answer comes.
struct Meanwhile(Box<dyn FnOnce()>);

impl std::fmt::Debug for Meanwhile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Meanwhile")
    }
}

pub struct FakeStripe {
    clock: Rc<dyn Clock>,
    mishaps: RefCell<VecDeque<Mishap>>,
    gone: Cell<Gone>,
    sales: RefCell<Vec<Sale>>,
    refunds: RefCell<Vec<GivenBack>>,
    lines: RefCell<Vec<Line>>,
    customers: RefCell<Vec<String>>,
    cards: RefCell<Vec<Card>>,
    readers: RefCell<Vec<Reader>>,
    answers: RefCell<Vec<(String, Answer)>>,
    /// What the key has no right to.
    closed: RefCell<Vec<String>>,
    webhooks: RefCell<Vec<String>>,
    /// How every saved card behaves from now on.
    mood: Cell<Option<&'static str>>,
    slow_refunds: Cell<bool>,
    meanwhile: RefCell<Option<Meanwhile>>,
    no_refunds: Cell<bool>,
}

impl std::fmt::Debug for FakeStripe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeStripe").finish_non_exhaustive()
    }
}

/// What it knows, as text. The readers on a counter are left out.
#[derive(Default, Serialize, Deserialize)]
struct Known {
    gone: Gone,
    sales: Vec<Sale>,
    refunds: Vec<GivenBack>,
    lines: Vec<Line>,
    customers: Vec<String>,
    cards: Vec<Card>,
    webhooks: Vec<String>,
    /// The key, the status and the body.
    answers: Vec<(String, u16, String)>,
}

/// For what no sale says it.
const USD: &str = "usd";

/// How many of the oldest were forgotten, so that no number is given twice.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct Gone {
    sales: usize,
    refunds: usize,
    lines: usize,
}

/// Its list, without the oldest of those that are over. How many went.
fn forget<T>(list: &RefCell<Vec<T>>, most: usize, is_over: impl Fn(&T) -> bool) -> usize {
    let mut list = list.borrow_mut();
    let before = list.len();
    let mut too_many = before.saturating_sub(most);
    list.retain(|one| {
        let goes = too_many > 0 && is_over(one);
        too_many = too_many.saturating_sub(usize::from(goes));
        !goes
    });
    before.saturating_sub(list.len())
}

/// So many of its last answers are kept as text. A request is sent again soon or not at all.
const ANSWERS: usize = 100;

impl FakeStripe {
    /// Keeps so many of the newest sales, refunds and lines, and every sale that is not over. What is
    /// gone can't be refunded any more.
    pub fn forgets_old(&self, most: usize) {
        let is_over = |sale: &Sale| matches!(sale.status, Status::Paid | Status::Cancelled);
        let Gone {
            sales,
            refunds,
            lines,
        } = self.gone.get();
        self.gone.set(Gone {
            sales: sales.saturating_add(forget(&self.sales, most, is_over)),
            refunds: refunds.saturating_add(forget(&self.refunds, most, |_| true)),
            lines: lines.saturating_add(forget(&self.lines, most, |_| true)),
        });
    }

    /// `None` if it can't be written, which does not happen.
    pub fn known(&self) -> Option<String> {
        let answers = self.answers.borrow();
        let old = answers.len().saturating_sub(ANSWERS);
        let answers = answers.iter().skip(old).map(|(key, answer)| {
            let body = String::from_utf8_lossy(&answer.body).into_owned();
            (key.clone(), answer.status, body)
        });
        let known = Known {
            gone: self.gone.get(),
            sales: self.sales.borrow().clone(),
            refunds: self.refunds.borrow().clone(),
            lines: self.lines.borrow().clone(),
            customers: self.customers.borrow().clone(),
            cards: self.cards.borrow().clone(),
            webhooks: self.webhooks.borrow().clone(),
            answers: answers.collect(),
        };
        serde_json::to_string(&known).ok()
    }

    /// Goes on from what [`FakeStripe::known`] gave. `false`: that is not what this is.
    pub fn recall(&self, known: &str) -> bool {
        let Ok(known) = serde_json::from_str::<Known>(known) else {
            return false;
        };
        self.gone.set(known.gone);
        self.sales.replace(known.sales);
        self.refunds.replace(known.refunds);
        self.lines.replace(known.lines);
        self.customers.replace(known.customers);
        self.cards.replace(known.cards);
        self.webhooks.replace(known.webhooks);
        let answers = known
            .answers
            .into_iter()
            .map(|(key, status, body)| (key, answer(status, body)));
        self.answers.replace(answers.collect());
        true
    }

    /// Someone who has kept two cards from the start: `cus_000` with `pm_000` and `pm_001`.
    #[must_use]
    pub fn with_someone(self) -> Self {
        let customer = numbered("cus", 0);
        self.customers.borrow_mut().push(customer.clone());
        self.saves_card(&customer);
        self.saves_card(&customer);
        if let Some(card) = self.cards.borrow_mut().last_mut() {
            "0005".clone_into(&mut card.last4);
        }
        self
    }

    /// The first requests meet these mishaps, in order. The rest goes well.
    pub fn new(clock: Rc<impl Clock + 'static>, mishaps: impl IntoIterator<Item = Mishap>) -> Self {
        Self {
            clock,
            mishaps: RefCell::new(mishaps.into_iter().collect()),
            gone: Cell::default(),
            sales: RefCell::default(),
            refunds: RefCell::default(),
            lines: RefCell::default(),
            customers: RefCell::default(),
            cards: RefCell::default(),
            readers: RefCell::default(),
            meanwhile: RefCell::default(),
            answers: RefCell::default(),
            closed: RefCell::default(),
            webhooks: RefCell::default(),
            mood: Cell::default(),
            slow_refunds: Cell::default(),
            no_refunds: Cell::default(),
        }
    }

    /// From now on every saved card is like this one, such as [`EMPTY_CARD`].
    pub fn turns(&self, mood: &'static str) {
        self.mood.set(Some(mood));
    }

    /// How many cards are saved.
    pub fn cards(&self) -> usize {
        let cards = self.cards.borrow();
        cards.iter().filter(|card| card.customer.is_some()).count()
    }

    /// Someone took every card away at Stripe itself.
    pub fn forgets_cards(&self) {
        for card in self.cards.borrow_mut().iter_mut() {
            card.customer = None;
        }
    }

    /// How many people it knows.
    pub fn customers(&self) -> usize {
        self.customers.borrow().len()
    }

    /// From now on a refund only begins, and [`FakeStripe::settles`] ends it.
    pub fn takes_time(&self) {
        self.slow_refunds.set(true);
    }

    /// Such as when the balance is too low.
    pub fn refuses_refunds(&self, refuses: bool) {
        self.no_refunds.set(refuses);
    }

    /// The bank says what became of every refund that did not fail yet.
    pub fn settles(&self, status: &'static str) {
        let mut refunds = self.refunds.borrow_mut();
        for refund in refunds.iter_mut().filter(|one| one.status != "failed") {
            status.clone_into(&mut refund.status);
            if status == "failed" {
                let money = (refund.amount, &*self.currency_of(&refund.payment));
                self.moves("refund_failure", money, &[], &refund.shown());
            }
        }
    }

    /// It is a day later, so Stripe no longer knows what it was asked before.
    pub fn forgets(&self) {
        self.answers.borrow_mut().clear();
    }

    /// The next requests meet these mishaps, in place of what was to come.
    pub fn meets(&self, mishaps: &[Mishap]) {
        self.mishaps.replace(mishaps.iter().copied().collect());
    }

    /// From now on the key has no right to this, such as `refunds`.
    pub fn closes(&self, name: &str) {
        self.closed.borrow_mut().push(name.to_owned());
    }

    /// The key has every right again.
    pub fn opens(&self) {
        self.closed.borrow_mut().clear();
    }

    /// Where Stripe sends its news.
    pub fn webhooks(&self) -> Vec<String> {
        self.webhooks.borrow().clone()
    }

    /// The header and the body of what Stripe tells about a payment, to the last webhook.
    pub fn tells(&self, payment: &str) -> (String, String) {
        self.signs("payment_intent.succeeded", &json!({ "id": payment }))
    }

    /// The same, when something about its refunds changed.
    pub fn tells_of_refund(&self, payment: &str) -> (String, String) {
        self.signs("refund.failed", &json!({ "payment_intent": payment }))
    }

    /// The same for a payment that a bank took back.
    pub fn tells_of_dispute(&self, payment: &str) -> (String, String) {
        let about = json!({ "payment_intent": payment });
        self.signs("charge.dispute.funds_withdrawn", &about)
    }

    fn signs(&self, kind: &str, object: &Value) -> (String, String) {
        let news = json!({ "type": kind, "data": { "object": object } });
        let (sent, body) = (self.clock.now().as_second().to_string(), news.to_string());
        let secret = Secret::new(webhook_secret(self.webhooks.borrow().len()));
        let message = [sent.as_bytes(), b".", body.as_bytes()];
        let signature = sign_hex(&secret, &message).unwrap_or_default();
        (format!("t={sent},v1={signature}"), body)
    }

    /// Stripe can only reach an address that is open to everyone.
    fn add_webhook(&self, form: &Fields) -> Outcome {
        let address: String = form.need("url")?;
        if !address.starts_with("https://") {
            return Err(refusal(400, "url_invalid"));
        }
        let mut webhooks = self.webhooks.borrow_mut();
        webhooks.push(address);
        let number = webhooks.len();
        Ok(json!({ "id": numbered("we", number), "secret": webhook_secret(number) }))
    }

    /// How many payments took money.
    pub fn paid(&self) -> usize {
        self.count(|status| status == Status::Paid)
    }

    /// How many payments could still take money.
    pub fn open(&self) -> usize {
        self.count(|status| {
            matches!(
                status,
                Status::NeedsCard | Status::NeedsBank | Status::NeedsConfirmation
            )
        })
    }

    fn count(&self, wanted: impl Fn(Status) -> bool) -> usize {
        let sales = self.sales.borrow();
        sales.iter().filter(|sale| wanted(sale.status)).count()
    }

    /// The sum of all refunds that did not fail, in cents.
    pub fn refunded(&self) -> i64 {
        self.refunds
            .borrow()
            .iter()
            .filter(|refund| refund.status != "failed")
            .map(|refund| refund.amount)
            .sum()
    }

    /// The person fills in the form with this card. Whether the card was taken.
    pub fn fills_in(&self, payment: &str, card: &str) -> bool {
        let typed = |sale: &Sale| (!sale.is_manual && !sale.is_at_counter).then(|| card.to_owned());
        let is_paid = self.charge(payment, typed).is_ok();
        let sales = self.sales.borrow();
        let sale = sales.iter().find(|sale| sale.id == payment);
        let customer = sale.and_then(|sale| sale.keeps_for.as_ref());
        if let Some(customer) = customer.filter(|_| is_paid) {
            self.saves_card(customer);
        }
        is_paid
    }

    /// What became of a card that the person typed into the form of a page.
    pub fn types_in(&self, secret: &str, card: &str) -> TypedIn {
        let Some(form) = secret.strip_suffix("_secret") else {
            return TypedIn::Closed;
        };
        if let Some(customer) = form.strip_prefix("seti_") {
            return self.types_in_save(customer, card);
        }
        self.types_in_payment(form, card)
    }

    fn types_in_save(&self, customer: &str, card: &str) -> TypedIn {
        let is_known = self
            .customers
            .borrow()
            .iter()
            .any(|one| one.as_str() == customer);
        if !is_known {
            return TypedIn::Closed;
        }
        match card {
            GOOD_CARD | LATE_CARD if self.has_room(customer) => {
                self.saves_card(customer);
                TypedIn::Taken
            }
            EMPTY_CARD => TypedIn::Declined,
            CAREFUL_BANK => TypedIn::BankAsks,
            _ => TypedIn::Closed,
        }
    }

    /// Anyone can ask a try-out for this, and all of it has to fit into one place.
    fn has_room(&self, customer: &str) -> bool {
        let cards = self.cards.borrow();
        let own = cards
            .iter()
            .filter(|card| card.customer.as_deref() == Some(customer));
        own.count() < MOST_CARDS
    }

    fn types_in_payment(&self, id: &str, card: &str) -> TypedIn {
        if !self.takes_a_card(id) {
            return TypedIn::Closed;
        }
        match card {
            GOOD_CARD => {
                self.fills_in(id, GOOD_CARD);
                TypedIn::Taken
            }
            EMPTY_CARD => {
                self.fills_in(id, EMPTY_CARD);
                TypedIn::Declined
            }
            CAREFUL_BANK => {
                self.turns_to(id, Status::NeedsBank, |sale| {
                    sale.card = Some(CAREFUL_BANK.to_owned());
                });
                TypedIn::BankAsks
            }
            LATE_CARD => {
                let lands = self.clock.now().as_second().saturating_add(LANDS_AFTER);
                let mut ours = None;
                self.turns_to(id, Status::OnItsWay, |sale| {
                    ours.clone_from(&sale.ours);
                    sale.arrives_at = Some(lands);
                    sale.decline = None;
                });
                TypedIn::OnItsWay(ours)
            }
            _ => TypedIn::Closed,
        }
    }

    /// Whether a page can type a card for it. Then it waits for one, also while the bank asks about
    /// the one before.
    fn takes_a_card(&self, id: &str) -> bool {
        let mut sales = self.sales.borrow_mut();
        let Some(sale) = sales.iter_mut().find(|sale| sale.id == id) else {
            return false;
        };
        let is_open = matches!(sale.status, Status::NeedsCard | Status::NeedsBank);
        if sale.is_manual || sale.is_at_counter || !is_open {
            return false;
        }
        sale.status = Status::NeedsCard;
        true
    }

    fn turns_to(&self, id: &str, status: Status, and: impl FnOnce(&mut Sale)) {
        let mut sales = self.sales.borrow_mut();
        if let Some(sale) = sales.iter_mut().find(|sale| sale.id == id) {
            sale.status = status;
            and(sale);
        }
    }

    /// Makes the money of every late card that arrived by now paid.
    fn lands(&self) {
        let now = self.clock.now().as_second();
        let due: Vec<String> = self
            .sales
            .borrow()
            .iter()
            .filter(|sale| sale.status == Status::OnItsWay)
            .filter(|sale| sale.arrives_at.is_some_and(|at| at <= now))
            .map(|sale| sale.id.clone())
            .collect();
        for id in due {
            self.turns_to(&id, Status::NeedsCard, |sale| sale.arrives_at = None);
            self.fills_in(&id, GOOD_CARD);
        }
    }

    /// The merchant sets up a card reader at Stripe. Its number.
    pub fn sets_up_reader(&self, name: &str) -> String {
        let mut readers = self.readers.borrow_mut();
        let id = numbered("tmr", readers.len());
        readers.push(Reader {
            id: id.clone(),
            name: name.to_owned(),
            is_online: true,
            does: None,
            can_be_stopped: false,
        });
        id
    }

    pub fn turns_reader(&self, id: &str, is_online: bool) {
        self.at_reader(id, |reader| reader.is_online = is_online);
    }

    /// The next reader that is told to ask for a card does so, but says too late that it did. This
    /// happens before.
    pub fn answers_after(&self, happens: impl FnOnce() + 'static) {
        self.meanwhile.replace(Some(Meanwhile(Box::new(happens))));
    }

    /// The payment that it asked for last is on it again, as if it was never cleared.
    pub fn sticks(&self, id: &str, payment: &str) {
        let stuck = (payment.to_owned(), "in_progress");
        self.at_reader(id, |reader| reader.does = Some(stuck));
    }

    /// The bank refuses a tap, and the reader asks for the chip.
    pub fn wants_chip(&self, id: &str) {
        let payment = self.on_reader(id).unwrap_or_default();
        self.with_sale(&payment, |sale| {
            sale.decline = Some(json!({ "code": "card_declined" }));
            Ok(Value::Null)
        })
        .ok();
    }

    /// Someone uses the reader from elsewhere, such as from Stripe's own pages.
    pub fn uses_reader(&self, id: &str) {
        let other = ("pi_elsewhere".to_owned(), "in_progress");
        self.at_reader(id, |reader| reader.does = Some(other));
    }

    /// The payment that the reader asks a card for now.
    pub fn on_reader(&self, id: &str) -> Option<String> {
        let readers = self.readers.borrow();
        let reader = readers.iter().find(|reader| reader.id == id)?;
        let (payment, _) = reader.does.as_ref().filter(|_| reader.is_at_work())?;
        Some(payment.clone())
    }

    /// The person holds this card to the reader. Whether it was taken.
    pub fn taps(&self, id: &str, card: &str) -> bool {
        let Some(payment) = self.on_reader(id) else {
            return false;
        };
        let held = |sale: &Sale| sale.is_at_counter.then(|| card.to_owned());
        let is_paid = self.charge(&payment, held).is_ok();
        let status = if is_paid { "succeeded" } else { "failed" };
        self.at_reader(id, |reader| reader.does = Some((payment, status)));
        is_paid
    }

    /// The person presses the red key of the reader.
    pub fn stops_reader(&self, id: &str) {
        self.at_reader(id, |reader| {
            if let Some((_, status)) = reader.does.as_mut().filter(|_| reader.can_be_stopped) {
                *status = "failed";
            }
        });
    }

    fn at_reader(&self, id: &str, act: impl FnOnce(&mut Reader)) {
        let mut readers = self.readers.borrow_mut();
        if let Some(reader) = readers.iter_mut().find(|reader| reader.id == id) {
            act(reader);
        }
    }

    fn with_reader(&self, id: &str, act: impl FnOnce(&mut Reader) -> Outcome) -> Outcome {
        let mut readers = self.readers.borrow_mut();
        let reader = readers.iter_mut().find(|reader| reader.id == id);
        act(reader.ok_or_else(missing)?)
    }

    fn show_on_reader(&self, id: &str, form: &Fields) -> Outcome {
        let payment: String = form.need("payment_intent")?;
        let sales = self.sales.borrow();
        let sale = sales.iter().find(|sale| sale.id == payment);
        let sale = sale.ok_or_else(missing)?;
        if !sale.is_at_counter || sale.status != Status::NeedsCard {
            return Err(refusal(400, "payment_intent_unexpected_state"));
        }
        let shown = self.with_reader(id, |reader| {
            if !reader.is_online {
                return Err(refusal(400, "terminal_reader_offline"));
            }
            if reader.is_at_work() {
                return Err(refusal(400, "terminal_reader_busy"));
            }
            reader.does = Some((payment, "in_progress"));
            reader.can_be_stopped = form
                .get("process_config[enable_customer_cancellation]")
                .is_some();
            Ok(reader.shown())
        })?;
        drop(sales);
        let meanwhile = self.meanwhile.take();
        if let Some(Meanwhile(happens)) = meanwhile {
            happens();
            return Err(refusal(400, "terminal_reader_timeout"));
        }
        Ok(shown)
    }

    fn list_readers(&self) -> Value {
        let readers = self.readers.borrow();
        let all: Vec<_> = readers.iter().map(Reader::shown).collect();
        json!({ "object": "list", "data": all, "has_more": false })
    }

    /// The person saves a card in the form for that. Its number.
    pub fn saves_card(&self, customer: &str) -> String {
        let mut cards = self.cards.borrow_mut();
        let id = numbered("pm", cards.len());
        cards.push(Card {
            id: id.clone(),
            last4: "4242".to_owned(),
            customer: Some(customer.to_owned()),
        });
        id
    }

    /// The balance goes to the bank, where it arrives on the day of this second.
    pub fn pays_out(&self, amount: i64, arrives: i64) {
        let lines = self.lines.borrow();
        let before = lines
            .iter()
            .filter(|line| line.shown.get("type").is_some_and(|kind| kind == "payout"));
        let id = format!("po_{}", before.count().saturating_add(1));
        drop(lines);
        let source = json!({ "id": id, "object": "payout", "arrival_date": arrives });
        self.moves("payout", (amount.saturating_neg(), USD), &[], &source);
    }

    /// What is in the balance, after the fees.
    pub fn balance(&self) -> i64 {
        let of = |line: &Line, name: &str| {
            line.shown
                .get(name)
                .and_then(serde_json::Value::as_i64)
                .unwrap_or_default()
        };
        let lines = self.lines.borrow();
        let left = lines
            .iter()
            .map(|line| of(line, "amount").saturating_sub(of(line, "fee")));
        left.sum()
    }

    /// The bank does not take the first payout.
    pub fn bank_sends_back(&self, amount: i64, arrives: i64) {
        let source = json!({ "id": "po_1", "object": "payout", "arrival_date": arrives });
        self.moves("payout_failure", (amount, USD), &[], &source);
    }

    /// The old website of the studio sells something through the same account.
    pub fn takes_elsewhere(&self, amount: i64) {
        let source = json!({ "id": "ch_old", "object": "charge", "payment_intent": "pi_old" });
        self.moves("charge", (amount, USD), &FEES, &source);
    }

    /// The bank of a client takes a payment back, or gives it back above zero.
    pub fn disputes(&self, payment: &str, amount: i64) {
        let source = json!({ "id": "du_1", "object": "dispute", "payment_intent": payment });
        self.moves(
            "adjustment",
            (amount, USD),
            &[("stripe_fee", 1_500)],
            &source,
        );
    }

    /// Stripe writes a bill for something of its own.
    pub fn bills(&self, amount: i64) {
        self.moves(
            "stripe_fee",
            (amount.saturating_neg(), USD),
            &[],
            &Value::Null,
        );
    }

    /// Stripe begins to do something that we have never heard of.
    pub fn invents(&self, kind: &str) {
        self.moves(kind, (-1, USD), &[], &Value::Null);
    }

    fn currency_of(&self, payment: &str) -> String {
        let sales = self.sales.borrow();
        let sale = sales.iter().find(|sale| sale.id == payment);
        sale.map_or_else(|| USD.to_owned(), |sale| sale.currency.clone())
    }

    fn moves(&self, kind: &str, money: (i64, &str), fees: &[(&str, i64)], source: &Value) {
        let (amount, currency) = money;
        let mut lines = self.lines.borrow_mut();
        let id = numbered("txn", self.gone.get().lines.saturating_add(lines.len()));
        let created = self.clock.now().as_second();
        let parts = fees.iter();
        let parts: Vec<_> = parts
            .map(|(kind, amount)| json!({ "type": kind, "amount": amount }))
            .collect();
        let shown = json!({
            "id": id,
            "object": "balance_transaction",
            "amount": amount,
            "created": created,
            "currency": currency,
            "fee": fees.iter().map(|(_, amount)| amount).sum::<i64>(),
            "fee_details": parts,
            "type": kind,
            "source": source,
        });
        lines.push(Line { id, created, shown });
    }

    fn charge(&self, id: &str, card: impl FnOnce(&Sale) -> Option<String>) -> Outcome {
        let wrong = || refusal(400, "payment_intent_unexpected_state");
        let mut paid = 0;
        let mut ours = None;
        let outcome = self.with_sale(id, |sale| {
            let card = card(sale).ok_or_else(wrong)?;
            paid = sale.amount;
            ours.clone_from(&sale.ours);
            sale.charge(&card)
        })?;
        if outcome.get("status").and_then(Value::as_str) != Some("succeeded") {
            return Ok(outcome);
        }
        let source = json!({
            "id": "ch_1",
            "object": "charge",
            "payment_intent": id,
            "metadata": metadata("openmind_payment", ours.as_deref()),
        });
        self.moves("charge", (paid, &*self.currency_of(id)), &FEES, &source);
        Ok(outcome)
    }

    /// Someone starts to pay for a thing that has nothing to do with us.
    pub fn sells_elsewhere(&self) {
        let sale = self.new_sale(100, USD.to_owned());
        self.sales.borrow_mut().push(sale);
    }

    fn new_sale(&self, amount: i64, currency: String) -> Sale {
        Sale {
            id: numbered(
                "pi",
                self.gone
                    .get()
                    .sales
                    .saturating_add(self.sales.borrow().len()),
            ),
            amount,
            currency,
            status: Status::NeedsCard,
            created: self.clock.now().as_second(),
            card: None,
            customer: None,
            keeps_for: None,
            ours: None,
            decline: None,
            arrives_at: None,
            is_manual: false,
            is_at_counter: false,
        }
    }

    fn with_sale(&self, id: &str, act: impl FnOnce(&mut Sale) -> Outcome) -> Outcome {
        let mut sales = self.sales.borrow_mut();
        let sale = sales.iter_mut().find(|sale| sale.id == id);
        act(sale.ok_or_else(missing)?)
    }

    /// A card that was removed, or that is of someone else, cannot be charged.
    fn check_card(&self, form: &Fields) -> Result<Option<String>, Refusal> {
        let Some(wanted) = form.get("payment_method") else {
            return Ok(None);
        };
        let cards = self.cards.borrow();
        let card = cards.iter().find(|card| card.id == wanted);
        if card.is_some_and(|card| card.customer != form.get("customer")) {
            return Err(refusal(400, "payment_method_customer_mismatch"));
        }
        Ok(Some(wanted))
    }

    fn create(&self, form: &Fields) -> Outcome {
        let customer = form.get("customer");
        let card = self.check_card(form)?;
        let sale = Sale {
            status: match card {
                Some(_) => Status::NeedsConfirmation,
                None => Status::NeedsCard,
            },
            card,
            is_manual: form.get("confirmation_method").as_deref() == Some("manual"),
            is_at_counter: form.get("allowed_payment_method_types[]").as_deref()
                == Some("card_present"),
            customer: customer.clone(),
            keeps_for: customer.filter(|_| form.get("setup_future_usage").is_some()),
            ours: form.get("metadata[openmind_payment]"),
            ..self.new_sale(form.need("amount")?, form.need("currency")?)
        };
        let shown = sale.shown();
        self.sales.borrow_mut().push(sale);
        Ok(shown)
    }

    /// Stripe takes a saved card only for the one who keeps it.
    fn keeps(&self, card: &str, customer: Option<&str>) -> bool {
        let cards = self.cards.borrow();
        let mut theirs = cards.iter().filter(|one| one.customer.is_some());
        theirs.any(|one| one.id == card && one.customer.as_deref() == customer)
    }

    fn confirm(&self, id: &str, form: &Fields) -> Outcome {
        let keeps = |shown: &Value| {
            let is_paid = shown.get("status").and_then(Value::as_str) == Some("succeeded");
            let sales = self.sales.borrow();
            let sale = sales.iter().find(|sale| sale.id == id && sale.is_manual);
            sale.filter(|_| is_paid)
                .and_then(|sale| sale.keeps_for.clone())
        };
        let shown = self.charge(id, |sale| {
            if let Some(token) = form.get("confirmation_token") {
                return (sale.status == Status::NeedsCard).then(|| token.replace("ctoken", "pm"));
            }
            if let Some(card) = form.get("payment_method") {
                // Without it, only an address to come back to would let a bank ask.
                let shows = !sale.is_manual || form.get("use_stripe_sdk").is_some();
                let is_theirs = shows && self.keeps(&card, sale.customer.as_deref());
                let card = self.mood.get().map_or(card, str::to_owned);
                return (is_theirs && sale.status == Status::NeedsCard).then_some(card);
            }
            let waits = sale.status == Status::NeedsConfirmation;
            let card = sale.card.clone().filter(|_| waits)?;
            Some(self.mood.get().map_or(card, str::to_owned))
        })?;
        if let Some(customer) = keeps(&shown) {
            self.saves_card(&customer);
        }
        Ok(shown)
    }

    /// The person does what the bank asks for, or fails to. Then we have to confirm once more.
    pub fn bank_checks(&self, payment: &str, is_good: bool) {
        if let Some(customer) = payment.strip_prefix("seti_") {
            let is_known = self
                .customers
                .borrow()
                .iter()
                .any(|one| one.as_str() == customer);
            if is_good && is_known && self.has_room(customer) {
                self.saves_card(customer);
            }
            return;
        }
        let (is_manual, is_waiting) = {
            let sales = self.sales.borrow();
            let sale = sales.iter().find(|sale| sale.id == payment);
            (
                sale.is_some_and(|sale| sale.is_manual),
                sale.is_some_and(|sale| sale.status == Status::NeedsBank),
            )
        };
        if !is_manual && is_good {
            if is_waiting {
                self.fills_in(payment, GOOD_CARD);
            }
            return;
        }
        self.with_sale(payment, |sale| {
            let after = if is_good {
                Status::NeedsConfirmation
            } else {
                Status::NeedsCard
            };
            if sale.status == Status::NeedsBank {
                sale.status = after;
                sale.card = is_good.then(|| GOOD_CARD.to_owned());
                let code = "payment_intent_authentication_failure";
                sale.decline = (!is_good).then(|| json!({ "code": code }));
            }
            Ok(Value::Null)
        })
        .ok();
    }

    fn cancel(&self, id: &str) -> Outcome {
        self.with_sale(id, |sale| match sale.status {
            Status::NeedsCard | Status::NeedsBank | Status::NeedsConfirmation => {
                sale.status = Status::Cancelled;
                Ok(sale.shown())
            }
            Status::OnItsWay | Status::Paid | Status::Cancelled => {
                Err(refusal(400, "payment_intent_unexpected_state"))
            }
        })
    }

    /// What is not paid back yet.
    fn left_of(&self, payment: &str) -> Result<i64, Refusal> {
        let sales = self.sales.borrow();
        let sale = sales.iter().find(|sale| sale.id == payment);
        let sale = sale.ok_or_else(missing)?;
        if sale.status != Status::Paid {
            return Err(refusal(400, "payment_intent_unexpected_state"));
        }
        let refunds = self.refunds.borrow();
        let back = refunds
            .iter()
            .filter(|refund| refund.payment == payment && refund.status != "failed");
        let back: i64 = back.map(|refund| refund.amount).sum();
        Ok(sale.amount.saturating_sub(back))
    }

    /// Someone pays it back in Stripe's own dashboard.
    pub fn refunds_by_hand(&self, payment: &str) {
        let amount = self.left_of(payment).unwrap_or_default();
        let refund = GivenBack {
            id: "re_by_hand".to_owned(),
            amount,
            payment: payment.to_owned(),
            ours: None,
            status: "succeeded".to_owned(),
        };
        let money = (amount.saturating_neg(), &*self.currency_of(payment));
        self.moves("refund", money, &[], &refund.shown());
        self.refunds.borrow_mut().push(refund);
    }

    fn refund(&self, form: &Fields) -> Outcome {
        if self.no_refunds.get() {
            return Err(refusal(400, "insufficient_funds"));
        }
        let payment: String = form.need("payment_intent")?;
        let left = self.left_of(&payment)?;
        if left == 0 {
            return Err(refusal(400, "charge_already_refunded"));
        }
        if form.need::<i64>("amount")? > left {
            return Err(refusal(400, "amount_too_large"));
        }
        let mut refunds = self.refunds.borrow_mut();
        let refund = GivenBack {
            id: numbered("re", self.gone.get().refunds.saturating_add(refunds.len())),
            amount: form.need("amount")?,
            payment: form.need("payment_intent")?,
            ours: form.get("metadata[openmind_refund]"),
            status: if self.slow_refunds.get() {
                "pending".to_owned()
            } else {
                "succeeded".to_owned()
            },
        };
        let shown = refund.shown();
        let money = (
            refund.amount.saturating_neg(),
            &*self.currency_of(&refund.payment),
        );
        self.moves("refund", money, &[], &shown);
        refunds.push(refund);
        Ok(shown)
    }

    fn look_refund(&self, id: &str) -> Outcome {
        let refunds = self.refunds.borrow();
        let found = refunds.iter().find(|refund| refund.id == id);
        found.map(GivenBack::shown).ok_or_else(missing)
    }

    fn list_refunds(&self, query: &Fields) -> Outcome {
        let payment: String = query.need("payment_intent")?;
        let refunds = self.refunds.borrow();
        let all = refunds.iter().filter(|refund| refund.payment == payment);
        let all: Vec<_> = all.map(GivenBack::shown).collect();
        Ok(json!({ "object": "list", "data": all, "has_more": false }))
    }

    fn list_sales(&self, query: &Fields) -> Outcome {
        let sales = self.sales.borrow();
        let all = sales.iter();
        let all = all.map(|sale| (sale.id.as_str(), sale.created, sale.shown()));
        page(all.collect(), query, query.need("created[lte]")?)
    }

    fn list_lines(&self, query: &Fields) -> Outcome {
        let lines = self.lines.borrow();
        let all = lines.iter();
        let all = all.map(|line| (line.id.as_str(), line.created, line.shown.clone()));
        let before: i64 = query.need("created[lt]")?;
        page(all.collect(), query, before.saturating_sub(1))
    }

    fn make_customer(&self) -> Value {
        let mut customers = self.customers.borrow_mut();
        let id = numbered("cus", customers.len());
        customers.push(id.clone());
        json!({ "id": id, "object": "customer" })
    }

    fn open_card_form(&self, form: &Fields) -> Outcome {
        let customer: String = form.need("customer")?;
        let known = self.customers.borrow().contains(&customer);
        let id = format!("seti_{customer}");
        let secret = format!("seti_{customer}_secret");
        let opened = json!({ "id": id, "client_secret": secret });
        known.then_some(opened).ok_or_else(missing)
    }

    fn cards_of(&self, customer: &str) -> Value {
        let cards = self.cards.borrow();
        let theirs = cards.iter();
        let theirs = theirs.filter(|card| card.customer.as_deref() == Some(customer));
        let theirs: Vec<_> = theirs.map(Card::shown).collect();
        json!({ "object": "list", "data": theirs, "has_more": false })
    }

    fn with_card(&self, id: &str, act: impl FnOnce(&mut Card) -> Outcome) -> Outcome {
        let mut cards = self.cards.borrow_mut();
        let card = cards.iter_mut().find(|card| card.id == id);
        act(card.ok_or_else(missing)?)
    }

    fn detach(&self, id: &str) -> Outcome {
        self.with_card(id, |card| {
            let whose = card.customer.take();
            whose.ok_or_else(|| refusal(400, "payment_method_unexpected_state"))?;
            Ok(card.shown())
        })
    }

    fn remove_customer(&self, id: &str) -> Outcome {
        let mut customers = self.customers.borrow_mut();
        let Some(at) = customers.iter().position(|one| one == id) else {
            return Err(missing());
        };
        customers.remove(at);
        drop(customers);
        for card in self.cards.borrow_mut().iter_mut() {
            if card.customer.as_deref() == Some(id) {
                card.customer = None;
            }
        }
        Ok(json!({ "id": id, "object": "customer", "deleted": true }))
    }

    fn delete(&self, steps: &[&str]) -> Outcome {
        match steps {
            ["customers", id] => self.remove_customer(id),
            _ => Err(missing()),
        }
    }

    fn post(&self, steps: &[&str], form: &Fields) -> Outcome {
        form.only(match steps {
            ["payment_intents"] => CREATE,
            ["payment_intents", _, "confirm"] => &[
                "off_session",
                "confirmation_token",
                "payment_method",
                "use_stripe_sdk",
            ],
            ["refunds"] => &["payment_intent", "amount", "metadata[openmind_refund]"],
            ["customers"] => &["metadata[openmind_person]"],
            ["setup_intents"] => &["customer", "usage", "allowed_payment_method_types[]"],
            ["webhook_endpoints"] => &["url", "api_version", "enabled_events[]"],
            ["terminal", "readers", _, "process_payment_intent"] => &[
                "payment_intent",
                "process_config[skip_tipping]",
                "process_config[enable_customer_cancellation]",
            ],
            _ => &[],
        })?;
        match steps {
            ["payment_intents"] => self.create(form),
            ["payment_intents", id, "confirm"] => self.confirm(id, form),
            ["payment_intents", id, "cancel"] => self.cancel(id),
            ["refunds"] => self.refund(form),
            ["customers"] => Ok(self.make_customer()),
            ["setup_intents"] => self.open_card_form(form),
            ["payment_methods", id, "detach"] => self.detach(id),
            ["webhook_endpoints"] => self.add_webhook(form),
            ["terminal", "readers", id, "process_payment_intent"] => self.show_on_reader(id, form),
            ["terminal", "readers", id, "cancel_action"] => self.with_reader(id, |reader| {
                reader.does = None;
                Ok(reader.shown())
            }),
            _ => Err(missing()),
        }
    }

    fn get(&self, steps: &[&str], query: &Fields) -> Outcome {
        match steps {
            [
                "payment_intents"
                | "refunds"
                | "customers"
                | "payment_methods"
                | "setup_intents"
                | "balance_transactions",
            ] if query.get("limit").as_deref() == Some("1") => {
                Ok(json!({ "object": "list", "data": [{}], "has_more": true }))
            }
            ["payment_intents"] => self.list_sales(query),
            ["payment_intents", id] => self.with_sale(id, |sale| Ok(sale.shown())),
            ["refunds"] => self.list_refunds(query),
            ["refunds", id] => self.look_refund(id),
            ["customers", id, "payment_methods"] => Ok(self.cards_of(id)),
            ["confirmation_tokens", "ctoken_none"] => Err(missing()),
            ["confirmation_tokens", token] => Ok(typed(token)),
            ["payment_methods", id] => self.with_card(id, |card| Ok(card.shown())),
            ["balance_transactions"] => self.list_lines(query),
            ["terminal", "readers"] => Ok(self.list_readers()),
            ["terminal", "readers", id] => self.with_reader(id, |reader| Ok(reader.shown())),
            _ => Err(missing()),
        }
    }

    fn carry_out(&self, request: &Request) -> Outcome {
        let unreadable = || refusal(400, "unreadable");
        let address = request.url.as_str();
        let address = address.strip_prefix("https://api.stripe.com/v1/");
        let address = address.ok_or_else(missing)?;
        let (path, query) = address.split_once('?').unwrap_or((address, ""));
        let steps: Vec<_> = path.split('/').collect();
        let named = |name: &String| steps.contains(&name.as_str());
        if self.closed.borrow().iter().any(named) {
            return Err(refusal(403, "more_permissions_required"));
        }
        let form = request.body.as_ref().map_or(&[][..], |body| &body.bytes);
        let form = std::str::from_utf8(form).ok().and_then(Fields::read);
        let form = form.ok_or_else(unreadable)?;
        match request.method {
            Method::Post => self.post(&steps, &form),
            Method::Get => self.get(&steps, &Fields::read(query).ok_or_else(unreadable)?),
            Method::Delete => self.delete(&steps),
            Method::Put | Method::Patch => Err(missing()),
        }
    }

    /// Stripe keeps the first answer of a key, and gives it again whatever happened since. A key
    /// without the right to ask is turned away before that.
    fn with_key(&self, request: &Request, mishap: Mishap) -> Answer {
        let key = request
            .headers
            .iter()
            .find(|(name, _)| *name == "idempotency-key");
        let key = key.map(|(_, key)| key.reveal().to_owned());
        let kept = key.as_ref().and_then(|key| {
            let answers = self.answers.borrow();
            let mut same = answers.iter().filter(|(one, _)| one == key);
            same.next().map(|(_, answer)| answer.clone())
        });
        if let Some(mut kept) = kept {
            let repeated = ("idempotent-replayed".to_owned(), "true".to_owned());
            kept.headers.push(repeated);
            return kept;
        }
        let answered = if mishap == Mishap::Fail {
            reply(Err(refusal(500, "api_error")))
        } else {
            reply(self.carry_out(request))
        };
        if let Some(key) = key
            && answered.status != 403
        {
            self.answers.borrow_mut().push((key, answered.clone()));
        }
        answered
    }
}

impl FakeStripe {
    /// Nothing here waits for anything, so nothing has to be awaited either.
    pub fn hears(&self, request: &Request) -> Reply {
        self.lands();
        let mishap = self.mishaps.borrow_mut().pop_front();
        match mishap.unwrap_or(Mishap::None) {
            Mishap::LoseRequest => Err(NoAnswer::ConnectionLost),
            Mishap::LoseAnswer => {
                self.with_key(request, Mishap::LoseAnswer);
                Err(NoAnswer::ConnectionLost)
            }
            mishap @ (Mishap::None | Mishap::Fail) => Ok(self.with_key(request, mishap)),
        }
    }
}

#[async_trait(?Send)]
impl Http for FakeStripe {
    async fn send(&self, request: &Request, _: Limits) -> Reply {
        self.hears(request)
    }
}
