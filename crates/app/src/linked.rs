//! The apps of others that the studio connects to its own account there.
//!
//! Connecting, disconnecting, keys and trouble are the same for every app and are written here once.
//! What an app is for stands in its own file in `apps`, behind [`apps::ConnectedApp`]. Nothing here
//! knows more of an app than that, and no app knows of another.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use openmind_contract::linked::{
    AppInfo, Connected, ConnectionInfo, ConnectionStarted, Connections, DisconnectApp,
    FinishConnection, StartConnection,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::id::{Challenge, Connection, Id};
use openmind_core::keys::{Purpose, same};
use openmind_core::linked::{AppProvider, LinkState, LinkedApp, Registration};
use openmind_core::outside::code_challenge;
use openmind_core::secret::Secret;
use openmind_ports::database::DbFault;
use openmind_ports::effects::Effect;
use openmind_ports::http::Url;
use openmind_ports::linked::{AppCode, Granted, OutsideApps};
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::linked::LinkRow;
use openmind_ports::repos::sign_in::{ChallengeData, ChallengeKind};
use openmind_ports::repos::{DomainEvent, Repos, Store};
use openmind_ports::service::{FaultKind, Written};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Said, Secrets, Stop};
use crate::actions::Input;
use crate::effects::Outside;
use crate::run::{read, require};
use crate::sign_in::{begin_challenge, open_challenge};

mod apps;
pub(crate) mod catch_up;
mod keys;

/// A page of ours, the same for every provider.
const RETURN: &str = "/connections/return";

fn manages() -> Need {
    Need::Can(Permission::ConnectionsEdit, Scope::Company)
}

/// The app that is registered with a provider for this instance.
fn registration(provider: AppProvider, secrets: &Secrets) -> Option<&Registration> {
    match provider {
        AppProvider::Google => secrets.google_app.as_ref(),
    }
}

fn return_address(ask: &Ask<'_>) -> String {
    format!("{}{RETURN}", ask.origin)
}

/// Worked out from the challenge, so it is stored nowhere.
fn mark(purpose: Purpose, id: &Id<Challenge>, ask: &Ask<'_>) -> Secret {
    let bytes = ask.secrets.root.mark(purpose, id.as_str());
    Secret::new(URL_SAFE_NO_PAD.encode(bytes))
}

fn moved(row: &LinkRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let event = DomainEvent::LinkMoved {
        connection: row.id.clone(),
        app: row.app,
        to: row.state,
    };
    repos.events().add(&event, ask.actor, ask.now)
}

/// What the studio can connect, and what is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListConnections {}

fn shown(row: LinkRow) -> ConnectionInfo {
    ConnectionInfo {
        newer_version: row.version < row.app.facts().newest.number,
        connection_id: row.id,
        account: row.account.name,
        state: row.state,
        last_ok_at: row.last_ok_at,
        trouble: row.trouble,
    }
}

impl Query for ListConnections {
    type Answer = Connections;
    const FACTS: Facts = Facts {
        name: "list_connections",
        path: "/api/v1/connections",
        title: "Connected apps",
        description: "Which apps of others the studio can connect, which are connected, to which account, and whether they work. No key is ever shown.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Connections, Stop> {
        let mut links = repos.linked().links()?;
        let items = LinkedApp::ALL.into_iter().map(|app| {
            let facts = app.facts();
            let at = links.iter().position(|row| row.app == app);
            AppInfo {
                app,
                name: facts.name.to_owned(),
                provider: facts.provider,
                provider_name: facts.provider.facts().name.to_owned(),
                registered: registration(facts.provider, ask.secrets).is_some(),
                connection: at.map(|at| shown(links.swap_remove(at))),
            }
        });
        Ok(Connections {
            items: items.collect(),
            return_address: return_address(ask),
        })
    }
}

/// The one provider of all these apps.
fn provider_of(apps: &[LinkedApp]) -> Option<AppProvider> {
    let first = apps.first()?.facts().provider;
    let is_same = |app: &LinkedApp| app.facts().provider == first;
    apps.iter().all(is_same).then_some(first)
}

fn way_there(
    (provider, apps): (AppProvider, &[LinkedApp]),
    registration: &Registration,
    id: &Id<Challenge>,
    ask: &Ask<'_>,
) -> Option<Url> {
    let facts = provider.facts();
    let of_apps = apps.iter().flat_map(|app| app.facts().newest.rights);
    let rights: Vec<&str> = facts.rights.iter().chain(of_apps).copied().collect();
    let verifier = mark(Purpose::OutsideVerifier, id, ask);
    let address = Url::parse(facts.authorize)?
        .query("response_type", "code")
        .query("client_id", &registration.id)
        .query("redirect_uri", &return_address(ask))
        .query("scope", &rights.join(" "))
        .query("state", id.as_str())
        .query("code_challenge", &code_challenge(verifier.reveal()))
        .query("code_challenge_method", "S256");
    let more = facts.more.iter();
    Some(more.fold(address, |address, (name, text)| address.query(name, text)))
}

impl Command for StartConnection {
    type Done = ConnectionStarted;
    const FACTS: Facts = Facts {
        name: "start_connection",
        path: "/api/v1/connections/start",
        title: "Begin to connect an app",
        description: "Gives the address at the provider where the person says yes, for one or more apps of that provider. They come back to the page /connections/return with a code.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            apps: vec![LinkedApp::GoogleCalendar],
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ConnectionStarted, Stop> {
        let provider = provider_of(&self.apps);
        let provider = provider.ok_or_else(|| Refusal::wrong("apps"))?;
        let ours = registration(provider, ask.secrets).ok_or(ProblemCode::AppNotRegistered)?;
        let data = ChallengeData {
            apps: self.apps.clone(),
            ..ChallengeData::default()
        };
        let id = begin_challenge(ChallengeKind::ConnectApp, data, repos, ask)?;
        let address = way_there((provider, &self.apps), ours, &id, ask);
        Ok(ConnectionStarted {
            address: address
                .ok_or(ProblemCode::ServiceUnavailable)?
                .as_str()
                .to_owned(),
            browser_secret: Token(mark(Purpose::OutsideBrowser, &id, ask)),
            challenge_id: id,
        })
    }
}

/// The apps that a visit still open was begun for, if this browser and this sign-in began it.
fn opened(
    sent: &FinishConnection,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Vec<LinkedApp>, Stop> {
    let ours = mark(Purpose::OutsideBrowser, &sent.challenge_id, ask);
    let brought = sent.browser_secret.0.reveal();
    if !same(ours.reveal().as_bytes(), brought.as_bytes()) {
        return Err(ProblemCode::CodeOver.into());
    }
    let row = open_challenge(ChallengeKind::ConnectApp, &sent.challenge_id, repos, ask)?;
    if row.data.session.is_none() || row.data.session.as_ref() != ask.session {
        return Err(ProblemCode::CodeOver.into());
    }
    Ok(row.data.apps)
}

/// Changes the code for keys, before the change begins.
pub(crate) async fn exchange(
    outside: &dyn OutsideApps,
    store: &dyn Store,
    ask: &Ask<'_>,
    input: &str,
) -> Result<Said, Stop> {
    let sent: FinishConnection = read(Input::Json(input))?;
    require(ask.actor, &sent.needs())?;
    let mut apps = Err(DbFault::Unavailable.into());
    store.look(&mut |repos| {
        apps = opened(&sent, repos, ask);
        Ok(())
    })?;
    let provider = provider_of(&apps?).ok_or(ProblemCode::CodeOver)?;
    let ours = registration(provider, ask.secrets).ok_or(ProblemCode::AppNotRegistered)?;
    let code = AppCode {
        registration: ours.clone(),
        code: sent.code.0,
        verifier: mark(Purpose::OutsideVerifier, &sent.challenge_id, ask),
        return_address: return_address(ask),
    };
    let granted = outside.sign_in(provider).exchange(&code).await;
    match granted {
        Ok(granted) => Ok(Said::Granted(granted)),
        // The person can mend this one, by beginning again.
        Err(fault) if fault.kind == FaultKind::SignIn => Err(ProblemCode::WrongCode.into()),
        Err(_) => Err(ProblemCode::ServiceUnavailable.into()),
    }
}

/// The row that the account gets. One that was connected before goes on where it stopped.
fn link_for(
    app: LinkedApp,
    granted: &Granted,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<LinkRow, Stop> {
    let last = repos.linked().last_link(app)?;
    let is_same = |row: &LinkRow| row.account.id == granted.account.id;
    // Else two accounts would be filled from one studio, and nobody would look after the first.
    let is_taken = |row: &LinkRow| row.state != LinkState::Removed && !is_same(row);
    if last.as_ref().is_some_and(is_taken) {
        return Err(ProblemCode::AlreadyThere.into());
    }
    let (id, place) = match last.filter(is_same) {
        Some(last) => (last.id, last.place),
        None => (ask.new_id::<Connection>()?, None),
    };
    let sealed = keys::seal(&id, &granted.keys, &ask.secrets.root, ask.random())?;
    Ok(LinkRow {
        id,
        app,
        version: app.facts().newest.number,
        account: granted.account.clone(),
        place,
        sealed: Some(sealed),
        state: LinkState::Working,
        last_ok_at: None,
        trouble: None,
    })
}

impl Command for FinishConnection {
    type Done = Connected;
    const FACTS: Facts = Facts {
        name: "finish_connection",
        path: "/api/v1/connections/finish",
        title: "Connect an app",
        description: "Connects the apps that the person said yes to at the provider. Its first work starts in the same minute.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    /// Its challenge does not exist, because a real one is made at the start.
    fn example() -> Self {
        let token = |text: &str| Token(Secret::new(text.to_owned()));
        Self {
            challenge_id: Id::example(1),
            browser_secret: token("from-the-first-step"),
            code: token("from-the-provider"),
        }
    }

    /// The start asked for a second factor. A slow visit there is not punished.
    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Connected, Stop> {
        let asked = opened(self, repos, ask)?;
        let Some(Said::Granted(granted)) = ask.outside else {
            return Err(ProblemCode::ServiceUnavailable.into());
        };
        let is_allowed = |app: &LinkedApp| app.facts().newest.is_allowed_by(&granted.rights);
        let apps: Vec<LinkedApp> = asked.into_iter().filter(is_allowed).collect();
        if apps.is_empty() {
            return Err(ProblemCode::RightsNotGiven.into());
        }
        for app in &apps {
            let row = link_for(*app, granted, repos, ask)?;
            repos.linked().keep_link(&row, ask.now)?;
            moved(&row, repos, ask)?;
        }
        repos.sign_in().use_up(&self.challenge_id, ask.now)?;
        repos.jobs().hurry(JobName::CompareApps, ask.now)?;
        Ok(Connected { apps })
    }
}

impl Command for DisconnectApp {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "disconnect_app",
        path: "/api/v1/connections/disconnect",
        title: "Disconnect an app",
        description: "Forgets the keys of a connected app at once, and gives the right back at the provider unless another app still uses the same account. What was written there stays.",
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
        let row = repos.linked().link(&self.connection_id)?;
        let row = row.filter(|row| row.state != LinkState::Removed);
        let mut row = row.ok_or(ProblemCode::NotFound)?;
        let provider = row.app.facts().provider;
        let shares = |other: &LinkRow| {
            other.id != row.id
                && other.app.facts().provider == provider
                && other.account.id == row.account.id
        };
        let is_shared = repos.linked().links()?.iter().any(shares);
        let sealed = row.sealed.take();
        if let Some(sealed) = sealed.filter(|_| !is_shared) {
            keys::plan_to_give_back(&row, sealed, repos, ask)?;
        }
        row.state = LinkState::Removed;
        row.trouble = None;
        repos.linked().keep_link(&row, ask.now)?;
        moved(&row, repos, ask)?;
        Ok(Done {})
    }
}

/// What waits for a connected app. `None` when there is nothing to do any more.
pub(crate) async fn carry_out(
    outside: Outside<'_>,
    effect: &Effect,
) -> Result<Option<Written<()>>, DbFault> {
    if let Effect::CatchUpApp(link) = effect {
        catch_up::take_turn(outside, link).await?;
        // What went wrong stands at the connection, so the turn itself is always done.
        return Ok(Some(Written::Done(())));
    }
    if let Effect::GiveBackAccess {
        connection,
        provider,
        sealed,
    } = effect
    {
        return keys::give_back(outside, (connection, *provider), sealed).await;
    }
    Ok(None)
}

#[cfg(test)]
pub(crate) fn knows(app: LinkedApp, version: u16) -> bool {
    apps::of(app, version).is_some()
}
