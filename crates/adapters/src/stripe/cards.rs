//! People and their saved cards at Stripe.

use openmind_core::id::{Id, Person};
use openmind_core::secret::Secret;
use openmind_ports::http::Method;
use openmind_ports::payments::{MethodKind, MethodSeen, ProviderCustomer, ProviderMethod};
use openmind_ports::service::{FaultKind, IdempotencyKey, Resend, ServiceFault, Step, Written};
use serde::Deserialize;
use serde::de::IgnoredAny;

use super::wire::List;
use super::{ONLY_KINDS, PAGE, Stripe, changed};

const CUSTOMER: Step = Step("stripe.create_customer");
const REMOVE_CUSTOMER: Step = Step("stripe.remove_customer");
const SAVE: Step = Step("stripe.save_method");
const METHODS: Step = Step("stripe.list_methods");
const DETACH: Step = Step("stripe.remove_method");
const LOOK: Step = Step("stripe.look_method");
const OUR_PERSON: &str = "metadata[openmind_person]";

#[derive(Deserialize)]
struct Customer {
    id: String,
}

#[derive(Deserialize)]
struct Setup {
    client_secret: Option<String>,
}

#[derive(Deserialize)]
struct Saved {
    id: String,
    /// Whose it is. Nobody's, once it is removed.
    customer: Option<String>,
    card: Option<Card>,
    us_bank_account: Option<Bank>,
}

#[derive(Deserialize)]
struct Card {
    brand: String,
    last4: String,
    exp_month: i8,
    exp_year: i16,
}

#[derive(Deserialize)]
struct Bank {
    bank_name: Option<String>,
    last4: Option<String>,
}

impl Saved {
    /// `None` for a kind that a later payment cannot use, such as a wallet of another country.
    fn seen(self) -> Option<MethodSeen> {
        let method = self.id.parse().ok()?;
        match (self.card, self.us_bank_account) {
            (Some(card), _) => Some(MethodSeen {
                method,
                kind: MethodKind::Card {
                    year: card.exp_year,
                    month: card.exp_month,
                },
                brand: card.brand,
                last4: card.last4,
            }),
            (None, Some(bank)) => Some(MethodSeen {
                method,
                kind: MethodKind::Bank,
                brand: bank.bank_name.unwrap_or_default(),
                last4: bank.last4.unwrap_or_default(),
            }),
            (None, None) => None,
        }
    }
}

/// Reads one thing out of an answer, which must be there.
pub fn take<T, U>(
    step: Step,
    written: Written<T>,
    read: impl FnOnce(T) -> Option<U>,
) -> Written<U> {
    match written {
        Written::Done(answer) => match read(answer) {
            Some(found) => Written::Done(found),
            None => Written::Maybe(changed(step)),
        },
        Written::Maybe(fault) => Written::Maybe(fault),
        Written::Not(fault) => Written::Not(fault),
    }
}

impl Stripe {
    /// No name and no address: Stripe gets those from the card form, if it needs them.
    pub(super) async fn make_customer(
        &self,
        person: &Id<Person>,
        once: &str,
    ) -> Written<ProviderCustomer> {
        let url = self.address.clone().step("customers");
        let form = [(OUR_PERSON, person.as_str())];
        let request = self.request(Method::Post, url).form(&form);
        let key = IdempotencyKey(format!("{once}-customer"));
        let made = self
            .client
            .write(CUSTOMER, request, Resend::WithKey(key))
            .await;
        take(CUSTOMER, made, |made: Customer| made.id.parse().ok())
    }

    pub(super) async fn open_card_form(&self, customer: &ProviderCustomer) -> Written<Secret> {
        let url = self.address.clone().step("setup_intents");
        let request = self.request(Method::Post, url).form(&[
            ("customer", customer.as_str()),
            ("usage", "off_session"),
            (ONLY_KINDS, "card"),
        ]);
        // An empty form that nobody fills in does no harm, so a second one does not either.
        let opened = self.client.write(SAVE, request, Resend::SameResult).await;
        take(SAVE, opened, |opened: Setup| {
            opened.client_secret.map(Secret::new)
        })
    }

    /// The newest hundred, which is more than a person can tell apart.
    pub(super) async fn saved_methods(
        &self,
        customer: &ProviderCustomer,
    ) -> Result<Vec<MethodSeen>, ServiceFault> {
        let customers = self.address.clone().step("customers");
        let url = customers.step(customer.as_str()).step("payment_methods");
        let request = self.request(Method::Get, url.query("limit", PAGE));
        let page: List<Saved> = self.client.read(METHODS, request).await?;
        Ok(page.data.into_iter().filter_map(Saved::seen).collect())
    }

    pub(super) async fn detach(&self, method: &ProviderMethod) -> Written<()> {
        let one = self.address.clone().step("payment_methods");
        let one = one.step(method.as_str());
        let request = self.request(Method::Post, one.clone().step("detach"));
        let detached: Written<Saved> = self.client.write(DETACH, request, Resend::SameResult).await;
        match detached {
            Written::Done(_) => Written::Done(()),
            // Stripe refuses to remove it twice. Then it is gone, which is what we want.
            Written::Not(fault) if fault.kind == FaultKind::Refused => {
                let look = self.request(Method::Get, one);
                match self.client.read::<Saved>(LOOK, look).await {
                    Ok(saved) if saved.customer.is_none() => Written::Done(()),
                    Ok(_) => Written::Not(fault),
                    Err(fault) => Written::Maybe(fault),
                }
            }
            Written::Not(fault) => Written::Not(fault),
            Written::Maybe(fault) => Written::Maybe(fault),
        }
    }

    /// A customer that is gone already is what we wanted.
    pub(super) async fn remove_customer(&self, customer: &ProviderCustomer) -> Written<()> {
        let url = self
            .address
            .clone()
            .step("customers")
            .step(customer.as_str());
        let request = self.request(Method::Delete, url);
        let gone: Written<IgnoredAny> = self
            .client
            .write(REMOVE_CUSTOMER, request, Resend::SameResult)
            .await;
        match gone {
            Written::Done(_) => Written::Done(()),
            Written::Maybe(fault) | Written::Not(fault) if fault.kind == FaultKind::NotFound => {
                Written::Done(())
            }
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }
}
