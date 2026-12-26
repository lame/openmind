//! Waivers and questions that clients answer before a visit.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::form::{Answers, FormBody, FormKind};
use openmind_core::id::{ClientForm, FormAnswer, Id, Person, Service, Studio};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Before a visit of what a form is asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "snake_case",
    deny_unknown_fields
)]
pub enum AskedFor {
    /// Also of what is offered later.
    Everything,
    /// With none it is asked of nobody.
    Services { service_ids: Vec<Id<Service>> },
}

/// Makes a form, not yet published and asked of nobody.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateForm {
    pub kind: FormKind,
    /// What staff call it.
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    pub content: FormBody,
    /// After so many days it has to be filled in again. Without it, never.
    #[serde(default)]
    #[schemars(range(min = 1, max = 3650))]
    pub valid_days: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FormCreated {
    pub form_id: Id<ClientForm>,
}

/// Replaces the name and the draft. What is published stays as it is until the draft is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeForm {
    pub form_id: Id<ClientForm>,
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    pub content: FormBody,
    #[serde(default)]
    #[schemars(range(min = 1, max = 3650))]
    pub valid_days: Option<u16>,
    pub version: u32,
}

/// Whether those who filled in an earlier edition do it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SignAgain {
    Everyone,
    /// The change means nothing new, such as a corrected word.
    Nobody,
}

/// Puts the draft before people. It says once more what the draft says, so whoever agrees to it sees
/// the text that people will sign.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PublishForm {
    pub form_id: Id<ClientForm>,
    /// If the draft says something else, nothing is published.
    pub content: FormBody,
    #[serde(default)]
    #[schemars(range(min = 1, max = 3650))]
    pub valid_days: Option<u16>,
    pub sign_again: SignAgain,
    pub version: u32,
}

/// Says before which visits a form is asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetFormServices {
    pub form_id: Id<ClientForm>,
    pub asked_for: AskedFor,
    pub version: u32,
}

/// It is asked no longer. What was signed stays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveForm {
    pub form_id: Id<ClientForm>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FormEdition {
    pub edition: u32,
    pub content: FormBody,
    pub valid_days: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FormInfo {
    pub form_id: Id<ClientForm>,
    pub kind: FormKind,
    pub name: String,
    pub asked_for: AskedFor,
    pub published: Option<FormEdition>,
    /// Newer than what is published.
    pub draft: Option<FormEdition>,
    /// To send with the next change.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Forms {
    pub items: Vec<FormInfo>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyForms {
    /// Someone they look after.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FormToSign {
    pub form_id: Id<ClientForm>,
    pub edition: u32,
    pub kind: FormKind,
    pub content: FormBody,
    /// The start of the first visit it is asked for.
    #[schemars(with = "String")]
    pub before: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SignedForm {
    pub form_answer_id: Id<FormAnswer>,
    pub form_id: Id<ClientForm>,
    pub kind: FormKind,
    /// By language.
    pub title: BTreeMap<String, String>,
    #[schemars(with = "String")]
    pub signed_at: Timestamp,
    #[schemars(with = "Option<String>")]
    pub expires_at: Option<Timestamp>,
    /// On paper, which staff saw.
    pub on_paper: bool,
    /// If not, it is over, or there is a newer edition that everyone signs again.
    pub counts: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyForms {
    pub to_sign: Vec<FormToSign>,
    /// The newest first.
    pub signed: Vec<SignedForm>,
}

/// Fills in a form for the caller, or for someone they look after.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SignForm {
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    pub form_id: Id<ClientForm>,
    /// The one they read.
    pub edition: u32,
    #[serde(default)]
    pub answers: Answers,
    /// The full name of whoever signs. A waiver needs it.
    #[serde(default)]
    #[schemars(length(max = 80))]
    pub signed_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FormSigned {
    pub form_answer_id: Id<FormAnswer>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyForm {
    pub form_answer_id: Id<FormAnswer>,
}

/// A form as it was signed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FilledForm {
    pub kind: FormKind,
    pub content: FormBody,
    /// `None` if nothing was asked, if it was on paper, or if they are kept no longer.
    pub answers: Option<Answers>,
    /// Questions that were answered, but whoever asks may not see how.
    pub hidden: Vec<String>,
    pub signed_name: Option<String>,
    /// Someone who looks after them signed.
    pub by_guardian: bool,
    pub on_paper: bool,
    #[schemars(with = "String")]
    pub signed_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClientForms {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MissingForm {
    pub form_id: Id<ClientForm>,
    pub edition: u32,
    pub kind: FormKind,
    /// By language.
    pub title: BTreeMap<String, String>,
    #[schemars(with = "String")]
    pub before: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClientForms {
    pub missing: Vec<MissingForm>,
    /// The newest first.
    pub signed: Vec<SignedForm>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetClientForm {
    pub studio_id: Id<Studio>,
    pub form_answer_id: Id<FormAnswer>,
}

/// The desk saw the form signed on paper.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NotePaperForm {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    pub form_id: Id<ClientForm>,
    /// The one on the paper.
    pub edition: u32,
}
