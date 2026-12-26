//! The card readers on the counters. Stripe tells them what to ask for, so nothing has to run beside
//! them.

use openmind_core::id::{Id, Payment};
use openmind_core::payment::Shown;
use openmind_ports::http::Method;
use openmind_ports::payments::{
    OnReader, PaymentSeen, Payments, ProviderPayment, ProviderReader, ReaderSeen, WaitsFor,
};
use openmind_ports::service::{
    FaultKind, IdempotencyKey, Resend, SafeCode, ServiceFault, Step, Written,
};
use serde::Deserialize;

use super::wire::List;
use super::{PAGE, Stripe, changed};

const LIST: Step = Step("stripe.list_readers");
const LOOK: Step = Step("stripe.look_reader");
const SHOW: Step = Step("stripe.show_on_reader");
const TAKE_OFF: Step = Step("stripe.clear_reader");

/// It did not answer. If it shows the payment after all, that is cancelled and takes no money.
const OFF: [&str; 2] = ["terminal_reader_offline", "terminal_reader_timeout"];
const BUSY: &str = "terminal_reader_busy";

#[derive(Deserialize)]
pub struct Reader {
    id: String,
    label: Option<String>,
    serial_number: Option<String>,
    status: Option<String>,
    action: Option<Action>,
}

/// The last thing it was told to do.
#[derive(Deserialize)]
struct Action {
    status: String,
    process_payment_intent: Option<Processed>,
}

#[derive(Deserialize)]
struct Processed {
    payment_intent: String,
}

impl Reader {
    fn is_online(&self) -> bool {
        self.status.as_deref() == Some("online")
    }

    fn at_work(&self) -> Option<&Action> {
        self.action
            .as_ref()
            .filter(|action| action.status == "in_progress")
    }

    /// The payment that it asks a card for.
    fn payment(&self) -> Option<&str> {
        let processed = self.at_work()?.process_payment_intent.as_ref()?;
        Some(&processed.payment_intent)
    }

    pub fn asks_for(&self, payment: &ProviderPayment) -> bool {
        self.payment() == Some(payment.as_str())
    }

    fn seen(self) -> Option<ReaderSeen> {
        let is_online = self.is_online();
        let name = [self.label, self.serial_number].into_iter().flatten();
        let mut name = name.filter(|name| !name.trim().is_empty());
        Some(ReaderSeen {
            reader: self.id.parse().ok()?,
            name: name.next().unwrap_or(self.id),
            is_online,
        })
    }
}

/// No reader asks for a card for it.
pub fn not_shown(seen: PaymentSeen) -> PaymentSeen {
    let waits_for = seen.waits_for.map(|waits| match waits {
        WaitsFor::Card => WaitsFor::Reader,
        WaitsFor::Bank | WaitsFor::Us | WaitsFor::Reader => waits,
    });
    PaymentSeen { waits_for, ..seen }
}

/// A key without the right to use readers still takes cards in every other way.
fn of_reader(fault: ServiceFault) -> ServiceFault {
    if fault.status == Some(403) {
        ServiceFault {
            kind: FaultKind::Refused,
            ..fault
        }
    } else {
        fault
    }
}

fn answer(shown: Written<Reader>) -> Written<OnReader> {
    let fault = match shown {
        Written::Done(_) => return Written::Done(OnReader::Shown),
        Written::Maybe(fault) => return Written::Maybe(fault),
        Written::Not(fault) => fault,
    };
    match fault.code.as_ref().map(SafeCode::as_str) {
        Some(code) if OFF.contains(&code) => Written::Done(OnReader::Off),
        Some(BUSY) => Written::Done(OnReader::Busy),
        Some(_) | None => Written::Not(of_reader(fault)),
    }
}

impl Stripe {
    pub(super) async fn all_readers(&self) -> Result<Vec<ReaderSeen>, ServiceFault> {
        let url = self.address.clone().step("terminal").step("readers");
        let request = self.request(Method::Get, url.query("limit", PAGE));
        let page: Result<List<Reader>, _> = self.client.read(LIST, request).await;
        let page = page.map_err(of_reader)?;
        // No merchant has more than a hundred. If one does, the newest are shown.
        let seen = page.data.into_iter().map(Reader::seen);
        seen.collect::<Option<_>>().ok_or_else(|| changed(LIST))
    }

    pub(super) async fn reader(&self, reader: &ProviderReader) -> Result<Reader, ServiceFault> {
        let url = self.address.clone().step("terminal").step("readers");
        let request = self.request(Method::Get, url.step(reader.as_str()));
        self.client.read(LOOK, request).await.map_err(of_reader)
    }

    pub(super) async fn put_on_reader(
        &self,
        reader: &ProviderReader,
        ours: &Id<Payment>,
        payment: &ProviderPayment,
    ) -> Written<OnReader> {
        let before = match self.reader(reader).await {
            Ok(before) => before,
            Err(fault) => return Written::Not(fault),
        };
        if before.asks_for(payment) {
            return Written::Done(OnReader::Shown);
        }
        // Whether it is on is not asked before: Stripe advises against it, and says so by itself.
        if before.at_work().is_some() && !self.frees(reader, &before).await {
            return Written::Done(OnReader::Busy);
        }
        let url = self.address.clone().step("terminal").step("readers");
        let url = url.step(reader.as_str()).step("process_payment_intent");
        // A tip is part of the sale, and was asked for before.
        let request = self.request(Method::Post, url).form(&[
            ("payment_intent", payment.as_str()),
            ("process_config[skip_tipping]", "true"),
            ("process_config[enable_customer_cancellation]", "true"),
        ]);
        let key = Resend::WithKey(IdempotencyKey(format!("{ours}-reader")));
        answer(self.client.write(SHOW, request, key).await)
    }

    /// Takes off a payment of ours that is over, such as when the reader could not be cleared then.
    /// What another program shows there stays. Whether the reader is free now.
    async fn frees(&self, reader: &ProviderReader, now: &Reader) -> bool {
        let Some(payment) = now.payment().and_then(|id| id.parse().ok()) else {
            return false;
        };
        let is_over = self.look(&payment).await.is_ok_and(|seen| {
            seen.ours.is_some() && matches!(seen.shown, Shown::Succeeded | Shown::Closed(_))
        });
        if is_over {
            self.clear_reader(reader, &payment).await;
        }
        is_over
    }

    pub(super) async fn clear_reader(&self, reader: &ProviderReader, payment: &ProviderPayment) {
        let now = self.reader(reader).await;
        if !now.is_ok_and(|now| now.asks_for(payment)) {
            return;
        }
        let url = self.address.clone().step("terminal").step("readers");
        let url = url.step(reader.as_str()).step("cancel_action");
        let request = self.request(Method::Post, url);
        // Twice would take off what came after it. The client tells our logs of a fault.
        let cleared = self.client.write(TAKE_OFF, request, Resend::Never).await;
        match cleared {
            Written::Done(Reader { .. }) | Written::Maybe(_) | Written::Not(_) => {}
        }
    }
}
