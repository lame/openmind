//! The other services a company lets people sign in with, and our name and secret there.

use openmind_contract::instance::OutsideService;
use openmind_contract::me::Done;
use openmind_contract::outside::{
    ProviderInfo, RemoveSignInProvider, ServiceSecret, SetSignInProvider, SignInProviders,
};
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::keys::Purpose;
use openmind_core::outside::{AppleKey, Provider, Returns};
use openmind_core::secret::Secret;
use openmind_ports::database::DbFault;
use openmind_ports::repos::outside::ProviderRow;
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::form::Form;

const LONGEST_CLIENT_ID: usize = 255;

/// Where people come back to. A service only sends them to an address that it was told before.
pub fn return_address(provider: Provider, origin: &str) -> String {
    match provider.facts().returns {
        Returns::Fragment => format!("{origin}/sign-in/return"),
        // This one turns the form into the other.
        Returns::FormPost => format!("{origin}/api/v1/auth/outside/return"),
    }
}

/// The services this company has turned on.
pub fn offered(repos: &dyn Repos) -> Result<Vec<OutsideService>, DbFault> {
    let rows = repos.outside().providers()?.into_iter();
    let services = rows.map(|row| OutsideService {
        provider: row.provider,
        name: row.provider.facts().name.to_owned(),
    });
    Ok(services.collect())
}

pub fn row_of(provider: Provider, repos: &dyn Repos) -> Result<ProviderRow, Stop> {
    let mut rows = repos.outside().providers()?.into_iter();
    let row = rows.find(|row| row.provider == provider);
    Ok(row.ok_or(ProblemCode::NotFound)?)
}

/// What the service wants from us this time.
pub fn client_secret(row: &ProviderRow, ask: &Ask<'_>) -> Result<Secret, DbFault> {
    let corrupt = DbFault::Corrupt {
        column: "secret_sealed",
    };
    let about = row.provider.facts().issuer;
    let root = &ask.secrets.root;
    root.open(Purpose::ServiceSecret, about, &row.secret_sealed)
        .ok()
        .and_then(|kept| serde_json::from_str(kept.reveal()).ok())
        .and_then(|secret| secret_now(&secret, row.provider, &row.client_id, ask))
        .ok_or(corrupt)
}

/// `None` if it is not of the kind that this service gives, or cannot be read.
fn secret_now(
    kept: &ServiceSecret,
    provider: Provider,
    client_id: &str,
    ask: &Ask<'_>,
) -> Option<Secret> {
    match (kept, provider) {
        (ServiceSecret::Text { secret }, Provider::Google) => {
            Some(secret.0.clone()).filter(|secret| !secret.reveal().trim().is_empty())
        }
        (
            ServiceSecret::AppleKey {
                team_id,
                key_id,
                private_key,
            },
            Provider::Apple,
        ) => {
            let key = AppleKey {
                team_id: team_id.clone(),
                key_id: key_id.clone(),
                private_key: private_key.0.clone(),
            };
            let named = !team_id.is_empty() && !key_id.is_empty();
            key.client_secret(client_id, ask.now).filter(|_| named)
        }
        (ServiceSecret::Text { .. }, Provider::Apple)
        | (ServiceSecret::AppleKey { .. }, Provider::Google) => None,
    }
}

fn manages() -> Need {
    Need::Can(Permission::ConnectionsEdit, Scope::Company)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListSignInProviders {}

impl Query for ListSignInProviders {
    type Answer = SignInProviders;
    const FACTS: Facts = Facts {
        name: "list_sign_in_providers",
        path: "/api/v1/sign-in-providers",
        title: "Services to sign in with",
        description: "The other services that people could sign in with, which are on, and the address to enter at each.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SignInProviders, Stop> {
        let rows = repos.outside().providers()?;
        let our_name = |provider| {
            let row = rows.iter().find(|row| row.provider == provider);
            row.map(|row| row.client_id.clone())
        };
        let items = Provider::ALL.map(|provider| ProviderInfo {
            provider,
            name: provider.facts().name.to_owned(),
            client_id: our_name(provider),
            return_address: return_address(provider, ask.origin),
        });
        Ok(SignInProviders {
            items: items.to_vec(),
        })
    }
}

impl Command for SetSignInProvider {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_sign_in_provider",
        path: "/api/v1/sign-in-providers/set",
        title: "Turn on a service to sign in with",
        description: "Keeps the company's client id and secret at the other service. The secret is sealed and never shown again.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            provider: Provider::Google,
            client_id: "the-company-at-google".to_owned(),
            secret: ServiceSecret::Text {
                secret: Token(Secret::new("from-the-service".to_owned())),
            },
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    /// The secret is tried at once, because a mistake would only show when a client signs in.
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let provider = self.provider;
        let mut form = Form::default();
        let client_id = form.text("client_id", &self.client_id, LONGEST_CLIENT_ID);
        let works = secret_now(&self.secret, provider, &client_id, ask).is_some();
        form.check("secret", works);
        form.finish()?;
        let kept = serde_json::to_string(&self.secret).map_err(|_| DbFault::TooLarge)?;
        let (about, kept) = (provider.facts().issuer, Secret::new(kept));
        let root = &ask.secrets.root;
        let secret_sealed = root
            .seal(Purpose::ServiceSecret, about, &kept, ask.random())
            .map_err(|_| DbFault::TooLarge)?;
        let row = ProviderRow {
            provider,
            client_id,
            secret_sealed,
        };
        repos.outside().set_provider(&row, ask.now)?;
        let event = DomainEvent::SignInProviderSet { provider };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

impl Command for RemoveSignInProvider {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_sign_in_provider",
        path: "/api/v1/sign-in-providers/remove",
        title: "Turn off a service to sign in with",
        description: "Forgets the company's secret at the other service. People who used it sign in with an emailed code.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            provider: Provider::Google,
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let provider = self.provider;
        if repos.outside().remove_provider(provider)? == 0 {
            return Err(ProblemCode::NotFound.into());
        }
        let event = DomainEvent::SignInProviderRemoved { provider };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
