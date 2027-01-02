//! Who the company is.

use openmind_contract::company::{ChangeCompany, CompanyChanged, CompanyInfo, MerchantInfo};
use openmind_contract::instance::{API, Brand, Instance};
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::cloud::CloudAccess;
use openmind_core::locale::Locale;
use openmind_ports::database::DbFault;
use openmind_ports::repos::{Company, DomainEvent, Repos, Saved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::desk_computers::computer_here;
use crate::form::Form;
use crate::sign_in::offered;
use crate::try_out::FEATURE;

/// The words in `features` for what an account at Cloudflare is needed for.
const VIDEOS: &str = "videos";
const WEBINARS: &str = "webinars";

/// What the company speaks: its own language first, then those of its other studios.
pub fn languages(repos: &dyn Repos) -> Result<Vec<Locale>, DbFault> {
    let Some(company) = repos.company().get()? else {
        return Ok(Vec::new());
    };
    let own = company.default_locale;
    let mut others = repos.company().studio_locales()?;
    others.retain(|locale| *locale != own);
    others.insert(0, own);
    Ok(others)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInstance {}

impl Query for GetInstance {
    type Answer = Instance;
    const FACTS: Facts = Facts {
        name: "get_instance",
        // Without a version, because its answer says which versions there are.
        path: "/api/instance",
        title: "About this instance",
        description: "The company's name, look and languages, and what this instance can do.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Instance, Stop> {
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let languages = languages(repos)?;
        let variables = &ask.secrets.variables;
        let features = [
            (FEATURE, repos.try_out().is_one()?),
            (VIDEOS, CloudAccess::for_videos(variables).is_some()),
            (WEBINARS, CloudAccess::for_rooms(variables).is_some()),
        ];
        let features = features.into_iter().filter(|(_, has_it)| *has_it);
        let features = features.map(|(word, _)| word.to_owned()).collect();
        Ok(Instance {
            languages: languages
                .iter()
                .map(|locale| locale.as_str().to_owned())
                .collect(),
            sign_in_with: offered(repos)?,
            name: company.name,
            brand: company.brand,
            api: API,
            connection: ask.connection,
            features,
            desk_computer: computer_here(repos, ask)?.is_some(),
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetCompany {}

impl Query for GetCompany {
    type Answer = CompanyInfo;
    const FACTS: Facts = Facts {
        name: "get_company",
        path: "/api/v1/company",
        title: "The company",
        description: "The company's name, default language and look, with the version that its next change needs, and whether clients can book yet.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::CompanyEdit, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<CompanyInfo, Stop> {
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let merchants = repos.books().merchants()?.into_iter();
        let merchants = merchants.map(|one| MerchantInfo {
            merchant_id: one.id,
            name: one.name,
            state: one.state,
        });
        Ok(CompanyInfo {
            merchants: merchants.collect(),
            name: company.name,
            default_language: company.default_locale.as_str().to_owned(),
            brand: company.brand,
            version: company.version,
        })
    }
}

impl Command for ChangeCompany {
    type Done = CompanyChanged;
    const FACTS: Facts = Facts {
        name: "change_company",
        path: "/api/v1/company/change",
        title: "Change the company",
        description: "Replaces the company's name, default language and look.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            name: "Harbour Yoga".into(),
            default_language: "en".into(),
            brand: Brand {
                color: Some("#336699".into()),
            },
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(Need::Can(Permission::CompanyEdit, Scope::Company)))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CompanyChanged, Stop> {
        let company = checked(self)?;
        repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        if repos.company().change(&company)? == Saved::SomeoneElseChangedIt {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        let version = company.version.saturating_add(1);
        repos
            .events()
            .add(&DomainEvent::CompanyChanged { version }, ask.actor, ask.now)?;
        Ok(CompanyChanged { version })
    }
}

fn checked(input: &ChangeCompany) -> Result<Company, Refusal> {
    let mut form = Form::default();
    let name = form.words("name", &input.name);
    let color = form.take("brand.color", &input.brand.color);
    let default_locale = form.take("default_language", &input.default_language);
    form.finish()?;
    Ok(Company {
        name,
        default_locale: default_locale?,
        brand: Brand {
            color: color?.map(|color| color.into_text().into()),
        },
        version: input.version,
    })
}
