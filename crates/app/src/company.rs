//! Who the company is.

use openmind_contract::company::{ChangeCompany, CompanyChanged};
use openmind_contract::instance::{API, Brand, Instance};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::locale::Locale;
use openmind_ports::repos::{Company, DomainEvent, Repos, Saved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};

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

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Instance, Stop> {
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let others = repos.company().studio_locales()?;
        let others = others
            .iter()
            .filter(|locale| **locale != company.default_locale);
        Ok(Instance {
            languages: std::iter::once(&company.default_locale)
                .chain(others)
                .map(|locale| locale.as_str().to_owned())
                .collect(),
            name: company.name,
            brand: company.brand,
            api: API,
            features: Vec::new(),
        })
    }
}

const LONGEST_NAME: usize = 80;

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
            name: "Harbour Yoga".to_owned(),
            default_language: "en".to_owned(),
            brand: Brand {
                color: Some("#336699".to_owned()),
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
            .add(DomainEvent::CompanyChanged { version }, ask.actor, ask.now)?;
        Ok(CompanyChanged { version })
    }
}

/// Every wrong field at once, so a form can show them together.
fn checked(input: &ChangeCompany) -> Result<Company, Refusal> {
    let name = input.name.trim();
    let color = input.brand.color.as_deref();
    let language: Result<Locale, _> = input.default_language.parse();
    let mut wrong = Vec::new();
    if name.is_empty() {
        wrong.push(("name", FieldCode::Missing));
    }
    if name.chars().count() > LONGEST_NAME {
        wrong.push(("name", FieldCode::TooLong));
    }
    if !color.is_none_or(is_color) {
        wrong.push(("brand.color", FieldCode::WrongForm));
    }
    if language.is_err() {
        wrong.push(("default_language", FieldCode::WrongForm));
    }
    match language {
        Ok(default_locale) if wrong.is_empty() => Ok(Company {
            name: name.to_owned(),
            default_locale,
            brand: input.brand.clone(),
            version: input.version,
        }),
        Ok(_) | Err(_) => Err(Refusal::fields(&wrong)),
    }
}

fn is_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
}
