//! What an action needs to know from elsewhere. It is asked before the change begins, because a
//! transaction waits for nothing.

use openmind_contract::agents::{AllowAgent, GetAccessAsked};
use openmind_contract::card_accounts::ConnectCardAccount;
use openmind_contract::checkout::{CheckCheckout, GetCardForm};
use openmind_contract::outside::FinishOutsideSignIn;
use openmind_ports::outside_sign_in::OutsideSignIn;
use openmind_ports::payments::PaymentAccounts;
use openmind_ports::programs::Programs;
use openmind_ports::repos::Store;

use crate::action::{Ask, Command, Query, Said, Stop};
use crate::actions::{Failed, Input};
use crate::agents::describe;
use crate::card_accounts::try_keys;
use crate::checkout::glimpse;
use crate::run::{failed, read};
use crate::sign_in::identify;

#[derive(Clone, Copy)]
pub struct Services<'a> {
    pub sign_in: &'a dyn OutsideSignIn,
    pub programs: &'a dyn Programs,
    pub accounts: &'a dyn PaymentAccounts,
}

impl std::fmt::Debug for Services<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Services")
    }
}

/// The answer goes into [`Ask::outside`]. `None` for most actions, which need nothing.
pub async fn before(
    services: Services<'_>,
    store: &dyn Store,
    ask: &Ask<'_>,
    asked: (&str, &str),
) -> Result<Option<Said>, Failed> {
    let said = said(services, store, ask, asked).await;
    said.map_err(|stop| failed(stop, ask))
}

async fn said(
    services: Services<'_>,
    store: &dyn Store,
    ask: &Ask<'_>,
    (path, input): (&str, &str),
) -> Result<Option<Said>, Stop> {
    if path == FinishOutsideSignIn::FACTS.path {
        let identity = identify(services.sign_in, store, ask, input).await?;
        Ok(Some(Said::Identity(identity)))
    } else if path == GetAccessAsked::FACTS.path {
        describe(services.programs, &read(Input::Pairs(input))?, ask).await
    } else if path == AllowAgent::FACTS.path {
        let allow: AllowAgent = read(Input::Json(input))?;
        describe(services.programs, &allow.asked, ask).await
    } else {
        said_of_cards(services.accounts, store, ask, (path, input)).await
    }
}

async fn said_of_cards(
    accounts: &dyn PaymentAccounts,
    store: &dyn Store,
    ask: &Ask<'_>,
    (path, input): (&str, &str),
) -> Result<Option<Said>, Stop> {
    if path == ConnectCardAccount::FACTS.path {
        let wanted = read(Input::Json(input))?;
        try_keys(accounts, &wanted, ask).await.map(Some)
    } else if path == CheckCheckout::FACTS.path {
        let check: CheckCheckout = read(Input::Json(input))?;
        glimpse(accounts, store, &check.order_id, ask).await
    } else if path == GetCardForm::FACTS.path {
        let form: GetCardForm = read(Input::Pairs(input))?;
        glimpse(accounts, store, &form.order_id, ask).await
    } else {
        Ok(None)
    }
}
