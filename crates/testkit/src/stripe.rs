//! A made-up Stripe that keeps its payments in memory, and that can lose requests and answers.
//!
//! It does what Stripe's API description says: the same key gives the same answer, also when that
//! was a failure; a declined card leaves the payment open; what is paid cannot be cancelled. A request that it cannot read, it refuses.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::fmt::Display;
use std::rc::Rc;
use std::str::FromStr;

use async_trait::async_trait;
use openmind_ports::ambient::Clock;
use openmind_ports::http::{Answer, Http, Limits, Method, NoAnswer, Request};
use serde_json::{Value, json};

use crate::ambient::SetClock;
use crate::http::{Reply, answer};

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

pub const GOOD_CARD: &str = "pm_good";
/// Declined today, and perhaps not tomorrow.
pub const EMPTY_CARD: &str = "pm_empty";
pub const STOLEN_CARD: &str = "pm_stolen";
pub const CAREFUL_BANK: &str = "pm_careful";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    NeedsCard,
    NeedsConfirmation,
    Paid,
    Cancelled,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::NeedsCard => "requires_payment_method",
            Self::NeedsConfirmation => "requires_confirmation",
            Self::Paid => "succeeded",
            Self::Cancelled => "canceled",
        }
    }
}

#[derive(Debug)]
struct Sale {
    id: String,
    amount: i64,
    currency: String,
    status: Status,
    created: i64,
    card: Option<String>,
    ours: Option<String>,
    decline: Option<Value>,
}

impl Sale {
    fn shown(&self) -> Value {
        let charge = (self.status == Status::Paid).then(|| {
            let line = json!({ "id": "txn_1", "fee": 59, "currency": self.currency });
            json!({ "id": "ch_1", "balance_transaction": line })
        });
        json!({
            "id": self.id,
            "object": "payment_intent",
            "amount": self.amount,
            "currency": self.currency,
            "status": self.status.as_str(),
            "client_secret": format!("{}_secret", self.id),
            "created": self.created,
            "last_payment_error": self.decline,
            "latest_charge": charge,
            "payment_method": self.card,
            "metadata": metadata("openmind_payment", self.ours.as_deref()),
        })
    }

    fn charge(&mut self, card: &str) -> Outcome {
        let decline = match card {
            EMPTY_CARD => Some(("card_declined", "insufficient_funds")),
            STOLEN_CARD => Some(("card_declined", "stolen_card")),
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

#[derive(Debug)]
struct GivenBack {
    id: String,
    amount: i64,
    payment: String,
    ours: Option<String>,
}

impl GivenBack {
    fn shown(&self) -> Value {
        json!({
            "id": self.id,
            "object": "refund",
            "amount": self.amount,
            "payment_intent": self.payment,
            "status": "succeeded",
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

fn reply(outcome: Outcome) -> Reply {
    match outcome {
        Ok(body) => answer(200, &body.to_string()),
        Err(Refusal(status, error)) => answer(status, &json!({ "error": error }).to_string()),
    }
}

/// The names and values of a form, or of the question in an address.
#[derive(Default)]
struct Fields(BTreeMap<String, String>);

impl Fields {
    fn read(text: &str) -> Option<Self> {
        let pairs = text.split('&').filter(|pair| !pair.is_empty());
        let read = |pair: &str| {
            let (name, value) = pair.split_once('=')?;
            Some((decode(name)?, decode(value)?))
        };
        pairs.map(read).collect::<Option<_>>().map(Self)
    }

    fn get(&self, name: &str) -> Option<String> {
        self.0.get(name).cloned()
    }

    fn need<T: FromStr>(&self, name: &str) -> Result<T, Refusal> {
        let value = self.0.get(name).and_then(|value| value.parse().ok());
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

/// The next number in a list, which starts at 0.
fn numbered(kind: &str, number: impl Display) -> String {
    format!("{kind}_{number:0>3}")
}

#[derive(Debug)]
pub struct FakeStripe {
    clock: Rc<SetClock>,
    mishaps: RefCell<VecDeque<Mishap>>,
    sales: RefCell<Vec<Sale>>,
    refunds: RefCell<Vec<GivenBack>>,
    answers: RefCell<BTreeMap<String, Answer>>,
}

impl FakeStripe {
    /// The first requests meet these mishaps, in order. The rest goes well.
    pub fn new(clock: Rc<SetClock>, mishaps: impl IntoIterator<Item = Mishap>) -> Self {
        Self {
            clock,
            mishaps: RefCell::new(mishaps.into_iter().collect()),
            sales: RefCell::default(),
            refunds: RefCell::default(),
            answers: RefCell::default(),
        }
    }

    /// How many payments took money.
    pub fn paid(&self) -> usize {
        self.count(|status| status == Status::Paid)
    }

    /// How many payments could still take money.
    pub fn open(&self) -> usize {
        self.count(|status| matches!(status, Status::NeedsCard | Status::NeedsConfirmation))
    }

    fn count(&self, wanted: impl Fn(Status) -> bool) -> usize {
        let sales = self.sales.borrow();
        sales.iter().filter(|sale| wanted(sale.status)).count()
    }

    /// The sum of all refunds, in cents.
    pub fn refunded(&self) -> i64 {
        self.refunds
            .borrow()
            .iter()
            .map(|refund| refund.amount)
            .sum()
    }

    /// The person fills in the form with this card. Whether the card was taken.
    pub fn fills_in(&self, payment: &str, card: &str) -> bool {
        self.with_sale(payment, |sale| sale.charge(card)).is_ok()
    }

    /// Someone starts to pay for a thing that has nothing to do with us.
    pub fn sells_elsewhere(&self) {
        self.keep(100, "usd".to_owned(), None, None);
    }

    fn keep(
        &self,
        amount: i64,
        currency: String,
        card: Option<String>,
        ours: Option<String>,
    ) -> Value {
        let mut sales = self.sales.borrow_mut();
        let status = match card {
            Some(_) => Status::NeedsConfirmation,
            None => Status::NeedsCard,
        };
        let sale = Sale {
            id: numbered("pi", sales.len()),
            amount,
            currency,
            status,
            created: self.clock.now().as_second(),
            card,
            ours,
            decline: None,
        };
        let shown = sale.shown();
        sales.push(sale);
        shown
    }

    fn with_sale(&self, id: &str, act: impl FnOnce(&mut Sale) -> Outcome) -> Outcome {
        let mut sales = self.sales.borrow_mut();
        let sale = sales.iter_mut().find(|sale| sale.id == id);
        act(sale.ok_or_else(missing)?)
    }

    fn create(&self, form: &Fields) -> Outcome {
        Ok(self.keep(
            form.need("amount")?,
            form.need("currency")?,
            form.get("payment_method"),
            form.get("metadata[openmind_payment]"),
        ))
    }

    fn confirm(&self, id: &str) -> Outcome {
        self.with_sale(id, |sale| match (sale.status, sale.card.clone()) {
            (Status::NeedsConfirmation, Some(card)) => sale.charge(&card),
            _ => Err(refusal(400, "payment_intent_unexpected_state")),
        })
    }

    fn cancel(&self, id: &str) -> Outcome {
        self.with_sale(id, |sale| match sale.status {
            Status::NeedsCard | Status::NeedsConfirmation => {
                sale.status = Status::Cancelled;
                Ok(sale.shown())
            }
            Status::Paid | Status::Cancelled => {
                Err(refusal(400, "payment_intent_unexpected_state"))
            }
        })
    }

    fn refund(&self, form: &Fields) -> Outcome {
        let mut refunds = self.refunds.borrow_mut();
        let refund = GivenBack {
            id: numbered("re", refunds.len()),
            amount: form.need("amount")?,
            payment: form.need("payment_intent")?,
            ours: form.get("metadata[openmind_refund]"),
        };
        let shown = refund.shown();
        refunds.push(refund);
        Ok(shown)
    }

    fn look_refund(&self, id: &str) -> Outcome {
        let refunds = self.refunds.borrow();
        let found = refunds.iter().find(|refund| refund.id == id);
        found.map(GivenBack::shown).ok_or_else(missing)
    }

    /// The newest first, two to a page, so that a reader has to turn it.
    fn list(&self, query: &Fields) -> Outcome {
        let sales = self.sales.borrow();
        let within = query.need("created[gte]")?..=query.need("created[lte]")?;
        let after = query.get("starting_after");
        let newest = sales
            .iter()
            .rev()
            .filter(|sale| within.contains(&sale.created));
        let mut rest = newest.skip_while(|sale| after.as_ref().is_some_and(|id| sale.id != *id));
        if after.is_some() {
            rest.next();
        }
        let page: Vec<_> = rest.by_ref().take(2).map(Sale::shown).collect();
        Ok(json!({ "object": "list", "data": page, "has_more": rest.next().is_some() }))
    }

    fn carry_out(&self, request: &Request) -> Outcome {
        let unreadable = || refusal(400, "unreadable");
        let address = request.url.as_str();
        let address = address.strip_prefix("https://api.stripe.com/v1/");
        let address = address.ok_or_else(missing)?;
        let (path, query) = address.split_once('?').unwrap_or((address, ""));
        let steps: Vec<_> = path.split('/').collect();
        let form = request.body.as_ref().map_or(&[][..], |body| &body.bytes);
        let form = std::str::from_utf8(form).ok().and_then(Fields::read);
        let form = form.ok_or_else(unreadable)?;
        match (request.method, &steps[..]) {
            (Method::Post, ["payment_intents"]) => self.create(&form),
            (Method::Post, ["payment_intents", id, "confirm"]) => self.confirm(id),
            (Method::Post, ["payment_intents", id, "cancel"]) => self.cancel(id),
            (Method::Post, ["refunds"]) => self.refund(&form),
            (Method::Get, ["payment_intents"]) => {
                self.list(&Fields::read(query).ok_or_else(unreadable)?)
            }
            (Method::Get, ["payment_intents", id]) => self.with_sale(id, |sale| Ok(sale.shown())),
            (Method::Get, ["refunds", id]) => self.look_refund(id),
            _ => Err(missing()),
        }
    }

    /// Stripe keeps the first answer of a key, and gives it again whatever happened since.
    fn with_key(&self, request: &Request, mishap: Mishap) -> Reply {
        let key = request
            .headers
            .iter()
            .find(|(name, _)| *name == "idempotency-key");
        let key = key.map(|(_, key)| key.reveal().to_owned());
        let kept = key
            .as_ref()
            .and_then(|key| self.answers.borrow().get(key).cloned());
        if let Some(kept) = kept {
            return Ok(kept);
        }
        let answered = if mishap == Mishap::Fail {
            reply(Err(refusal(500, "api_error")))
        } else {
            reply(self.carry_out(request))
        };
        if let (Some(key), Ok(answer)) = (key, &answered) {
            self.answers.borrow_mut().insert(key, answer.clone());
        }
        answered
    }
}

#[async_trait(?Send)]
impl Http for FakeStripe {
    async fn send(&self, request: &Request, _: Limits) -> Reply {
        let mishap = self.mishaps.borrow_mut().pop_front();
        match mishap.unwrap_or(Mishap::None) {
            Mishap::LoseRequest => Err(NoAnswer::ConnectionLost),
            Mishap::LoseAnswer => {
                self.with_key(request, Mishap::LoseAnswer).ok();
                Err(NoAnswer::ConnectionLost)
            }
            mishap @ (Mishap::None | Mishap::Fail) => self.with_key(request, mishap),
        }
    }
}
