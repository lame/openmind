//! Short links: `/l/<code>` leads to a page, and tells that page where the visitor came from.

use jiff::Timestamp;
use openmind_contract::links::{ChangeShortLink, CreateShortLink, ShortLinkInfo, ShortLinks};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need};
use openmind_core::discount::check_discount;
use openmind_core::slug::Slug;
use openmind_ports::database::DbFault;
use openmind_ports::repos::experiments::LinkRow;
use openmind_ports::repos::{DomainEvent, Ending, Repos, Store};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::codes::own_code;
use super::{check_plan, makes};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::form::Form;

/// Where the short links live on this instance.
pub const FOLDER: &str = "/l/";
/// Without the letters that look like others in print: i, l, o and u.
const LETTERS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
/// The source and medium of a sale with a discount code of the plan, but no link of it.
const BY_CODE: &str = "code";
const LETTERS_IN_A_CODE: usize = 7;

fn new_code(ask: &Ask<'_>) -> String {
    let random = ask.random::<LETTERS_IN_A_CODE>();
    let letters = random.iter().filter_map(|byte| {
        let place = usize::from(byte % 32);
        LETTERS.get(place).copied().map(char::from)
    });
    letters.collect()
}

fn info(row: LinkRow, ask: &Ask<'_>) -> ShortLinkInfo {
    ShortLinkInfo {
        link: format!("{}{FOLDER}{}", ask.origin, row.code),
        code: row.code,
        target: row.target,
        source: row.source.as_str().to_owned(),
        medium: row.medium.as_str().to_owned(),
        plan_id: row.plan,
        discount_code: row.discount.map(|(_, code)| code.as_str().to_owned()),
        clicks: row.clicks,
    }
}

/// The page of a short link with its campaign tags, and one click more. `None` for no such link. A
/// discount code that does not work any more, or not yet, stays behind.
pub fn follow(store: &dyn Store, code: &str, now: Timestamp) -> Result<Option<String>, DbFault> {
    let mut address = None;
    store.change(&mut |repos| {
        if let Some(link) = repos.links().get(code)? {
            repos.links().count_click(code)?;
            let tag = match &link.plan {
                Some(plan) => repos.marketing().plan_tag(plan)?,
                None => None,
            };
            let discount = working_code(&link, repos, now)?;
            address = Some(tagged(&link, tag.as_ref(), discount));
        }
        Ok(Ending::Keep)
    })?;
    Ok(address)
}

/// The code that the link brings along, if anyone can still use it.
fn working_code<'link>(
    link: &'link LinkRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<Option<&'link str>, DbFault> {
    let Some((id, code)) = &link.discount else {
        return Ok(None);
    };
    let row = repos.discounts().get(id)?;
    let (used, _) = repos.discounts().uses(id, None)?;
    let works = row.is_some_and(|row| check_discount(&row.facts((used, 0)), now).is_ok());
    Ok(works.then_some(code.as_str()))
}

/// Adds the tags that analytics everywhere know, and the discount code. One that the page already has
/// stays.
fn tagged(link: &LinkRow, campaign: Option<&Slug>, discount: Option<&str>) -> String {
    let (page, part) = match link.target.split_once('#') {
        Some((page, part)) => (page, Some(part)),
        None => (link.target.as_str(), None),
    };
    let mut address = page.to_owned();
    let tags = [
        ("utm_source", Some(link.source.as_str())),
        ("utm_medium", Some(link.medium.as_str())),
        ("utm_campaign", campaign.map(Slug::as_str)),
        ("discount", discount),
    ];
    for (name, value) in tags {
        let has = |sign: char| page.contains(&format!("{sign}{name}="));
        let Some(value) = value.filter(|_| !has('?') && !has('&')) else {
            continue;
        };
        let sign = if address.contains('?') { '&' } else { '?' };
        address = format!("{address}{sign}{name}={value}");
    }
    match part {
        Some(part) => format!("{address}#{part}"),
        None => address,
    }
}

fn read_target(form: &mut Form, typed: &str) -> String {
    let target = form.web_address("target", Some(typed)).unwrap_or_default();
    form.must_be_there("target", &target);
    target
}

fn note(code: String, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let event = DomainEvent::ShortLinkChanged { code };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListShortLinks {}

impl Query for ListShortLinks {
    type Answer = ShortLinks;
    const FACTS: Facts = Facts {
        name: "list_short_links",
        path: "/api/v1/marketing/links",
        title: "Short links",
        description: "The short links with the pages they lead to and how often each was opened.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ShortLinks, Stop> {
        let rows = repos.links().list()?.into_iter();
        Ok(ShortLinks {
            items: rows.map(|row| info(row, ask)).collect(),
        })
    }
}

impl Command for CreateShortLink {
    type Done = ShortLinkInfo;
    const FACTS: Facts = Facts {
        name: "create_short_link",
        path: "/api/v1/marketing/links/create",
        title: "Make a short link",
        description: "Makes a short link to a page, for a post, an email or a printed code. It counts how often it is opened and tells the page where the visitor came from.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Draft),
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            target: "https://www.example.com/classes".into(),
            source: "instagram".into(),
            medium: "social".into(),
            plan_id: None,
            discount_id: None,
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ShortLinkInfo, Stop> {
        let mut form = Form::default();
        let target = read_target(&mut form, self.target.as_typed());
        let source = form.take("source", &self.source);
        let medium = form.take("medium", &self.medium);
        // Those words stand for sales that no link brought.
        form.check(
            "source",
            self.source != BY_CODE.into() || self.medium != BY_CODE.into(),
        );
        form.finish()?;
        check_plan(self.plan_id.as_ref(), repos)?;
        let brings = self.discount_id.as_ref();
        let discount = brings.map(|id| own_code(id, repos, ask)).transpose()?;
        let row = LinkRow {
            code: new_code(ask),
            target,
            plan: self.plan_id.clone(),
            source: source?,
            medium: medium?,
            discount: discount.map(|row| (row.id, row.code)),
            clicks: 0,
        };
        repos.links().add(&row, ask.now)?;
        note(row.code.clone(), repos, ask)?;
        Ok(info(row, ask))
    }
}

impl Command for ChangeShortLink {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_short_link",
        path: "/api/v1/marketing/links/change",
        title: "Lead a short link elsewhere",
        description: "Leads a short link to another page. What is already posted or printed leads there too.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::Publish),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            code: "7k3mx9a".to_owned(),
            target: "https://www.example.com/workshops".into(),
        }
    }

    fn needs(&self) -> Need {
        makes()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let mut form = Form::default();
        let target = read_target(&mut form, self.target.as_typed());
        form.finish()?;
        let row = repos.links().get(&self.code)?;
        let row = row.ok_or(ProblemCode::NotFound)?;
        repos.links().lead_to(&row.code, &target)?;
        note(row.code, repos, ask)?;
        Ok(Done {})
    }
}
