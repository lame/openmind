//! What an action needs to know from elsewhere. It is asked before the change begins, because a
//! transaction waits for nothing.

use openmind_contract::agents::{AllowAgent, GetAccessAsked};
use openmind_contract::card_accounts::ConnectCardAccount;
use openmind_contract::card_readers::{CheckReader, GetCardReaders, PlaceCardReader};
use openmind_contract::checkout::{CheckCheckout, GetCardForm};
use openmind_contract::imports::ConnectOldSystem;
use openmind_contract::linked::{ConnectWithKey, FinishConnection};
use openmind_contract::outside::FinishOutsideSignIn;
use openmind_contract::payment_box::{GoOnInBox, PayInBox};
use openmind_contract::saved_cards::{CheckMyCards, GetSaveCardForm};
use openmind_contract::texts::{CheckTexts, ConnectTexts};
use openmind_ports::linked::OutsideApps;
use openmind_ports::old_system::OldSystems;
use openmind_ports::outside_sign_in::OutsideSignIn;
use openmind_ports::payments::PaymentAccounts;
use openmind_ports::programs::Programs;
use openmind_ports::repos::{Repos, Store};
use openmind_ports::robots::RobotChecks;
use openmind_ports::rooms::RoomHosts;
use openmind_ports::texts::Texting;
use openmind_ports::videos::VideoHosts;

use crate::action::{Ask, Command, Query, Said, Stop};
use crate::actions::{Failed, Input};
use crate::agents::describe;
use crate::card_accounts::try_keys;
use crate::card_readers::seen;
use crate::checkout::in_box::{self, ShowBox};
use crate::checkout::{glimpse, glimpse_of, robots};
use crate::imports::direct;
use crate::linked;
use crate::online;
use crate::run::{failed, read};
use crate::sales::own;
use crate::saved_cards::{cards_at, form_for};
use crate::sign_in::identify;
use crate::texts;
use crate::videos;

#[derive(Clone, Copy)]
pub struct Services<'a> {
    pub sign_in: &'a dyn OutsideSignIn,
    pub programs: &'a dyn Programs,
    pub accounts: &'a dyn PaymentAccounts,
    pub apps: &'a dyn OutsideApps,
    pub old_systems: &'a dyn OldSystems,
    pub texting: &'a dyn Texting,
    pub videos: &'a dyn VideoHosts,
    pub rooms: &'a dyn RoomHosts,
    pub robots: &'a dyn RobotChecks,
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
        match said_of_texts(services.texting, store, ask, (path, input)).await? {
            Some(said) => Ok(Some(said)),
            None => said_of_apps(services, store, ask, (path, input)).await,
        }
    }
}

async fn said_of_texts(
    texting: &dyn Texting,
    store: &dyn Store,
    ask: &Ask<'_>,
    (path, input): (&str, &str),
) -> Result<Option<Said>, Stop> {
    if path == ConnectTexts::FACTS.path {
        let wanted = read(Input::Json(input))?;
        texts::accounts::try_keys(texting, store, &wanted, ask)
            .await
            .map(Some)
    } else if path == CheckTexts::FACTS.path {
        let wanted = read(Input::Json(input))?;
        texts::accounts::look(texting, store, &wanted, ask).await
    } else {
        Ok(None)
    }
}

async fn said_of_apps(
    services: Services<'_>,
    store: &dyn Store,
    ask: &Ask<'_>,
    (path, input): (&str, &str),
) -> Result<Option<Said>, Stop> {
    if path == FinishConnection::FACTS.path {
        let granted = linked::exchange(services.apps, store, ask, input).await?;
        Ok(Some(granted))
    } else if path == ConnectWithKey::FACTS.path {
        let granted = linked::try_key(services.apps, store, ask, input).await?;
        Ok(Some(granted))
    } else if path == ConnectOldSystem::FACTS.path {
        let wanted = read(Input::Json(input))?;
        let access = direct::try_out(services.old_systems, store, &wanted, ask).await?;
        Ok(Some(access))
    } else {
        said_online(services, store, ask, (path, input)).await
    }
}

/// Of a service that keeps videos or live rooms.
async fn said_online(
    services: Services<'_>,
    store: &dyn Store,
    ask: &Ask<'_>,
    asked: (&str, &str),
) -> Result<Option<Said>, Stop> {
    if let Some(said) = videos::asking::said(services.videos, store, ask, asked).await? {
        return Ok(Some(said));
    }
    match online::entry::said(services.rooms, store, ask, asked).await? {
        Some(said) => Ok(Some(said)),
        None => said_in_shop(services, store, ask, asked).await,
    }
}

async fn said_in_shop(
    services: Services<'_>,
    store: &dyn Store,
    ask: &Ask<'_>,
    (path, input): (&str, &str),
) -> Result<Option<Said>, Stop> {
    if path == PayInBox::FACTS.path {
        robots::said(services.robots, store, &read(Input::Json(input))?, ask).await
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
    } else if [ShowBox::FACTS.path, GoOnInBox::FACTS.path].contains(&path) {
        glimpse_of(accounts, store, ask, &|repos| in_box::order(repos, ask)).await
    } else if path == GetCardForm::FACTS.path {
        let form: GetCardForm = read(Input::Pairs(input))?;
        glimpse(accounts, store, &form.order_id, ask).await
    } else {
        said_of_saved_cards(accounts, store, ask, (path, input)).await
    }
}

async fn said_of_saved_cards(
    accounts: &dyn PaymentAccounts,
    store: &dyn Store,
    ask: &Ask<'_>,
    (path, input): (&str, &str),
) -> Result<Option<Said>, Stop> {
    if path == GetSaveCardForm::FACTS.path {
        let form: GetSaveCardForm = read(Input::Pairs(input))?;
        form_for(accounts, store, &form.studio_id, ask)
            .await
            .map(Some)
    } else if path == CheckMyCards::FACTS.path {
        let check: CheckMyCards = read(Input::Json(input))?;
        cards_at(accounts, store, &check.studio_id, ask)
            .await
            .map(Some)
    } else {
        said_of_readers(accounts, store, ask, (path, input)).await
    }
}

async fn said_of_readers(
    accounts: &dyn PaymentAccounts,
    store: &dyn Store,
    ask: &Ask<'_>,
    (path, input): (&str, &str),
) -> Result<Option<Said>, Stop> {
    let merchant = if path == CheckReader::FACTS.path {
        let check: CheckReader = read(Input::Json(input))?;
        let order = |repos: &dyn Repos| own(&check.order_id, repos, ask);
        return glimpse_of(accounts, store, ask, &order).await;
    } else if path == GetCardReaders::FACTS.path {
        let get: GetCardReaders = read(Input::Pairs(input))?;
        get.merchant_id
    } else if path == PlaceCardReader::FACTS.path {
        let place: PlaceCardReader = read(Input::Json(input))?;
        place.merchant_id
    } else {
        return Ok(None);
    };
    seen(accounts, store, &merchant, ask).await.map(Some)
}
