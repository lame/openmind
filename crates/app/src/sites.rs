//! The studio's own websites. A page may only do something for a visitor if its address stands
//! here, and only a person can write it down.

pub mod builds;

use openmind_contract::typed::{Line, Typed};
use std::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sign_in::Token;
use openmind_contract::sites::{
    ChangeSite, CreateSite, CreateSiteKey, EndSiteKey, RemoveSite, SiteAllows, SiteCreated,
    SiteInfo, SiteKeyInfo, SiteKeyMade, SiteOrigin, Sites,
};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Site};
use openmind_core::keys::RootKey;
use openmind_core::looks::WebAddress;
use openmind_core::sign_in::after;
use openmind_core::site::{NotAnOrigin, Origin};
use openmind_core::site_key::{KeyFacts, read_site_key, site_key};
use openmind_ports::database::DbFault;
use openmind_ports::repos::sites::{SiteKeyRow, SiteRow};
use openmind_ports::repos::{DomainEvent, Repos, Store};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::form::{Form, LONGEST_NAME};
use crate::places::kept;

const MOST_ORIGINS: usize = 10;
const MOST_RETURNS: usize = 20;
/// Of one company. A franchise has one for each studio at most times.
const MOST_SITES: usize = 200;
/// Of one website: enough to change one for another.
const MOST_KEYS: usize = 5;
const MONTH: SignedDuration = SignedDuration::from_hours(30 * 24);

/// The same people as for the rest of the company's settings, also for the site of one studio.
fn edits() -> Need {
    Need::Can(Permission::CompanyEdit, Scope::Company)
}

fn find(id: &Id<Site>, repos: &dyn Repos) -> Result<SiteRow, Stop> {
    let mut sites = repos.sites().list()?.into_iter();
    let site = sites.find(|site| site.id == *id);
    Ok(site.ok_or(ProblemCode::NotFound)?)
}

struct Said<'a> {
    name: &'a str,
    origins: &'a [Line<0, 500>],
    returns: &'a [Typed<WebAddress>],
    allows: SiteAllows,
}

struct Read {
    name: String,
    origins: Vec<Origin>,
    returns: Vec<String>,
}

fn read(
    typed: &Said<'_>,
    this: Option<&Id<Site>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Read, Stop> {
    let mut form = Form::default();
    let name = form.text("name", typed.name, LONGEST_NAME);
    let mut others = repos.sites().list()?;
    others.retain(|site| Some(&site.id) != this);
    let origins = origins(&mut form, typed.origins, &others, ask);
    if typed.returns.len() > MOST_RETURNS {
        form.refuse("returns", FieldCode::TooLong);
    }
    let returns = typed.returns.iter().take(MOST_RETURNS);
    let returns = returns.filter_map(|address| form.take("returns", address).ok());
    let returns: Vec<String> = returns.map(WebAddress::into_text).collect();
    // What we say to the website goes behind the address, and a # would hide it from its server.
    form.check("returns", returns.iter().all(|own| !own.contains('#')));
    // Whoever buys has to be known first.
    form.check(
        "allows.payment",
        typed.allows.sign_in || !typed.allows.payment,
    );
    form.finish()?;
    Ok(Read {
        name,
        origins,
        returns,
    })
}

fn origins(
    form: &mut Form,
    typed: &[Line<0, 500>],
    others: &[SiteRow],
    ask: &Ask<'_>,
) -> Vec<Origin> {
    const FIELD: &str = "origins";
    if typed.len() > MOST_ORIGINS {
        form.refuse(FIELD, FieldCode::TooLong);
    }
    let mut origins: Vec<Origin> = Vec::new();
    for text in typed.iter().take(MOST_ORIGINS) {
        match text.as_typed().parse::<Origin>() {
            // Our own pages are no website of the studio.
            Ok(origin) if origin.as_str() == ask.origin => form.check(FIELD, false),
            Ok(origin) if others.iter().any(|site| site.origins.contains(&origin)) => {
                form.refuse(FIELD, FieldCode::Taken);
            }
            Ok(origin) if origins.contains(&origin) => {}
            Ok(origin) => origins.push(origin),
            Err(NotAnOrigin::Shared) => form.refuse(FIELD, FieldCode::SharedAddress),
            Err(NotAnOrigin::WrongForm) => form.check(FIELD, false),
        }
    }
    origins
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListSites {}

impl Query for ListSites {
    type Answer = Sites;
    const FACTS: Facts = Facts {
        name: "list_sites",
        path: "/api/v1/sites",
        title: "The studio's websites",
        description: "The studio's own websites that use Openmind: at which addresses, and what a visitor may do there.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        edits()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Sites, Stop> {
        let sites = repos.sites().list()?.into_iter();
        let keys = keys_to_show(repos, ask)?;
        let mut builds: BTreeMap<_, _> = repos
            .sites()
            .builds()?
            .into_iter()
            .map(|build| (build.site.clone(), builds::told(build)))
            .collect();
        let items = sites.map(|site| SiteInfo {
            build: builds.remove(&site.id),
            ..info(site, &keys, ask)
        });
        Ok(Sites {
            items: items.collect(),
        })
    }
}

/// Also those that ran out not long ago, so that people see why a website stopped working.
fn keys_to_show(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Vec<SiteKeyRow>, DbFault> {
    let since = ask.now.checked_sub(MONTH).unwrap_or(ask.now);
    repos.sites().site_keys(since)
}

fn info(site: SiteRow, keys: &[SiteKeyRow], ask: &Ask<'_>) -> SiteInfo {
    let keys = keys.iter().filter(|key| key.facts.site == site.id);
    let keys = keys.map(|key| SiteKeyInfo {
        site_key_id: key.facts.id.clone(),
        name: key.name.clone(),
        ends_at: key.facts.ends_at,
        ends_soon: key.facts.ends_at <= after(ask.now, MONTH),
    });
    let keys = keys.collect();
    let origins = site.origins.iter().map(|origin| SiteOrigin {
        origin: origin.as_str().to_owned(),
        keeps_sign_in: origin.is_one_site_with(ask.origin),
    });
    SiteInfo {
        origins: origins.collect(),
        site_id: site.id,
        studio_id: site.studio,
        name: site.name,
        returns: site.returns,
        allows: site.allows,
        keys,
        build: None,
        version: site.version,
    }
}

fn changed(site: Id<Site>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::SiteChanged { site };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

impl Command for CreateSite {
    type Done = SiteCreated;
    const FACTS: Facts = Facts {
        name: "create_site",
        path: "/api/v1/sites/create",
        title: "Add a website",
        description: "Lets the pages at some web addresses speak for the studio: sign visitors in with an emailed code, book, and take payments in our payment box. Any script on those pages can do the same for a visitor who is signed in there.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            studio_id: None,
            name: "Our website".into(),
            origins: vec!["https://www.example.com".into()],
            returns: vec!["https://www.example.com/thank-you".into()],
            allows: SiteAllows {
                sign_in: true,
                payment: true,
            },
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(edits()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SiteCreated, Stop> {
        if let Some(studio) = &self.studio_id
            && !repos.company().has_studio(studio)?
        {
            return Err(ProblemCode::NotFound.into());
        }
        if repos.sites().list()?.len() >= MOST_SITES {
            return Err(ProblemCode::WrongMoment.into());
        }
        let typed = Said {
            name: self.name.as_typed(),
            origins: &self.origins,
            returns: &self.returns,
            allows: self.allows,
        };
        let read = read(&typed, None, repos, ask)?;
        let site_id: Id<Site> = ask.new_id()?;
        let row = SiteRow {
            id: site_id.clone(),
            studio: self.studio_id.clone(),
            name: read.name,
            origins: read.origins,
            returns: read.returns,
            allows: self.allows,
            version: 1,
        };
        repos.sites().add(&row, ask.now)?;
        changed(row.id, repos, ask)?;
        Ok(SiteCreated { site_id })
    }
}

impl Command for ChangeSite {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_site",
        path: "/api/v1/sites/change",
        title: "Change a website",
        description: "Replaces the name and the addresses of a website, and what a visitor may do there. Whoever is signed in at an address that is taken away is signed out there.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        let CreateSite {
            name,
            origins,
            returns,
            allows,
            ..
        } = CreateSite::example();
        Self {
            site_id: Id::example(1),
            name,
            origins,
            returns,
            allows,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(edits()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let site = find(&self.site_id, repos)?;
        let typed = Said {
            name: self.name.as_typed(),
            origins: &self.origins,
            returns: &self.returns,
            allows: self.allows,
        };
        let read = read(&typed, Some(&site.id), repos, ask)?;
        let row = SiteRow {
            name: read.name,
            origins: read.origins,
            returns: read.returns,
            allows: self.allows,
            version: self.version,
            ..site
        };
        kept(repos.sites().change(&row)?)?;
        // Whoever is signed in at an address that is no longer there.
        let stay = if row.allows.sign_in {
            row.origins.as_slice()
        } else {
            &[]
        };
        repos
            .site_sessions()
            .end_elsewhere(&row.id, stay, ask.now)?;
        changed(row.id, repos, ask)
    }
}

impl Command for RemoveSite {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_site",
        path: "/api/v1/sites/remove",
        title: "Remove a website",
        description: "Its pages can show what anyone may see, and no longer sign in, book or sell. Whoever is signed in there is signed out. The website itself stays as it is.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            site_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(edits()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let site = find(&self.site_id, repos)?.id;
        repos.sites().remove(&site, ask.now)?;
        repos.sites().stop_build(&site)?;
        repos.site_sessions().end_elsewhere(&site, &[], ask.now)?;
        let event = DomainEvent::SiteRemoved { site };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

impl Command for CreateSiteKey {
    type Done = SiteKeyMade;
    const FACTS: Facts = Facts {
        name: "create_site_key",
        path: "/api/v1/sites/keys/create",
        title: "Make a key for a website's server",
        description: "For a website whose own server asks us for its visitors. The key opens the rules of the flags (`get_flag_rules`) and the flags that no page may ask for, and it is the client secret with which the server signs visitors in by OpenID Connect (the issuer is `/oidc` at our address, the client id is the id of the website). It opens nothing else. With it, our limits count each visitor and not the server as one. The server sends it in `Openmind-Site-Key` when it signs visitors in, starts a checkout or asks for flags, with the address of the website in `Origin` and the visitor's one network address, without a port, in `Openmind-Visitor`. It is shown once, and must never stand in a page. A website has five at most.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            site_id: Id::example(1),
            name: "Our server".into(),
            days: 365.into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(edits()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SiteKeyMade, Stop> {
        let site = find(&self.site_id, repos)?.id;
        let mut form = Form::default();
        let name = form.words("name", &self.name);
        form.finish()?;
        let keys = repos.sites().site_keys(ask.now)?;
        if keys.iter().filter(|key| key.facts.site == site).count() >= MOST_KEYS {
            return Err(ProblemCode::WrongMoment.into());
        }
        let ends_at = after(
            ask.now,
            SignedDuration::from_hours(i64::from(self.days.get()).saturating_mul(24)),
        );
        let facts = KeyFacts {
            id: ask.new_id()?,
            site,
            // The key says its end in whole seconds.
            ends_at: Timestamp::from_second(ends_at.as_second()).unwrap_or(ends_at),
        };
        let row = SiteKeyRow { facts, name };
        repos.sites().add_site_key(&row, ask.now)?;
        changed(row.facts.site.clone(), repos, ask)?;
        Ok(SiteKeyMade {
            key: Token(site_key(&ask.secrets.root, &row.facts)),
            site_key_id: row.facts.id,
            ends_at: row.facts.ends_at,
        })
    }
}

impl Command for EndSiteKey {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_site_key",
        path: "/api/v1/sites/keys/end",
        title: "End a key of a website's server",
        description: "The key stops working at once. A server that still sends it is refused, so give it the new one first.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            site_key_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(edits()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut keys = keys_to_show(repos, ask)?.into_iter();
        let key = keys.find(|key| key.facts.id == self.site_key_id);
        let facts = key.ok_or(ProblemCode::NotFound)?.facts;
        repos.sites().end_site_key(&facts.id, ask.now)?;
        changed(facts.site, repos, ask)
    }
}

/// Whether a request with this key, for a page at this address, comes from the server of that
/// website. A server is told about a wrong key, or it would never find out why its visitors are
/// slowed down.
pub fn serves(
    store: &dyn Store,
    (key, origin): (&str, Option<&str>),
    root: &RootKey,
    now: Timestamp,
) -> Result<bool, DbFault> {
    let Some(facts) = read_site_key(root, key, now) else {
        return Ok(false);
    };
    let mut serves = false;
    store.look(&mut |repos| {
        let keys = repos.sites().site_keys(now)?;
        let sites = repos.sites().list()?;
        let site = sites.iter().find(|site| site.id == facts.site);
        let origins = site.map(|site| site.origins.as_slice()).unwrap_or_default();
        let is_here = origins.iter().any(|own| Some(own.as_str()) == origin);
        serves = is_here && keys.iter().any(|key| key.facts == facts);
        Ok(())
    })?;
    Ok(serves)
}
