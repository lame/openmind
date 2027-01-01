//! Stripe, for one merchant's own account.
//!
//! Written from the types of Stripe's own library, `stripe` 23.4.0 for Node, which are made from
//! its API description. Not tried against Stripe itself yet: docs/design/13-open-points.md.

use std::rc::Rc;

use async_trait::async_trait;
use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{Id, Payment, Person};
use openmind_core::secret::Secret;
use openmind_ports::http::{Answer, HeaderText, Method, Request, Url};
use openmind_ports::payments::{
    AccountAccess, CardHere, ConfirmationToken, MethodSeen, MovesAsk, MovesPage, OnReader, PayHow,
    PaymentAccounts, PaymentAsk, PaymentNotice, PaymentSeen, Payments, ProviderCustomer,
    ProviderMethod, ProviderPayment, ProviderReader, ProviderRefund, ReaderSeen, RefundAsk,
    RefundSeen,
};
use openmind_ports::service::{
    FaultKind, IdempotencyKey, NotGenuine, OLD_FAULT, Resend, SafeCode, Service, ServiceFault,
    Step, Written,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::client::{Outside, Profile, ServiceClient, kind_of};

mod cards;
mod connect;
mod moves;
mod notice;
mod readers;
mod wire;

use wire::{Intent, List, StripeRefund, Typed};

/// The version whose types this file knows. Stripe keeps answering in it.
const VERSION: &str = "2026-12-16.endive";
const LIVE: &str = "https://api.stripe.com/v1";
/// Which kinds of payment may be used, where not all of them can.
const ONLY_KINDS: &str = "allowed_payment_method_types[]";
/// The names of our own ids in Stripe's metadata.
const OUR_PAYMENT: &str = "metadata[openmind_payment]";
const OUR_REFUND: &str = "metadata[openmind_refund]";

const CREATE: Step = Step("stripe.create_payment");
const CONFIRM: Step = Step("stripe.confirm_payment");
const READ_TYPED: Step = Step("stripe.read_confirmation_token");
const LOOK: Step = Step("stripe.look_payment");
const FIND: Step = Step("stripe.find_payment");
const CANCEL: Step = Step("stripe.cancel_payment");
const REFUND: Step = Step("stripe.refund");
const LIST_REFUNDS: Step = Step("stripe.list_refunds");
const LOOK_REFUND: Step = Step("stripe.look_refund");

#[derive(Clone, Debug)]
pub struct Stripe {
    client: ServiceClient,
    address: Url,
    access: AccountAccess,
}

/// Stripe, for every merchant that brings a key of its own.
#[derive(Clone, Debug)]
pub struct StripeAccounts {
    client: ServiceClient,
    address: Url,
}

#[derive(Deserialize)]
struct Refusal {
    error: RefusalFacts,
}

#[derive(Deserialize)]
struct RefusalFacts {
    code: Option<String>,
    decline_code: Option<String>,
}

/// <https://docs.stripe.com/error-low-level>: this is a fault from before, under the same key.
fn is_repeated(answer: &Answer) -> bool {
    answer.status >= 500 && answer.header("idempotent-replayed") == Some("true")
}

fn code(answer: &Answer) -> Option<SafeCode> {
    if is_repeated(answer) {
        return SafeCode::read(OLD_FAULT);
    }
    let refusal: Refusal = serde_json::from_slice(&answer.body).ok()?;
    let code = refusal.error.decline_code.or(refusal.error.code)?;
    SafeCode::read(&code)
}

/// 409: another request with the same key is still being worked on.
fn kind(answer: &Answer) -> FaultKind {
    match answer.status {
        409 => FaultKind::RateLimited,
        status => kind_of(status),
    }
}

fn changed(step: Step) -> ServiceFault {
    ServiceFault {
        service: Service::Stripe,
        step,
        kind: FaultKind::ChangedFormat,
        status: None,
        code: None,
        retry_after: None,
    }
}

/// Without what Stripe answers here nobody can fill in a card, so one that we never heard of takes no
/// money. A saved card and a reader need nobody, so there it could be paid twice.
fn may_be_made_twice(how: &PayHow) -> bool {
    match how {
        PayHow::Form { .. } | PayHow::FormAndKeep { .. } | PayHow::Here { .. } => true,
        PayHow::Saved { .. } | PayHow::Reader => false,
    }
}

/// How long before and after the first try a lost payment is looked for.
const CLOCKS_DIFFER: SignedDuration = SignedDuration::from_mins(5);
const TRIED_FOR: SignedDuration = SignedDuration::from_hours(3);
const PAGE: &str = "100";
/// A guard against a list that never ends.
const MOST_PAGES: u8 = 100;

impl StripeAccounts {
    pub fn new(outside: Outside) -> Self {
        let profile = Profile {
            read_kind: kind,
            read_code: code,
            ..Profile::of(Service::Stripe)
        };
        Self {
            client: ServiceClient::new(outside, profile),
            address: Url::fixed(LIVE),
        }
    }
}

impl PaymentAccounts for StripeAccounts {
    fn open(&self, access: AccountAccess) -> Rc<dyn Payments> {
        Rc::new(Stripe {
            client: self.client.clone(),
            address: self.address.clone(),
            access,
        })
    }
}

impl Stripe {
    fn request(&self, method: Method, url: Url) -> Request {
        let key = Secret::new(format!("Bearer {}", self.access.key.reveal()));
        Request::new(method, url)
            .header("authorization", HeaderText::Secret(key))
            .header("stripe-version", HeaderText::Plain(VERSION.to_owned()))
    }

    fn intents(&self) -> Url {
        self.address.clone().step("payment_intents")
    }

    /// For what does no harm when it is there twice. A fault that Stripe only repeats for this key does
    /// not stand in its way, because then it goes out once more under another key.
    async fn make_harmless<T: DeserializeOwned>(
        &self,
        step: Step,
        request: Request,
        key: &str,
    ) -> Written<T> {
        let send = |key: String| {
            let resend = Resend::WithKey(IdempotencyKey(key));
            self.client.write(step, request.clone(), resend)
        };
        let made = send(key.to_owned()).await;
        match &made {
            Written::Maybe(fault) | Written::Not(fault) if fault.is_old() => {
                let now = self.client.now().as_millisecond();
                send(format!("{key}-{now}")).await
            }
            Written::Done(_) | Written::Maybe(_) | Written::Not(_) => made,
        }
    }

    async fn create(&self, ask: &PaymentAsk) -> Written<Intent> {
        let amount = ask.money.amount.get().to_string();
        let currency = ask.money.currency.to_string().to_ascii_lowercase();
        let mut form = vec![
            ("amount", amount.as_str()),
            ("currency", currency.as_str()),
            (OUR_PAYMENT, ask.payment.as_str()),
        ];
        match &ask.how {
            PayHow::Form { customer } => {
                form.push(("automatic_payment_methods[enabled]", "true"));
                form.extend(customer.iter().map(|id| ("customer", id.as_str())));
            }
            // What is kept has to be a card, so nothing else can be filled in.
            PayHow::FormAndKeep { customer } => form.extend([
                (ONLY_KINDS, "card"),
                ("customer", customer.as_str()),
                ("setup_future_usage", "off_session"),
            ]),
            PayHow::Saved { customer, method } => form.extend([
                ("customer", customer.as_str()),
                ("payment_method", method.as_str()),
                (ONLY_KINDS, "card"),
            ]),
            PayHow::Here { customer, keeps } => {
                // With `manual`, only our secret key can confirm it, each time.
                form.extend([(ONLY_KINDS, "card"), ("confirmation_method", "manual")]);
                form.extend(customer.iter().map(|id| ("customer", id.as_str())));
                form.extend(keeps.then_some(("setup_future_usage", "off_session")));
            }
            PayHow::Reader => form.push((ONLY_KINDS, "card_present")),
        }
        let request = self.request(Method::Post, self.intents()).form(&form);
        let key = ask.payment.as_str();
        if may_be_made_twice(&ask.how) {
            return self.make_harmless(CREATE, request, key).await;
        }
        let resend = Resend::WithKey(IdempotencyKey(key.to_owned()));
        self.client.write(CREATE, request, resend).await
    }

    /// Takes the money. This is a step of its own, so that a declined payment has a number by which
    /// it can be cancelled.
    async fn confirm(
        &self,
        payment: &ProviderPayment,
        key: String,
        form: &[(&str, &str)],
    ) -> Written<PaymentSeen> {
        let url = self.intents().step(payment.as_str()).step("confirm");
        let request = self.request(Method::Post, url).form(form);
        let resend = Resend::WithKey(IdempotencyKey(key));
        let confirmed = self.client.write(CONFIRM, request, resend).await;
        match seen(CONFIRM, confirmed) {
            Written::Not(fault) => self.after_refusal(payment, fault).await,
            other @ (Written::Done(_) | Written::Maybe(_)) => other,
        }
    }

    /// Refuses what a browser may have slipped in: a saved card without its code, or a card to be
    /// kept without a word about it.
    async fn check_typed(
        &self,
        typed: &ConfirmationToken,
        keeps: bool,
    ) -> Result<(), ServiceFault> {
        let url = self.address.clone().step("confirmation_tokens");
        let request = self.request(Method::Get, url.step(typed.as_str()));
        let read: Typed = self.client.read(READ_TYPED, request).await?;
        read.may_be_used(keeps).then_some(()).ok_or(ServiceFault {
            kind: FaultKind::Refused,
            ..changed(READ_TYPED)
        })
    }

    /// What is true after a clear no. Stripe refuses a declined card, and refuses to cancel what
    /// was paid. Both are answers.
    async fn after_refusal(
        &self,
        payment: &ProviderPayment,
        fault: ServiceFault,
    ) -> Written<PaymentSeen> {
        if fault.kind != FaultKind::Refused {
            return Written::Not(fault);
        }
        match self.look(payment).await {
            Ok(seen) => Written::Done(seen),
            Err(fault) => Written::Maybe(fault),
        }
    }
}

fn seen(step: Step, intent: Written<Intent>) -> Written<PaymentSeen> {
    match intent {
        Written::Done(intent) => match intent.seen() {
            Some(seen) => Written::Done(seen),
            None => Written::Maybe(changed(step)),
        },
        Written::Maybe(fault) => Written::Maybe(fault),
        Written::Not(fault) => Written::Not(fault),
    }
}

fn refund_seen(refund: Written<StripeRefund>) -> Written<RefundSeen> {
    match refund {
        Written::Done(refund) => match refund.seen() {
            Some(seen) => Written::Done(seen),
            None => Written::Maybe(changed(REFUND)),
        },
        Written::Maybe(fault) => Written::Maybe(fault),
        Written::Not(fault) => Written::Not(fault),
    }
}

#[async_trait(?Send)]
impl Payments for Stripe {
    async fn try_out(&self) -> Result<(), ServiceFault> {
        self.read_a_little().await
    }

    async fn send_news_to(&self, address: &str, once: &str) -> Written<Secret> {
        self.add_webhook(address, once).await
    }

    async fn start(&self, ask: &PaymentAsk) -> Written<PaymentSeen> {
        let created = match seen(CREATE, self.create(ask).await) {
            Written::Done(created) => created,
            other @ (Written::Maybe(_) | Written::Not(_)) => return other,
        };
        let form = match &ask.how {
            PayHow::Form { .. } | PayHow::FormAndKeep { .. } | PayHow::Here { .. } => {
                return Written::Done(created);
            }
            PayHow::Reader => return Written::Done(readers::not_shown(created)),
            PayHow::Saved { .. } => ("off_session", "true"),
        };
        let key = format!("{}-confirm", ask.payment);
        self.confirm(&created.payment, key, &[form]).await
    }

    async fn take(
        &self,
        ours: &Id<Payment>,
        payment: &ProviderPayment,
        card: &CardHere,
        keeps: bool,
    ) -> Written<PaymentSeen> {
        let form = match card {
            CardHere::Typed(typed) => {
                if let Err(fault) = self.check_typed(typed, keeps).await {
                    return Written::Not(fault);
                }
                vec![("confirmation_token", typed.as_str())]
            }
            // A token says by itself that Stripe's script shows what the bank asks. A card does not.
            CardHere::Saved(method) => vec![
                ("payment_method", method.as_str()),
                ("use_stripe_sdk", "true"),
            ],
        };
        self.confirm(payment, format!("{ours}-confirm"), &form)
            .await
    }

    async fn confirm_again(
        &self,
        ours: &Id<Payment>,
        payment: &ProviderPayment,
        now: Timestamp,
    ) -> Written<PaymentSeen> {
        // Stripe repeats a fault of its own for the same key. A payment can only succeed once, so a
        // new key takes nothing twice.
        let key = format!("{ours}-confirm-again-{}", now.as_second());
        self.confirm(payment, key, &[]).await
    }

    async fn look(&self, payment: &ProviderPayment) -> Result<PaymentSeen, ServiceFault> {
        let url = self.intents().step(payment.as_str());
        let request = self.request(Method::Get, url);
        let intent: Intent = self.client.read(LOOK, request).await?;
        intent.seen().ok_or_else(|| changed(LOOK))
    }

    async fn readers(&self) -> Result<Vec<ReaderSeen>, ServiceFault> {
        self.all_readers().await
    }

    async fn look_at(
        &self,
        reader: &ProviderReader,
        payment: &ProviderPayment,
    ) -> Result<PaymentSeen, ServiceFault> {
        // The reader first: what it has just ended shows in the payment then.
        let is_shown = match self.reader(reader).await {
            Ok(reader) => reader.asks_for(payment),
            // It is gone from the account, or the key may not use it. So it asks for nothing.
            Err(fault) if matches!(fault.kind, FaultKind::Refused | FaultKind::NotFound) => false,
            Err(fault) => return Err(fault),
        };
        let seen = self.look(payment).await?;
        Ok(if is_shown {
            // A bank can refuse a tap and ask for the chip. The reader goes on by itself then, so
            // a refusal counts only once it has let go.
            PaymentSeen {
                decline: None,
                ..seen
            }
        } else if seen.decline.is_some() {
            seen
        } else {
            readers::not_shown(seen)
        })
    }

    async fn show_on(
        &self,
        reader: &ProviderReader,
        ours: &Id<Payment>,
        payment: &ProviderPayment,
    ) -> Written<OnReader> {
        self.put_on_reader(reader, ours, payment).await
    }

    async fn take_off(&self, reader: &ProviderReader, payment: &ProviderPayment) {
        self.clear_reader(reader, payment).await;
    }

    async fn find(
        &self,
        payment: &Id<Payment>,
        first_sent: Timestamp,
    ) -> Result<Option<PaymentSeen>, ServiceFault> {
        let from = first_sent.saturating_sub(CLOCKS_DIFFER);
        let until = first_sent.saturating_add(TRIED_FOR);
        let second = |at: Result<Timestamp, _>| at.map_or(0, Timestamp::as_second).to_string();
        let first_page = self
            .intents()
            .query("limit", PAGE)
            .query("created[gte]", &second(from))
            .query("created[lte]", &second(until));
        let mut url = first_page.clone();
        for _ in 0..MOST_PAGES {
            let request = self.request(Method::Get, url);
            let page: List<Intent> = self.client.read(FIND, request).await?;
            if let Some(found) = page.data.iter().find(|intent| intent.is(payment)) {
                return found.seen().map(Some).ok_or_else(|| changed(FIND));
            }
            match page.data.last() {
                Some(last) if page.has_more => {
                    url = first_page.clone().query("starting_after", &last.id);
                }
                // More to come after nothing is not an answer.
                None if page.has_more => return Err(changed(FIND)),
                Some(_) | None => return Ok(None),
            }
        }
        Err(changed(FIND))
    }

    async fn cancel(&self, payment: &ProviderPayment) -> Written<PaymentSeen> {
        let url = self.intents().step(payment.as_str()).step("cancel");
        let request = self.request(Method::Post, url);
        let cancelled = self.client.write(CANCEL, request, Resend::SameResult).await;
        match seen(CANCEL, cancelled) {
            Written::Not(fault) => self.after_refusal(payment, fault).await,
            other @ (Written::Done(_) | Written::Maybe(_)) => other,
        }
    }

    async fn refund(&self, ask: &RefundAsk) -> Written<RefundSeen> {
        let amount = ask.amount.get().to_string();
        let url = self.address.clone().step("refunds");
        let request = self.request(Method::Post, url).form(&[
            ("payment_intent", ask.payment.as_str()),
            ("amount", &amount),
            (OUR_REFUND, ask.refund.as_str()),
        ]);
        let key = IdempotencyKey(ask.refund.as_str().to_owned());
        let answer = self.client.write(REFUND, request, Resend::WithKey(key));
        refund_seen(answer.await)
    }

    async fn refunds_of(&self, payment: &ProviderPayment) -> Result<Vec<RefundSeen>, ServiceFault> {
        let url = self.address.clone().step("refunds");
        let url = url
            .query("limit", PAGE)
            .query("payment_intent", payment.as_str());
        let request = self.request(Method::Get, url);
        let page: List<StripeRefund> = self.client.read(LIST_REFUNDS, request).await?;
        let seen = page.data.into_iter().map(StripeRefund::seen);
        let seen: Option<Vec<_>> = seen.collect();
        // Nobody pays one payment back in more than a hundred parts.
        seen.filter(|_| !page.has_more)
            .ok_or_else(|| changed(LIST_REFUNDS))
    }

    async fn look_refund(&self, refund: &ProviderRefund) -> Result<RefundSeen, ServiceFault> {
        let url = self.address.clone().step("refunds").step(refund.as_str());
        let request = self.request(Method::Get, url);
        let refund: StripeRefund = self.client.read(LOOK_REFUND, request).await?;
        refund.seen().ok_or_else(|| changed(LOOK_REFUND))
    }

    async fn customer(&self, person: &Id<Person>, once: &str) -> Written<ProviderCustomer> {
        self.make_customer(person, once).await
    }

    async fn save_method(&self, customer: &ProviderCustomer) -> Written<Secret> {
        self.open_card_form(customer).await
    }

    async fn methods(&self, customer: &ProviderCustomer) -> Result<Vec<MethodSeen>, ServiceFault> {
        self.saved_methods(customer).await
    }

    async fn remove_method(&self, method: &ProviderMethod) -> Written<()> {
        self.detach(method).await
    }

    async fn remove_customer(&self, customer: &ProviderCustomer) -> Written<()> {
        self.remove_customer(customer).await
    }

    async fn moves(&self, ask: &MovesAsk) -> Result<MovesPage, ServiceFault> {
        self.balance_lines(ask).await
    }

    fn read_notice(
        &self,
        signature: &str,
        body: &[u8],
        now: Timestamp,
    ) -> Result<PaymentNotice, NotGenuine> {
        let secret = self.access.news_secret.as_ref().ok_or(NotGenuine)?;
        notice::read(secret, signature, body, now)
    }
}

#[cfg(test)]
mod tests;
