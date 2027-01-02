//! Waivers and questions before a visit. A missing form never stops a booking or a visit: the
//! client is asked for it, and the desk sees that it is missing.

pub mod scans;
pub mod signing;

use std::collections::{BTreeMap, BTreeSet};

use openmind_contract::forms::{
    ArchiveForm, AskedFor, ChangeForm, CreateForm, FormCreated, FormEdition, FormInfo, Forms,
    PublishForm, SetFormServices, SignAgain,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::typed::Within;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::form::{
    FormBody, FormCopy, FormKind, LONGEST_VALID_DAYS, Question, QuestionKind,
};
use openmind_core::id::{ClientForm, Id, Service};
use openmind_ports::repos::forms::{EditionRow, FormRow, Published};
use openmind_ports::repos::{DomainEvent, Repos, Saved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::form::{Form, LONGEST_NAME};

const LONGEST_TEXT: usize = 20_000;
const LONGEST_QUESTION: usize = 500;
const LONGEST_OPTION: usize = 200;
const MOST_FORMS: usize = 50;

fn runs_offer() -> Need {
    Need::Can(Permission::OfferEdit, Scope::Company)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListForms {}

fn shown(row: EditionRow) -> FormEdition {
    FormEdition {
        edition: row.edition,
        content: row.body,
        valid_days: row.valid_days,
    }
}

fn info(row: FormRow, repos: &dyn Repos) -> Result<FormInfo, Stop> {
    let current = row.published.map(|one| one.edition);
    let published = current.map(|edition| repos.forms().edition(&row.id, edition));
    let latest = repos.forms().latest_edition(&row.id)?;
    let draft = latest.filter(|latest| Some(latest.edition) != current);
    let asked_for = if row.for_everything {
        AskedFor::Everything
    } else {
        AskedFor::Services {
            service_ids: repos.forms().form_services(&row.id)?,
        }
    };
    Ok(FormInfo {
        published: published.transpose()?.flatten().map(shown),
        draft: draft.map(shown),
        form_id: row.id,
        kind: row.kind,
        name: row.name,
        asked_for,
        version: row.version,
    })
}

impl Query for ListForms {
    type Answer = Forms;
    const FACTS: Facts = Facts {
        name: "list_forms",
        path: "/api/v1/forms/office",
        title: "The forms for clients",
        description: "The waivers and questions that clients are asked for before a visit, with what is published and what is still a draft.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Forms, Stop> {
        let rows = repos.forms().forms()?.into_iter();
        let items = rows.map(|row| info(row, repos));
        Ok(Forms {
            items: items.collect::<Result<_, _>>()?,
        })
    }
}

fn tidy(form: &mut Form, said: &mut BTreeMap<String, String>, longest: usize) {
    for text in said.values_mut() {
        *text = form.text("content.questions", text, longest);
    }
}

fn read_question(form: &mut Form, question: &Question) -> Question {
    let mut question = question.clone();
    tidy(form, &mut question.ask, LONGEST_QUESTION);
    match &mut question.kind {
        QuestionKind::Text | QuestionKind::YesNo => {}
        QuestionKind::OneOf { options } => {
            for option in options {
                tidy(form, option, LONGEST_OPTION);
            }
        }
    }
    question
}

fn read_copy(form: &mut Form, copy: &FormCopy) -> FormCopy {
    FormCopy {
        title: form.text("content.copy.title", &copy.title, LONGEST_NAME),
        text: form.lines("content.copy.text", &copy.text, LONGEST_TEXT),
    }
}

/// What staff wrote.
struct Said<'a> {
    form: Id<ClientForm>,
    kind: FormKind,
    name: &'a str,
    body: &'a FormBody,
    valid_days: Option<u16>,
}

impl Said<'_> {
    /// The name, and the draft with this number.
    fn read(self, edition: u32, repos: &dyn Repos) -> Result<(String, EditionRow), Stop> {
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let others = repos.forms().forms()?;
        let others = others.iter().filter(|other| other.id != self.form);
        let mut form = Form::default();
        let name = form.new_name("name", self.name, others.map(|other| other.name.as_str()));
        form.languages("content.copy", &self.body.copy, &company.default_locale);
        form.check("content.questions", self.body.questions_fit());
        let days = self.valid_days;
        let lasts = days.is_none_or(|days| (1..=LONGEST_VALID_DAYS).contains(&days));
        form.check("valid_days", lasts);
        let copy = self.body.copy.iter();
        let copy = copy.map(|(language, copy)| (language.clone(), read_copy(&mut form, copy)));
        let copy: BTreeMap<_, _> = copy.collect();
        // Nobody signs an empty page.
        let has_text = copy.values().all(|copy| !copy.text.is_empty());
        form.check(
            "content.copy.text",
            self.kind != FormKind::Waiver || has_text,
        );
        let has_questions = !self.body.questions.is_empty();
        form.check(
            "content.questions",
            self.kind != FormKind::Intake || has_questions,
        );
        let questions = self.body.questions.iter();
        let questions = questions.map(|question| read_question(&mut form, question));
        let questions = questions.collect();
        form.finish()?;
        let draft = EditionRow {
            form: self.form,
            edition,
            body: FormBody { copy, questions },
            valid_days: self.valid_days,
        };
        Ok((name, draft))
    }
}

/// One that is still asked for.
fn form(id: &Id<ClientForm>, repos: &dyn Repos) -> Result<FormRow, Stop> {
    let mut rows = repos.forms().forms()?.into_iter();
    Ok(rows
        .find(|row| row.id == *id)
        .ok_or(ProblemCode::NotFound)?)
}

fn change(row: &FormRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    if repos.forms().change_form(row)? == Saved::SomeoneElseChangedIt {
        return Err(ProblemCode::ChangedMeanwhile.into());
    }
    note(row.id.clone(), repos, ask)
}

fn note(form: Id<ClientForm>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::FormChanged { form };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

fn example_body() -> FormBody {
    let said = |text: &str| BTreeMap::from([("en".to_owned(), text.to_owned())]);
    let copy = FormCopy {
        title: "Before your first visit".to_owned(),
        text: "It helps your instructor to know.".to_owned(),
    };
    FormBody {
        copy: BTreeMap::from([("en".to_owned(), copy)]),
        questions: vec![Question {
            key: "injuries".to_owned(),
            ask: said("Is there anything we should be careful with?"),
            kind: QuestionKind::Text,
            required: false,
            sensitive: true,
        }],
    }
}

impl Command for CreateForm {
    type Done = FormCreated;
    const FACTS: Facts = Facts {
        name: "create_form",
        path: "/api/v1/forms/create",
        title: "Add a form",
        description: "Adds a waiver or questions for clients, as a draft. Nobody sees it until it is published and asked for.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            kind: FormKind::Intake,
            name: "Health questions".into(),
            content: example_body(),
            valid_days: Some(365.into()),
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FormCreated, Stop> {
        if repos.forms().forms()?.len() >= MOST_FORMS {
            return Err(Refusal::wrong("name").into());
        }
        let said = Said {
            form: ask.new_id()?,
            kind: self.kind,
            name: self.name.as_typed(),
            body: &self.content,
            valid_days: self.valid_days.map(Within::get),
        };
        let (name, draft) = said.read(1, repos)?;
        let row = FormRow {
            id: draft.form.clone(),
            kind: self.kind,
            name,
            for_everything: false,
            published: None,
            version: 1,
        };
        repos.forms().add_form(&row, ask.now)?;
        repos.forms().keep_draft(&draft)?;
        note(row.id.clone(), repos, ask)?;
        Ok(FormCreated { form_id: row.id })
    }
}

impl Command for ChangeForm {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_form",
        path: "/api/v1/forms/change",
        title: "Change a form",
        description: "Replaces the name of a form and its draft. Clients go on seeing what was published last, until the draft is published too.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            form_id: Id::example(1),
            name: "Health questions".into(),
            content: example_body(),
            valid_days: Some(365.into()),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = form(&self.form_id, repos)?;
        let latest = repos.forms().latest_edition(&row.id)?;
        let latest = latest.ok_or(ProblemCode::NotFound)?.edition;
        let is_published = row.published.is_some_and(|one| one.edition == latest);
        let said = Said {
            form: row.id.clone(),
            kind: row.kind,
            name: self.name.as_typed(),
            body: &self.content,
            valid_days: self.valid_days.map(Within::get),
        };
        let edition = latest.saturating_add(u32::from(is_published));
        let (name, draft) = said.read(edition, repos)?;
        let row = FormRow {
            name,
            version: self.version,
            ..row
        };
        let done = change(&row, repos, ask)?;
        repos.forms().keep_draft(&draft)?;
        Ok(done)
    }
}

impl Command for PublishForm {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "publish_form",
        path: "/api/v1/forms/publish",
        title: "Publish a form",
        description: "Puts the draft of a form before clients from now on. If its meaning changed, everyone fills it in again before their next visit. It takes the text of the draft once more, and is refused if the draft says something else.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            form_id: Id::example(1),
            content: example_body(),
            valid_days: Some(365.into()),
            sign_again: SignAgain::Everyone,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = form(&self.form_id, repos)?;
        let latest = repos.forms().latest_edition(&row.id)?;
        let latest = latest.ok_or(ProblemCode::NotFound)?;
        let edition = latest.edition;
        if row.published.is_some_and(|one| one.edition == edition) {
            return Err(ProblemCode::WrongMoment.into());
        }
        let said = Said {
            form: row.id.clone(),
            kind: row.kind,
            name: &row.name,
            body: &self.content,
            valid_days: self.valid_days.map(Within::get),
        };
        if said.read(edition, repos)?.1 != latest {
            return Err(ProblemCode::ChangedMeanwhile.into());
        }
        let counts_from = match (self.sign_again, row.published) {
            (SignAgain::Nobody, Some(before)) => before.counts_from,
            (SignAgain::Nobody, None) | (SignAgain::Everyone, _) => edition,
        };
        let row = FormRow {
            published: Some(Published {
                edition,
                counts_from,
            }),
            version: self.version,
            ..row
        };
        let done = change(&row, repos, ask)?;
        repos.forms().publish_edition(&row.id, edition, ask.now)?;
        Ok(done)
    }
}

/// `None` for everything.
fn services(
    asked_for: &AskedFor,
    repos: &dyn Repos,
) -> Result<Option<BTreeSet<Id<Service>>>, Stop> {
    let AskedFor::Services { service_ids } = asked_for else {
        return Ok(None);
    };
    let offered = repos.services().all()?;
    let is_offered = |id: &Id<Service>| offered.iter().any(|service| service.id == *id);
    if !service_ids.iter().all(is_offered) {
        return Err(Refusal::wrong("asked_for.service_ids").into());
    }
    Ok(Some(service_ids.iter().cloned().collect()))
}

impl Command for SetFormServices {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_form_services",
        path: "/api/v1/forms/services/set",
        title: "Say when a form is asked",
        description: "Asks clients for a form before every visit, before visits of some services, or not at all.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            form_id: Id::example(1),
            asked_for: AskedFor::Everything,
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = form(&self.form_id, repos)?;
        let services = services(&self.asked_for, repos)?;
        let row = FormRow {
            for_everything: services.is_none(),
            version: self.version,
            ..row
        };
        let done = change(&row, repos, ask)?;
        let services = services.unwrap_or_default();
        repos.forms().set_form_services(&row.id, &services)?;
        Ok(done)
    }
}

impl Command for ArchiveForm {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_form",
        path: "/api/v1/forms/archive",
        title: "Remove a form",
        description: "Asks nobody for this form any longer. What was signed stays.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            form_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let id = form(&self.form_id, repos)?.id;
        repos.forms().archive_form(&id, ask.now)?;
        note(id, repos, ask)
    }
}
