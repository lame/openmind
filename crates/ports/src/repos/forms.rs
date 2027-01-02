//! Forms, who has to fill them in, and what was signed.

use std::collections::BTreeSet;

use jiff::Timestamp;
use openmind_core::form::{FormBody, FormKind};
use openmind_core::id::{ClientForm, FormAnswer, Id, Person, Service, Session, StoredFile};

use super::Saved;
use super::media::FileRow;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormRow {
    pub id: Id<ClientForm>,
    pub kind: FormKind,
    pub name: String,
    /// If not, only for the services that are named.
    pub for_everything: bool,
    pub published: Option<Published>,
    pub version: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Published {
    pub edition: u32,
    /// What was signed of an earlier one counts no longer.
    pub counts_from: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditionRow {
    pub form: Id<ClientForm>,
    pub edition: u32,
    pub body: FormBody,
    pub valid_days: Option<u16>,
}

/// A form that someone has yet to fill in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedRow {
    pub kind: FormKind,
    pub edition: EditionRow,
    /// The start of the first visit it is asked for.
    pub before: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignedHow {
    /// By themselves or a guardian.
    Here(Id<Person>),
    /// On paper, which this person saw.
    OnPaper(Id<Person>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnswerRow {
    pub id: Id<FormAnswer>,
    pub form: Id<ClientForm>,
    pub edition: u32,
    pub person: Id<Person>,
    pub how: SignedHow,
    /// Sealed for this id. `None` if nothing was asked, on paper, or once they are forgotten.
    pub answers: Option<String>,
    pub signed_name: Option<String>,
    pub signed_at: Timestamp,
    pub expires_at: Option<Timestamp>,
}

/// One that was signed, with its form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedRow {
    pub answer: AnswerRow,
    pub kind: FormKind,
    pub body: FormBody,
    /// Of an edition that still counts. It may be over all the same.
    pub is_current: bool,
    /// How many pages of the paper are kept.
    pub pages: u32,
}

pub trait FormRepo {
    /// Those that are not archived, by name.
    fn forms(&self) -> Result<Vec<FormRow>, DbFault>;
    /// Those that are still offered.
    fn form_services(&self, form: &Id<ClientForm>) -> Result<Vec<Id<Service>>, DbFault>;
    fn latest_edition(&self, form: &Id<ClientForm>) -> Result<Option<EditionRow>, DbFault>;
    fn edition(&self, form: &Id<ClientForm>, edition: u32) -> Result<Option<EditionRow>, DbFault>;
    fn add_form(&self, form: &FormRow, now: Timestamp) -> Result<(), DbFault>;
    /// Writes only if the version is still that of the row, and adds one to it.
    fn change_form(&self, form: &FormRow) -> Result<Saved, DbFault>;
    /// Adds a draft, or replaces the one with this number. What is published never changes.
    fn keep_draft(&self, draft: &EditionRow) -> Result<(), DbFault>;
    fn publish_edition(
        &self,
        form: &Id<ClientForm>,
        edition: u32,
        now: Timestamp,
    ) -> Result<(), DbFault>;
    fn set_form_services(
        &self,
        form: &Id<ClientForm>,
        services: &BTreeSet<Id<Service>>,
    ) -> Result<(), DbFault>;
    fn archive_form(&self, form: &Id<ClientForm>, now: Timestamp) -> Result<(), DbFault>;

    /// What this person has yet to fill in before what they have booked. A form that is good for
    /// a few days is asked only once signing it now covers the visit.
    fn asked_of(&self, person: &Id<Person>, now: Timestamp) -> Result<Vec<AskedRow>, DbFault>;
    /// Who of a session has yet to fill something in. Nobody once it is over.
    fn unsigned(
        &self,
        session: &Id<Session>,
        now: Timestamp,
    ) -> Result<BTreeSet<Id<Person>>, DbFault>;
    /// The newest first.
    fn signed_by(&self, person: &Id<Person>, most: u32) -> Result<Vec<SignedRow>, DbFault>;
    fn signed(&self, id: &Id<FormAnswer>) -> Result<Option<SignedRow>, DbFault>;
    /// How many this person signed after `since`.
    fn count_signed(&self, person: &Id<Person>, since: Timestamp) -> Result<usize, DbFault>;
    fn add_answer(&self, row: &AnswerRow) -> Result<(), DbFault>;
    /// Those noted on paper that still count and have no page, the newest first.
    fn unscanned(&self, person: &Id<Person>, now: Timestamp) -> Result<Vec<SignedRow>, DbFault>;
    /// The pages of one, in their order.
    fn pages(&self, id: &Id<FormAnswer>) -> Result<Vec<FileRow>, DbFault>;
    /// Adds a page after the others. The file is about the client.
    fn add_page(&self, answer: &AnswerRow, file: &FileRow, now: Timestamp) -> Result<(), DbFault>;
    /// Puts a new file in the place of a page.
    fn replace_page(
        &self,
        before: &Id<StoredFile>,
        answer: &AnswerRow,
        file: &FileRow,
        now: Timestamp,
    ) -> Result<(), DbFault>;
    fn remove_pages(&self, id: &Id<FormAnswer>) -> Result<(), DbFault>;
    /// Takes back that it was signed.
    fn remove_answer(&self, id: &Id<FormAnswer>) -> Result<(), DbFault>;
    /// Whether this person leads a session that this client booked and that ends after `since`.
    fn teaches(
        &self,
        instructor: &Id<Person>,
        client: &Id<Person>,
        since: Timestamp,
    ) -> Result<bool, DbFault>;
}
