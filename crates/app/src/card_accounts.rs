//! The account at Stripe that takes the cards of each merchant. The studio is the seller, so the
//! account is its own.

use std::rc::Rc;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::card_accounts::{
    CardAccount, CardAccounts, ConnectCardAccount, DisconnectCardAccount, MerchantCards,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::card_account::{AccountKeys, AccountState, WrongKeys};
use openmind_core::id::{Connection, Id, Merchant};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::payments::{AccountAccess, PaymentAccounts, Payments};
use openmind_ports::repos::connections::AccountRow;
use openmind_ports::repos::saved_cards::Payer;
use openmind_ports::repos::{DomainEvent, Ending, Repos};
use openmind_ports::service::{FaultKind, Written};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Said, Stop};
use crate::checkout::{balance, give_back, settle};
use crate::effects::Outside;
use crate::run::require;
use crate::saved_cards::plan_to_read;

/// Until then we ask Stripe to send us its news. Without them payments go through all the same.
const ASKS_FOR_NEWS: SignedDuration = SignedDuration::from_hours(12);
/// Of so many people we ask again which cards they have, when a key is new.
const LOOKED_UP: u32 = 200;

pub fn manages() -> Need {
    Need::Can(Permission::ConnectionsEdit, Scope::Company)
}

/// What is sealed in the row.
#[derive(Serialize, Deserialize)]
struct Kept {
    key: Token,
    news_secret: Option<Token>,
}

fn seal(
    id: &Id<Connection>,
    access: &AccountAccess,
    root: &RootKey,
    random: [u8; 24],
) -> Result<String, DbFault> {
    let kept = Kept {
        key: Token(access.key.clone()),
        news_secret: access.news_secret.clone().map(Token),
    };
    let kept = serde_json::to_string(&kept).map_err(|_| DbFault::TooLarge)?;
    root.seal(
        Purpose::ServiceSecret,
        id.as_str(),
        &Secret::new(kept),
        random,
    )
    .map_err(|_| DbFault::TooLarge)
}

/// `None` for an account that was removed.
fn unseal(row: &AccountRow, root: &RootKey) -> Result<Option<AccountAccess>, DbFault> {
    let Some(sealed) = &row.sealed else {
        return Ok(None);
    };
    let kept = root.open(Purpose::ServiceSecret, row.id.as_str(), sealed);
    let kept: Option<Kept> = kept
        .ok()
        .and_then(|kept| serde_json::from_str(kept.reveal()).ok());
    let kept = kept.ok_or(DbFault::Corrupt {
        column: "credentials_sealed",
    })?;
    Ok(Some(AccountAccess {
        key: kept.key.0,
        news_secret: kept.news_secret.map(|secret| secret.0),
    }))
}

/// The account of a merchant, whatever state it is in.
pub fn account_of(
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
) -> Result<Option<AccountRow>, DbFault> {
    let mut accounts = repos.connections().card_accounts()?.into_iter();
    Ok(accounts.find(|row| row.merchant == *merchant))
}

pub fn takes_cards(merchant: &Id<Merchant>, repos: &dyn Repos) -> Result<bool, DbFault> {
    Ok(account_of(merchant, repos)?.is_some_and(|account| account.state.takes_cards()))
}

/// Opens the account, if we still have the key.
pub fn open(
    row: &AccountRow,
    root: &RootKey,
    accounts: &dyn PaymentAccounts,
) -> Result<Option<Rc<dyn Payments>>, DbFault> {
    Ok(unseal(row, root)?.map(|access| accounts.open(access)))
}

/// Reads the keys and tries them at Stripe, for someone who may connect an account.
pub async fn try_keys(
    accounts: &dyn PaymentAccounts,
    wanted: &ConnectCardAccount,
    ask: &Ask<'_>,
) -> Result<Said, Stop> {
    require(ask.actor, &wanted.needs())?;
    let keys = AccountKeys::read(&wanted.secret_key.0, &wanted.public_key);
    let keys = keys.map_err(|wrong| match wrong {
        WrongKeys::Secret => Refusal::wrong("secret_key"),
        WrongKeys::Public => Refusal::wrong("public_key"),
    })?;
    let account = accounts.open(AccountAccess {
        key: keys.secret.clone(),
        news_secret: None,
    });
    match account.try_out().await {
        Ok(()) => Ok(Said::CardAccount(keys)),
        Err(fault) => Err(match fault.kind {
            FaultKind::SignIn => Refusal::wrong("secret_key").into(),
            FaultKind::RateLimited
            | FaultKind::Down
            | FaultKind::Refused
            | FaultKind::NotFound
            | FaultKind::ChangedFormat => ProblemCode::ServiceUnavailable.into(),
        }),
    }
}

fn moved(row: &AccountRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let event = DomainEvent::CardAccountMoved {
        merchant: row.merchant.clone(),
        to: row.state,
    };
    repos.events().add(&event, ask.actor, ask.now)
}

fn shown(row: &AccountRow) -> CardAccount {
    CardAccount {
        connection_id: row.id.clone(),
        state: row.state,
        money: row.public.money(),
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListCardAccounts {}

impl Query for ListCardAccounts {
    type Answer = CardAccounts;
    const FACTS: Facts = Facts {
        name: "list_card_accounts",
        path: "/api/v1/card-accounts",
        title: "Accounts that take cards",
        description: "Which account at Stripe takes the cards of each merchant, and whether it works. No key is ever shown.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<CardAccounts, Stop> {
        let accounts = repos.connections().card_accounts()?;
        let merchants = repos.books().merchants()?.into_iter();
        let items = merchants.map(|merchant| MerchantCards {
            account: accounts
                .iter()
                .find(|row| row.merchant == merchant.id)
                .map(shown),
            merchant_id: merchant.id,
            merchant_name: merchant.name,
        });
        Ok(CardAccounts {
            items: items.collect(),
        })
    }
}

/// The row with the new keys. The news come to the same address as before.
fn with_keys(
    merchant: &Id<Merchant>,
    keys: &AccountKeys,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<AccountRow, Stop> {
    let before = account_of(merchant, repos)?;
    // Payments that are still open can only be found in the account they were made in.
    if before
        .as_ref()
        .is_some_and(|row| !row.public.is_of_the_account_of(&keys.public))
    {
        return Err(ProblemCode::AlreadyThere.into());
    }
    let news_secret = match &before {
        Some(row) => unseal(row, &ask.secrets.root)?.and_then(|access| access.news_secret),
        None => None,
    };
    let state = if news_secret.is_some() {
        AccountState::Working
    } else {
        AccountState::Connecting
    };
    let id = before.map_or_else(|| ask.new_id(), |row| Ok(row.id))?;
    let access = AccountAccess {
        key: keys.secret.clone(),
        news_secret,
    };
    Ok(AccountRow {
        sealed: Some(seal(&id, &access, &ask.secrets.root, ask.random())?),
        id,
        merchant: merchant.clone(),
        public: keys.public.clone(),
        state,
    })
}

/// The made-up provider takes every key, also a real one, and then the box would ask for real cards.
fn not_in_try_out(repos: &dyn Repos) -> Result<(), Stop> {
    if repos.try_out().is_one()? {
        return Err(ProblemCode::NotInTryOut.into());
    }
    Ok(())
}

/// The account of a try-out studio, at the made-up provider. Its payment box knows the public key.
pub(crate) fn made_up(
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let secret = Secret::new("rk_test_try_out_studio".to_owned());
    let keys = AccountKeys::read(&secret, "pk_test_try_out_studio");
    let keys = keys.map_err(|_| DbFault::Corrupt {
        column: "public_key",
    })?;
    let id = ask.new_id()?;
    let access = AccountAccess {
        key: keys.secret,
        news_secret: None,
    };
    let row = AccountRow {
        sealed: Some(seal(&id, &access, &ask.secrets.root, ask.random())?),
        id,
        merchant: merchant.clone(),
        public: keys.public,
        // It sends no news. We look by ourselves, as we do when news get lost.
        state: AccountState::Working,
    };
    repos.connections().keep_card_account(&row, ask.now)?;
    balance::begin(&row.id, None, repos, ask)
}

fn ask_for_news(row: &AccountRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let id = ask.new_id()?;
    let effect = NewEffect {
        once_key: format!("set-up-cards:{id}"),
        lane: format!("card-account:{}", row.id),
        id,
        effect: Effect::SetUpCardAccount {
            connection: row.id.clone(),
            address: format!("{}/hooks/{}", ask.origin, row.id),
            also_with_secret: false,
        },
        merchant: None,
        run_after: ask.now,
        give_up_at: after(ask.now, ASKS_FOR_NEWS),
    };
    repos.effects().add(&effect, ask.now)
}

/// A card may have been saved while the key did not work, and then we never read of it.
fn look_for_cards(
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    for person in repos.saved_cards().without_card(merchant, LOOKED_UP)? {
        let merchant = merchant.clone();
        plan_to_read(&Payer { person, merchant }, ask.now, repos, ask)?;
    }
    Ok(())
}

impl Command for ConnectCardAccount {
    type Done = CardAccount;
    const FACTS: Facts = Facts {
        name: "connect_card_account",
        path: "/api/v1/card-accounts/connect",
        title: "Connect an account that takes cards",
        description: "Keeps the keys of a merchant's own Stripe account, after they were tried there. The secret one is sealed and never shown again.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            merchant_id: Id::example(1),
            secret_key: Token(Secret::new("rk_test_from_stripe".to_owned())),
            public_key: "pk_test_from_stripe".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CardAccount, Stop> {
        not_in_try_out(repos)?;
        let Some(Said::CardAccount(keys)) = ask.outside else {
            return Err(ProblemCode::ServiceUnavailable.into());
        };
        let mut merchants = repos.books().merchants()?.into_iter();
        if !merchants.any(|one| one.id == self.merchant_id) {
            return Err(ProblemCode::NotFound.into());
        }
        let is_same = |row: &AccountRow| row.public.is_of_the_account_of(&keys.public);
        // Each merchant would have all of its money in the books.
        let mut others = repos.connections().card_accounts()?.into_iter();
        if others.any(|row| row.merchant != self.merchant_id && is_same(&row)) {
            return Err(ProblemCode::AlreadyThere.into());
        }
        let before = repos.connections().card_accounts_of(&self.merchant_id)?;
        if before.first().is_some_and(|last| !is_same(last)) {
            repos.saved_cards().forget_all(&self.merchant_id)?;
            let readers = repos.card_readers();
            readers.remove_all(&self.merchant_id, ask.now)?;
        }
        let same = before.iter().find(|row| is_same(row));
        let row = with_keys(&self.merchant_id, keys, repos, ask)?;
        repos.connections().keep_card_account(&row, ask.now)?;
        balance::begin(&row.id, same.map(|same| &same.id), repos, ask)?;
        if row.state == AccountState::Connecting {
            ask_for_news(&row, repos, ask)?;
        }
        give_back::go_on(&row.merchant, repos, ask)?;
        look_for_cards(&row.merchant, repos, ask)?;
        moved(&row, repos, ask)?;
        Ok(shown(&row))
    }
}

impl Command for DisconnectCardAccount {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "disconnect_card_account",
        path: "/api/v1/card-accounts/disconnect",
        title: "Disconnect an account that takes cards",
        description: "Forgets the keys of a merchant's Stripe account. Nobody can pay by card then. The account, its money and the address that its news go to stay as they are at Stripe. While a payment or a refund is under way, it is refused, unless `even_if_open` says that the key will never work again.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            connection_id: Id::example(1),
            even_if_open: false,
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        not_in_try_out(repos)?;
        let row = repos.connections().card_account(&self.connection_id)?;
        let row = row.filter(|row| row.state != AccountState::Removed);
        let row = row.ok_or(ProblemCode::NotFound)?;
        // Without the key we would never learn whether it took money, or gave it back.
        let payments = repos.card_payments().open_of(&row.merchant)?;
        let refunds = repos.card_refunds().open_of(&row.merchant)?;
        let is_busy = !payments.is_empty() || !refunds.is_empty();
        if is_busy && !self.even_if_open {
            return Err(ProblemCode::InUse.into());
        }
        // It goes first, so that nothing new is charged to it by what follows.
        let removed = AccountRow {
            sealed: None,
            state: AccountState::Removed,
            ..row
        };
        repos.connections().keep_card_account(&removed, ask.now)?;
        for payment in payments {
            settle::let_go(payment, repos, ask)?;
        }
        for refund in refunds {
            give_back::let_go(refund, repos, ask)?;
        }
        moved(&removed, repos, ask)?;
        Ok(Done {})
    }
}

fn read_row(outside: Outside<'_>, id: &Id<Connection>) -> Result<Option<AccountRow>, DbFault> {
    let mut row = None;
    outside.store.look(&mut |repos| {
        row = repos.connections().card_account(id)?;
        Ok(())
    })?;
    Ok(row)
}

/// Asks Stripe for its news, and keeps the secret that signs them. `None`: no longer wanted.
pub async fn set_up(
    outside: Outside<'_>,
    (id, address): (&Id<Connection>, &str),
    once: &str,
    also_with_secret: bool,
) -> Result<Option<Written<()>>, DbFault> {
    let Some(row) = read_row(outside, id)? else {
        return Ok(None);
    };
    let Some(access) = unseal(&row, &outside.secrets.root)? else {
        return Ok(None);
    };
    // Asked for twice, such as when the keys were saved twice. A second address would sign with a
    // secret of its own, unless a move sends it to the new address after the old key has had its time.
    if !also_with_secret && access.news_secret.is_some() {
        return Ok(None);
    }
    let account = outside.accounts.open(access);
    let secret = match account.send_news_to(address, once).await {
        Written::Done(secret) => secret,
        Written::Maybe(fault) => return Ok(Some(Written::Maybe(fault))),
        Written::Not(fault) => return Ok(Some(Written::Not(fault))),
    };
    keep_news_secret(outside, id, &secret, outside.clock.now())?;
    Ok(Some(Written::Done(())))
}

/// The key may have changed while we asked, so the row is read again.
fn keep_news_secret(
    outside: Outside<'_>,
    id: &Id<Connection>,
    secret: &Secret,
    now: Timestamp,
) -> Result<(), DbFault> {
    let mut random = [0; 24];
    outside.entropy.fill(&mut random);
    outside.store.change(&mut |repos| {
        let row = repos.connections().card_account(id)?;
        let Some(mut row) = row else {
            return Ok(Ending::Undo);
        };
        let Some(access) = unseal(&row, &outside.secrets.root)? else {
            return Ok(Ending::Undo);
        };
        let access = AccountAccess {
            news_secret: Some(secret.clone()),
            ..access
        };
        row.sealed = Some(seal(id, &access, &outside.secrets.root, random)?);
        if row.state == AccountState::Connecting {
            row.state = AccountState::Working;
        }
        repos.connections().keep_card_account(&row, now)?;
        Ok(Ending::Keep)
    })
}
