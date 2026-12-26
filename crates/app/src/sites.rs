//! The studio's own websites. A page may only do something for a visitor if its address stands
//! here, and only a person can write it down.

use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sites::{
    ChangeSite, CreateSite, RemoveSite, SiteAllows, SiteCreated, SiteInfo, SiteOrigin, Sites,
};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Site};
use openmind_core::site::{NotAnOrigin, Origin};
use openmind_ports::repos::sites::SiteRow;
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::form::{Form, LONGEST_NAME};
use crate::places::kept;

const MOST_ORIGINS: usize = 10;
const MOST_RETURNS: usize = 20;
/// Of one company. A franchise has one for each studio at most times.
const MOST_SITES: usize = 200;

/// The same people as for the rest of the company's settings, also for the site of one studio.
fn edits() -> Need {
    Need::Can(Permission::CompanyEdit, Scope::Company)
}

fn find(id: &Id<Site>, repos: &dyn Repos) -> Result<SiteRow, Stop> {
    let mut sites = repos.sites().list()?.into_iter();
    let site = sites.find(|site| site.id == *id);
    Ok(site.ok_or(ProblemCode::NotFound)?)
}

struct Typed<'a> {
    name: &'a str,
    origins: &'a [String],
    returns: &'a [String],
    allows: SiteAllows,
}

struct Read {
    name: String,
    origins: Vec<Origin>,
    returns: Vec<String>,
}

fn read(
    typed: &Typed<'_>,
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
    let returns = returns.filter_map(|address| form.web_address("returns", Some(address)));
    let returns = returns.collect();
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

fn origins(form: &mut Form, typed: &[String], others: &[SiteRow], ask: &Ask<'_>) -> Vec<Origin> {
    const FIELD: &str = "origins";
    if typed.len() > MOST_ORIGINS {
        form.refuse(FIELD, FieldCode::TooLong);
    }
    let mut origins: Vec<Origin> = Vec::new();
    for text in typed.iter().take(MOST_ORIGINS) {
        match text.parse::<Origin>() {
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
        Ok(Sites {
            items: sites.map(|site| info(site, ask)).collect(),
        })
    }
}

fn info(site: SiteRow, ask: &Ask<'_>) -> SiteInfo {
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
            name: "Our website".to_owned(),
            origins: vec!["https://www.example.com".to_owned()],
            returns: vec!["https://www.example.com/thank-you".to_owned()],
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
        let typed = Typed {
            name: &self.name,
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
        let typed = Typed {
            name: &self.name,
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
        repos.site_sessions().end_elsewhere(&site, &[], ask.now)?;
        let event = DomainEvent::SiteRemoved { site };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
