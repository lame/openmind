//! The apps of others that the studio connects to its own account there.
//!
//! Connecting, disconnecting, keys and trouble are the same for every app and are written here once.
//! What an app is for stands in its own file in `apps`, behind [`apps::ConnectedApp`]. Nothing here
//! knows more of an app than that, and no app knows of another.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use openmind_contract::linked::{
    AppInfo, ConnectWithKey, Connected, ConnectionInfo, ConnectionStarted, Connections,
    DisconnectApp, FinishConnection, GetMyCalendar, MyCalendar, SetMyWorkHours, StartConnection,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::day_blocks::WorkHours;
use openmind_core::id::{Challenge, Connection, Id, Person};
use openmind_core::keys::{Purpose, same};
use openmind_core::linked::{AppProvider, LinkState, LinkVia, LinkedApp, Registration};
use openmind_core::outside::code_challenge;
use openmind_core::secret::Secret;
use openmind_core::variable::Variable;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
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

use crate::about;
use crate::action::{
    Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Said, Secrets, Stop,
};
use crate::actions::Input;
use crate::effects::Outside;
use crate::run::{read, require};
use crate::sign_in::{begin_challenge, open_challenge};

mod apps;
pub(crate) mod catch_up;
pub(crate) mod keys;

#[cfg(test)]
pub(crate) use apps::Turn;

/// Puts a member at Mailchimp there after the step that began it, for a test of what changed meanwhile. Its
/// answer may be lost.
#[cfg(test)]
pub(crate) fn mailchimp_seat_after_begin(
    turn: &Turn<'_>,
    address: &str,
    (between, is_lost): (impl FnOnce(), bool),
) -> Result<(), DbFault> {
    apps::seat_after_begin(turn, address, (between, is_lost)).map(|_| ())
}

use catch_up::lane;

/// A page of ours, the same for every provider.
const RETURN: &str = "/connections/return";

fn manages() -> Need {
    Need::Can(Permission::ConnectionsEdit, Scope::Company)
}

/// Whoever works on tasks can connect their own calendar.
fn works() -> Need {
    Need::CanSomewhere(Permission::TasksEdit)
}

/// To connect or disconnect one of the company needs a second factor. Your own account is yours.
fn may_change(is_personal: bool) -> Need {
    if is_personal {
        works()
    } else {
        Need::Strong(Box::new(manages()))
    }
}

/// What connecting or disconnecting an app of the company takes.
fn about_the_company(risk: Risk) -> About {
    About {
        places: vec![Scope::Company],
        takes_company: vec![Permission::ConnectionsEdit],
        needs_strong: true,
        ..about::takes(vec![], risk)
    }
}

fn is_personal(apps: &[LinkedApp]) -> bool {
    !apps.is_empty() && apps.iter().all(|app| app.facts().is_personal)
}

fn whose(app: LinkedApp, ask: &Ask<'_>) -> Result<Option<Id<Person>>, Stop> {
    let is_own = app.facts().is_personal;
    Ok(is_own.then(|| ask.person()).transpose()?.cloned())
}

/// The app that is registered with a provider for this instance.
fn registration(provider: AppProvider, secrets: &Secrets) -> Option<Registration> {
    let (id, secret) = match provider {
        AppProvider::Google => (Variable::GoogleAppId, Variable::GoogleAppSecret),
        AppProvider::Mailchimp => (Variable::MailchimpAppId, Variable::MailchimpAppSecret),
    };
    Some(Registration {
        id: secrets.variables.get(id)?.reveal().to_owned(),
        secret: secrets.variables.get(secret)?.clone(),
    })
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
        let apps = LinkedApp::ALL.into_iter();
        let items = apps.filter(|app| !app.facts().is_personal).map(|app| {
            let facts = app.facts();
            let at = links.iter().position(|row| row.app == app);
            AppInfo {
                app,
                name: facts.name.to_owned(),
                provider: facts.provider,
                provider_name: facts.provider.facts().name.to_owned(),
                registered: registration(facts.provider, ask.secrets).is_some(),
                takes_key: facts.provider.facts().takes_key,
                connection: at.map(|at| shown(links.swap_remove(at))),
            }
        });
        Ok(Connections {
            is_test: ask.secrets.is_test,
            items: items.collect(),
            return_address: return_address(ask),
        })
    }
}

/// The one provider of all these apps. Those of the company and those of a person never go together.
fn provider_of(apps: &[LinkedApp]) -> Option<AppProvider> {
    let first = apps.first()?.facts().provider;
    let is_own = is_personal(apps);
    let is_same = |app: &LinkedApp| {
        let facts = app.facts();
        facts.provider == first && facts.is_personal == is_own
    };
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
    let mut address = Url::parse(facts.authorize)?
        .query("response_type", "code")
        .query("client_id", &registration.id)
        .query("redirect_uri", &return_address(ask))
        .query("state", id.as_str());
    if !rights.is_empty() {
        address = address.query("scope", &rights.join(" "));
    }
    if facts.pkce {
        let verifier = mark(Purpose::OutsideVerifier, id, ask);
        address = address
            .query("code_challenge", &code_challenge(verifier.reveal()))
            .query("code_challenge_method", "S256");
    }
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
    const RULED_BY: RuledBy = RuledBy::TakesAnywhere;
    const SHOWN_ONCE: bool = true;

    /// Of the two kinds, the one that takes less. What more the other takes is in `about`.
    fn example() -> Self {
        Self {
            apps: vec![LinkedApp::OwnCalendar],
        }
    }

    fn needs(&self) -> Need {
        may_change(is_personal(&self.apps))
    }

    fn about(&self, _repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        Ok(if is_personal(&self.apps) {
            about::takes(vec![Permission::TasksEdit], self.risk())
        } else {
            about_the_company(self.risk())
        })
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
        let address = way_there((provider, &self.apps), &ours, &id, ask);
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
    // The start asked for a second factor. A slow visit there is not punished.
    if !is_personal(&row.data.apps) {
        require(ask.actor, &manages())?;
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
    let mut asked = Err(DbFault::Unavailable.into());
    store.look(&mut |repos| {
        asked = opened(&sent, repos, ask);
        Ok(())
    })?;
    let asked = asked?;
    let provider = provider_of(&asked).ok_or(ProblemCode::CodeOver)?;
    let ours = registration(provider, ask.secrets).ok_or(ProblemCode::AppNotRegistered)?;
    let code = AppCode {
        registration: ours,
        code: sent.code.0,
        verifier: mark(Purpose::OutsideVerifier, &sent.challenge_id, ask),
        return_address: return_address(ask),
    };
    let sign_in = outside.sign_in(provider);
    let granted = match sign_in.exchange(&code).await {
        Ok(granted) => granted,
        // The person can mend this one, by beginning again.
        Err(fault) if fault.kind == FaultKind::SignIn => return Err(ProblemCode::WrongCode.into()),
        Err(_) => return Err(ProblemCode::ServiceUnavailable.into()),
    };
    if let Err(stop) = check(&asked, &granted, store, ask) {
        if !is_in_use(provider, &granted, store)? {
            let keys = &granted.keys;
            let key = keys.lasting.as_ref().unwrap_or(&keys.access.key);
            match sign_in.give_back(key).await {
                // If it fails, the person still sees the right on the provider's own page.
                Written::Done(()) | Written::Maybe(_) | Written::Not(_) => {}
            }
        }
        return Err(stop);
    }
    Ok(Said::Granted(granted))
}

fn check(
    asked: &[LinkedApp],
    granted: &Granted,
    store: &dyn Store,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let mut of_use = Ok(Vec::new());
    store.look(&mut |repos| {
        of_use = allowed(asked, granted, repos, ask);
        Ok(())
    })?;
    of_use.map(|_| ())
}

fn is_in_use(provider: AppProvider, granted: &Granted, store: &dyn Store) -> Result<bool, DbFault> {
    let mut is_used = true;
    store.look(&mut |repos| {
        is_used = keys::is_used(provider, &granted.account, repos)?;
        Ok(())
    })?;
    Ok(is_used)
}

/// Asks the provider whose account a pasted key opens, before the change begins.
pub(crate) async fn try_key(
    outside: &dyn OutsideApps,
    store: &dyn Store,
    ask: &Ask<'_>,
    input: &str,
) -> Result<Said, Stop> {
    let sent: ConnectWithKey = read(Input::Json(input))?;
    require(ask.actor, &sent.needs())?;
    let keys = outside.keys(sent.app.facts().provider);
    let keys = keys.ok_or_else(|| Refusal::wrong("app"))?;
    let granted = match keys.read(&sent.key.0).await {
        Ok(granted) => granted,
        Err(fault) if fault.kind == FaultKind::SignIn => return Err(Refusal::wrong("key").into()),
        Err(_) => return Err(ProblemCode::ServiceUnavailable.into()),
    };
    check(&[sent.app], &granted, store, ask)?;
    Ok(Said::Granted(granted))
}

/// Those of the apps that can be connected with what the person gave.
fn allowed(
    asked: &[LinkedApp],
    granted: &Granted,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Vec<LinkedApp>, Stop> {
    let is_allowed = |app: &&LinkedApp| app.facts().newest.is_allowed_by(&granted.rights);
    let apps: Vec<LinkedApp> = asked.iter().filter(is_allowed).copied().collect();
    if apps.is_empty() {
        return Err(ProblemCode::RightsNotGiven.into());
    }
    let own = if is_personal(&apps) {
        Some(ask.person()?)
    } else {
        None
    };
    // Else two accounts would be filled from one studio, and nobody would look after the first.
    let is_other = |row: &LinkRow| {
        apps.contains(&row.app)
            && row.person.as_ref() == own
            && row.account.id != granted.account.id
    };
    if repos.linked().links()?.iter().any(is_other) {
        return Err(ProblemCode::AlreadyThere.into());
    }
    Ok(apps)
}

/// The row that the account gets. One that was connected before goes on where it stopped.
fn link_for(
    app: LinkedApp,
    (granted, via): (&Granted, LinkVia),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<LinkRow, Stop> {
    let version = app.facts().newest.number;
    let person = whose(app, ask)?;
    let last = repos
        .linked()
        .link_to(app, &granted.account.id, person.as_ref())?;
    if let Some(last) = last.as_ref().filter(|last| last.version != version)
        && let Some(newest) = apps::of(app, version)
    {
        newest.take_over(last, repos)?;
    }
    let (id, place) = match last {
        Some(last) => (last.id, last.place),
        None => (ask.new_id::<Connection>()?, None),
    };
    let sealed = keys::seal(&id, &granted.keys, &ask.secrets.root, ask.random())?;
    Ok(LinkRow {
        id,
        app,
        person,
        version,
        account: granted.account.clone(),
        via: Some(via),
        place,
        sealed: Some(sealed),
        state: LinkState::Working,
        last_ok_at: None,
        trouble: None,
    })
}

/// Connects what the provider said yes to, and starts its first work.
fn connect(
    asked: &[LinkedApp],
    via: LinkVia,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Connected, Stop> {
    let Some(Said::Granted(granted)) = ask.outside else {
        return Err(ProblemCode::ServiceUnavailable.into());
    };
    let apps = allowed(asked, granted, repos, ask)?;
    for app in &apps {
        let row = link_for(*app, (granted, via), repos, ask)?;
        repos.linked().keep_link(&row, ask.now)?;
        moved(&row, repos, ask)?;
        // What waits in its lane, such as giving an earlier right back, must not hold it up.
        repos.effects().hurry_lane(&lane(&row.id), ask.now)?;
    }
    repos.jobs().hurry(JobName::CompareApps, ask.now)?;
    Ok(Connected { apps })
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

    /// What the visit was begun for says which of the two it needs.
    fn needs(&self) -> Need {
        Need::AnyOf(vec![manages(), works()])
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Connected, Stop> {
        let asked = opened(self, repos, ask)?;
        let connected = connect(&asked, LinkVia::OwnApp, repos, ask)?;
        repos.sign_in().use_up(&self.challenge_id, ask.now)?;
        Ok(connected)
    }
}

impl Command for ConnectWithKey {
    type Done = Connected;
    const FACTS: Facts = Facts {
        name: "connect_with_key",
        path: "/api/v1/connections/key",
        title: "Connect an app with a key",
        description: "Connects an app with a key that the person made in their account there, for providers that have such keys. No app has to be registered for it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            app: LinkedApp::Mailchimp,
            key: Token(Secret::new("0123456789abcdef-us19".to_owned())),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Connected, Stop> {
        connect(&[self.app], LinkVia::Key, repos, ask)
    }
}

impl Command for DisconnectApp {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "disconnect_app",
        path: "/api/v1/connections/disconnect",
        title: "Disconnect an app",
        description: "Stops at once, gives the right back at the provider unless another app still uses the same account, and then forgets the keys, after two days at the latest. What was written there stays.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            connection_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::AnyOf(vec![may_change(false), may_change(true)])
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.linked().link(&self.connection_id)?;
        let row = row.filter(|row| row.state != LinkState::Removed);
        Ok(match row {
            None => About::default(),
            Some(LinkRow {
                person: Some(person),
                ..
            }) => About {
                owner: Some(person),
                ..About::default()
            },
            Some(_) => about_the_company(self.risk()),
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = repos.linked().link(&self.connection_id)?;
        let row = row.filter(|row| row.state != LinkState::Removed);
        let row = row.ok_or(ProblemCode::NotFound)?;
        match &row.person {
            Some(person) if person == ask.person()? => {}
            // Nobody else learns that it is there.
            Some(_) => return Err(ProblemCode::NotFound.into()),
            None => require(ask.actor, &may_change(false))?,
        }
        end(row, repos, ask)?;
        Ok(Done {})
    }
}

/// Stops at once, and gives the right back unless something else still needs it.
fn end(mut row: LinkRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    row.state = LinkState::Removed;
    row.trouble = None;
    repos.linked().keep_link(&row, ask.now)?;
    if keys::is_used(row.app.facts().provider, &row.account, repos)? {
        row.sealed = None;
        repos.linked().keep_link(&row, ask.now)?;
    } else {
        keys::plan_to_give_back(&row, repos, ask)?;
    }
    moved(&row, repos, ask)
}

impl Query for GetMyCalendar {
    type Answer = MyCalendar;
    const FACTS: Facts = Facts {
        name: "get_my_calendar",
        path: "/api/v1/me/calendar",
        title: "Your calendar for tasks",
        description: "Whether the caller connected their own calendar, so that times for their tasks are put into it, and when they work on tasks.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        works()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MyCalendar, Stop> {
        let person = ask.person()?;
        let mut links = repos.linked().links()?.into_iter();
        let own = links.find(|row| row.person.as_ref() == Some(person));
        let provider = LinkedApp::OwnCalendar.facts().provider;
        Ok(MyCalendar {
            registered: registration(provider, ask.secrets).is_some(),
            connection: own.map(shown),
            hours: repos
                .own_calendars()
                .work_hours(person)?
                .unwrap_or_default(),
        })
    }
}

impl Command for SetMyWorkHours {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_my_work_hours",
        path: "/api/v1/me/work-hours/set",
        title: "Say when you work on tasks",
        description: "On which days of the week and between which times the caller works on tasks, by the clock of the company. Times for tasks in their calendar stay within that.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            hours: WorkHours::default(),
        }
    }

    fn needs(&self) -> Need {
        works()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        if let Some(field) = self.hours.wrong() {
            return Err(Refusal::wrong(field).into());
        }
        let person = ask.person()?;
        repos.own_calendars().set_work_hours(person, &self.hours)?;
        repos.jobs().hurry(JobName::CompareApps, ask.now)?;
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
    } = effect
    {
        return keys::give_back(outside, (connection, *provider)).await;
    }
    Ok(None)
}

#[cfg(test)]
pub(crate) fn knows(app: LinkedApp, version: u16) -> bool {
    apps::of(app, version).is_some()
}
