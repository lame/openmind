//! The account at Twilio that sends the texts of each merchant.

use std::rc::Rc;

use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_contract::texts::{
    CheckTexts, ConnectTexts, DisconnectTexts, MerchantTexts, SetTextLimit, TextAccount,
    TextAccounts,
};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::card_account::AccountState;
use openmind_core::id::{Connection, Id, Merchant};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::secret::Secret;
use openmind_core::texting::{MOST_PARTS, TextKeys, USUAL_PARTS, WrongTextKeys, answers_at};
use openmind_ports::database::DbFault;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::texts::TextAccountRow;
use openmind_ports::repos::{DomainEvent, Repos, Store};
use openmind_ports::service::{FaultKind, SafeCode, ServiceFault};
use openmind_ports::texts::{self as port, AccountSeen, OTHER_ACCOUNT, Texting};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::planning::month;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Said, Stop};
use crate::run::require;

/// Where answers to texts come in, each merchant's at an address of its own below it.
pub const ANSWERS: &str = "/hooks/texts/";

fn manages() -> Need {
    Need::Can(Permission::ConnectionsEdit, Scope::Company)
}

/// What is sealed in the row.
#[derive(Serialize, Deserialize)]
struct Kept {
    key: String,
    secret: Token,
    service: String,
}

fn seal(id: &Id<Connection>, keys: &TextKeys, ask: &Ask<'_>) -> Result<String, DbFault> {
    let kept = Kept {
        key: keys.key.clone(),
        secret: Token(keys.secret.clone()),
        service: keys.service.clone(),
    };
    let kept = serde_json::to_string(&kept).map_err(|_| DbFault::TooLarge)?;
    let (root, purpose) = (&ask.secrets.root, Purpose::ServiceSecret);
    let sealed = root.seal(purpose, id.as_str(), &Secret::new(kept), ask.random());
    sealed.map_err(|_| DbFault::TooLarge)
}

fn unseal(row: &TextAccountRow, root: &RootKey) -> Result<Option<TextKeys>, DbFault> {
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
    Ok(Some(TextKeys {
        account: row.account.clone(),
        key: kept.key,
        secret: kept.secret.0,
        service: kept.service,
    }))
}

pub(crate) fn open(
    row: &TextAccountRow,
    root: &RootKey,
    texting: &dyn Texting,
) -> Result<Option<Rc<dyn port::TextAccount>>, DbFault> {
    Ok(unseal(row, root)?.map(|keys| texting.open(keys)))
}

pub(crate) fn account_of(
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
) -> Result<Option<TextAccountRow>, DbFault> {
    let mut accounts = repos.texts().text_accounts()?.into_iter();
    Ok(accounts.find(|row| row.merchant == *merchant))
}

/// An account that a text can go out of.
pub(crate) fn working(
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
) -> Result<Option<TextAccountRow>, DbFault> {
    let account = account_of(merchant, repos)?;
    Ok(account.filter(|row| row.state == AccountState::Working))
}

fn answers(merchant: &Id<Merchant>, ask: &Ask<'_>) -> String {
    let name = answers_at(&ask.secrets.root, merchant);
    format!("{}{ANSWERS}{name}", ask.origin)
}

/// What to say at the form when Twilio does not take the keys.
fn why(fault: &ServiceFault) -> Stop {
    if fault.code.as_ref().map(SafeCode::as_str) == Some(OTHER_ACCOUNT) {
        return Refusal::wrong("account").into();
    }
    match fault.kind {
        FaultKind::SignIn | FaultKind::Refused => Refusal::wrong("secret").into(),
        FaultKind::NotFound => Refusal::wrong("service").into(),
        FaultKind::RateLimited | FaultKind::Down | FaultKind::ChangedFormat => {
            ProblemCode::ServiceUnavailable.into()
        }
    }
}

/// Reads the keys and tries them at Twilio, for someone who may connect an account.
pub(crate) async fn try_keys(
    texting: &dyn Texting,
    store: &dyn Store,
    wanted: &ConnectTexts,
    ask: &Ask<'_>,
) -> Result<Said, Stop> {
    require(ask.actor, &wanted.needs())?;
    let mut merchants = Vec::new();
    store.look(&mut |repos| {
        merchants = repos.books().merchants()?;
        Ok(())
    })?;
    if !merchants.iter().any(|one| one.id == wanted.merchant_id) {
        return Err(ProblemCode::NotFound.into());
    }
    let key = (wanted.key.as_str(), &wanted.secret.0);
    let keys = TextKeys::read(&wanted.account, key, &wanted.service);
    let keys = keys.map_err(|wrong| {
        Refusal::wrong(match wrong {
            WrongTextKeys::Account => "account",
            WrongTextKeys::Key => "key",
            WrongTextKeys::Secret => "secret",
            WrongTextKeys::Service => "service",
        })
    })?;
    let account = texting.open(keys.clone());
    let seen = account.look(&answers(&wanted.merchant_id, ask)).await;
    Ok(Said::TextKeys(keys, seen.map_err(|fault| why(&fault))?))
}

fn row(id: &Id<Connection>, repos: &dyn Repos) -> Result<TextAccountRow, Stop> {
    let mut accounts = repos.texts().text_accounts()?.into_iter();
    let account = accounts.find(|row| row.id == *id);
    Ok(account.ok_or(ProblemCode::NotFound)?)
}

/// Asks how the account stands. `None` if there is none to ask about.
pub(crate) async fn look(
    texting: &dyn Texting,
    store: &dyn Store,
    wanted: &CheckTexts,
    ask: &Ask<'_>,
) -> Result<Option<Said>, Stop> {
    require(ask.actor, &wanted.needs())?;
    let mut accounts = Vec::new();
    store.look(&mut |repos| {
        accounts = repos.texts().text_accounts()?;
        Ok(())
    })?;
    let mut accounts = accounts.into_iter();
    let Some(row) = accounts.find(|row| row.id == wanted.connection_id) else {
        return Ok(None);
    };
    let Some(account) = open(&row, &ask.secrets.root, texting)? else {
        return Ok(None);
    };
    let seen = match account.look(&answers(&row.merchant, ask)).await {
        Ok(seen) => Some(seen),
        Err(fault) => match fault.kind {
            FaultKind::SignIn | FaultKind::Refused | FaultKind::NotFound => None,
            FaultKind::RateLimited | FaultKind::Down | FaultKind::ChangedFormat => {
                return Err(ProblemCode::ServiceUnavailable.into());
            }
        },
    };
    let sealed = row.sealed;
    Ok(Some(Said::TextAccount { sealed, seen }))
}

/// What the row says once we have looked.
fn as_seen(row: TextAccountRow, seen: AccountSeen, ask: &Ask<'_>) -> TextAccountRow {
    TextAccountRow {
        state: AccountState::Working,
        registration: seen.registration,
        hears: seen.hears,
        checked_at: ask.now,
        ..row
    }
}

fn keep(row: &TextAccountRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    repos.texts().keep_text_account(row, ask.now)?;
    let event = DomainEvent::TextAccountMoved {
        merchant: row.merchant.clone(),
        to: row.state,
    };
    repos.events().add(&event, ask.actor, ask.now)
}

fn shown(
    row: TextAccountRow,
    merchant: &MerchantRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<TextAccount, DbFault> {
    let month = month(merchant, ask.now);
    Ok(TextAccount {
        used_parts: repos.texts().parts_in(&merchant.id, &month)?,
        answers_at: answers(&merchant.id, ask),
        connection_id: row.id,
        state: row.state,
        registration: row.registration,
        hears: row.hears,
        monthly_parts: row.monthly_parts,
        checked_at: row.checked_at,
    })
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListTextAccounts {}

impl Query for ListTextAccounts {
    type Answer = TextAccounts;
    const FACTS: Facts = Facts {
        name: "list_text_accounts",
        path: "/api/v1/text-accounts",
        title: "Accounts that send texts",
        description: "Which account at Twilio sends the texts of each merchant, how it stands, and how many parts of texts went out this month. No key is ever shown.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<TextAccounts, Stop> {
        let mut items = Vec::new();
        for merchant in repos.books().merchants()? {
            let account = account_of(&merchant.id, repos)?;
            let account = account.map(|row| shown(row, &merchant, repos, ask));
            items.push(MerchantTexts {
                account: account.transpose()?,
                merchant_id: merchant.id,
                merchant_name: merchant.name,
            });
        }
        Ok(TextAccounts { items })
    }
}

impl Command for ConnectTexts {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "connect_texts",
        path: "/api/v1/text-accounts/connect",
        title: "Connect an account that sends texts",
        description: "Keeps the keys of a merchant's own Twilio account, after they were tried there. The secret is sealed and never shown again. If nobody gets the answers to the texts yet, they come to Openmind.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            merchant_id: Id::example(1),
            account: "AC00000000000000000000000000000000".to_owned(),
            key: "SK00000000000000000000000000000000".to_owned(),
            secret: Token(Secret::new("from-twilio".to_owned())),
            service: "MG00000000000000000000000000000000".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let Some(Said::TextKeys(keys, seen)) = ask.outside else {
            return Err(ProblemCode::ServiceUnavailable.into());
        };
        let mut merchants = repos.books().merchants()?.into_iter();
        if !merchants.any(|one| one.id == self.merchant_id) {
            return Err(ProblemCode::NotFound.into());
        }
        let before = account_of(&self.merchant_id, repos)?;
        let limit = repos.texts().last_limit(&self.merchant_id)?;
        let id = before.map_or_else(|| ask.new_id(), |row| Ok(row.id))?;
        let row = TextAccountRow {
            sealed: Some(seal(&id, keys, ask)?),
            id,
            merchant: self.merchant_id.clone(),
            account: keys.account.clone(),
            state: AccountState::Working,
            registration: seen.registration,
            hears: seen.hears,
            checked_at: ask.now,
            monthly_parts: limit.unwrap_or(USUAL_PARTS),
        };
        keep(&row, repos, ask)?;
        Ok(Done {})
    }
}

impl Command for CheckTexts {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "check_texts",
        path: "/api/v1/text-accounts/check",
        title: "See how the account that sends texts stands",
        description: "Asks Twilio whether the keys still work, how far the studio is with registering as a sender, and whether answers come to Openmind.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            connection_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = row(&self.connection_id, repos)?;
        let Some(Said::TextAccount { sealed, seen }) = ask.outside else {
            return Err(ProblemCode::ServiceUnavailable.into());
        };
        if row.sealed != *sealed {
            // Someone entered new keys meanwhile, and those were tried as well.
            return Ok(Done {});
        }
        let row = match seen {
            Some(seen) => as_seen(row, *seen, ask),
            None => TextAccountRow {
                state: AccountState::NeedsSignIn,
                checked_at: ask.now,
                ..row
            },
        };
        keep(&row, repos, ask)?;
        Ok(Done {})
    }
}

impl Command for SetTextLimit {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_text_limit",
        path: "/api/v1/text-accounts/limit",
        title: "Limit the texts of a month",
        description: "Sets how many parts of texts a merchant pays for in a month at most. Above it, only emails go out.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            connection_id: Id::example(1),
            monthly_parts: USUAL_PARTS,
        }
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = row(&self.connection_id, repos)?;
        if self.monthly_parts > MOST_PARTS {
            return Err(Refusal::wrong("monthly_parts").into());
        }
        let monthly_parts = self.monthly_parts;
        let event = DomainEvent::TextLimitSet {
            merchant: row.merchant.clone(),
            monthly_parts,
        };
        let row = TextAccountRow {
            monthly_parts,
            ..row
        };
        repos.texts().keep_text_account(&row, ask.now)?;
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

impl Command for DisconnectTexts {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "disconnect_texts",
        path: "/api/v1/text-accounts/disconnect",
        title: "Disconnect an account that sends texts",
        description: "Forgets the keys of a merchant's Twilio account. Everything goes by email then. The account, its numbers and the address that answers go to stay as they are at Twilio, and who wanted texts stays on record.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            connection_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let removed = TextAccountRow {
            sealed: None,
            state: AccountState::Removed,
            ..row(&self.connection_id, repos)?
        };
        keep(&removed, repos, ask)?;
        Ok(Done {})
    }
}
