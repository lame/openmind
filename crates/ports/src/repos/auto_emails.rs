//! Emails that send themselves.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::auto_emails::AutoLetter;
use openmind_core::auto_email::{AutoOffer, ClientFacts, Had, Occasion};
use openmind_core::campaign::DeliveryState;
use openmind_core::id::{AutoEmail, Id, MediaItem, Merchant, Pass, Person, Studio};

use super::Saved;
use crate::database::DbFault;

/// How a studio wants one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoEmailRow {
    pub studio: Id<Studio>,
    pub occasion: Occasion,
    pub is_on: bool,
    pub number: u16,
    pub link: Option<String>,
    pub letters: BTreeMap<String, AutoLetter>,
    /// The first stands above the words, the others below.
    pub pictures: Vec<Id<MediaItem>>,
    pub offer: Option<AutoOffer>,
    /// Where this instance was when it was turned on, such as `https://studio.example`.
    pub origin: Option<String>,
    pub approved_by: Option<Id<Person>>,
    pub version: u32,
}

/// How many of one kind went out for a studio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentAuto {
    pub studio: Id<Studio>,
    pub occasion: Occasion,
    pub count: u32,
}

/// One email to one person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoEmailToOne {
    pub id: Id<AutoEmail>,
    pub studio: Id<Studio>,
    pub person: Id<Person>,
    pub occasion: Occasion,
    pub pass: Option<Id<Pass>>,
    pub state: DeliveryState,
    /// The day it was planned.
    pub on: Date,
    /// When it was first handed over, if it was.
    pub first_sent_at: Option<Timestamp>,
}

/// How many gave one answer, or took what was offered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnsweredAuto {
    pub studio: Id<Studio>,
    pub occasion: Occasion,
    /// `None`: they took it.
    pub answer: Option<String>,
    pub count: u32,
}

/// What an email offered when it went out. A later change of the settings takes nothing back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Promise {
    pub offer: AutoOffer,
    /// Also by an earlier email about the same pass.
    pub is_taken: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnswerRow {
    pub occasion: Occasion,
    pub answer: String,
    pub note: Option<String>,
    pub at: Timestamp,
}

/// Which clients are worth a look. What is left out can't be due for the email it is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Near {
    /// Whose first visit was between these days.
    First(Date, Date),
    Last(Date, Date),
    PassEnds(Date, Date),
    /// Who came at least so many times lately.
    Visits(u16),
}

/// Among whom to look, and when.
#[derive(Clone, Copy, Debug)]
pub struct AmongClients<'a> {
    pub merchant: &'a Id<Merchant>,
    pub now: Timestamp,
    /// Visits before it do not count as lately.
    pub lately_from: Date,
    /// Passes that ended before it are over.
    pub passes_from: Date,
}

/// Someone, with what decides about these emails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NearClient {
    pub person: Id<Person>,
    /// Which studio writes to them: the last they came to, or their own.
    pub studio: Option<Id<Studio>>,
    pub facts: ClientFacts,
    /// Whether they have an address, and emails arrive there.
    pub has_mailbox: bool,
}

pub trait AutoEmailRepo {
    fn settings(&self) -> Result<Vec<AutoEmailRow>, DbFault>;
    /// One with version 0 is new. Any other is written only if the version is still that of the row.
    fn set(&self, row: &AutoEmailRow) -> Result<Saved, DbFault>;
    /// How many went out since then, by studio and kind.
    fn sent(&self, since: Timestamp) -> Result<Vec<SentAuto>, DbFault>;

    /// The next ones after someone, by their id. Some of them may not be due after all.
    fn near(
        &self,
        among: AmongClients<'_>,
        near: Near,
        after: Option<&Id<Person>>,
        most: u32,
    ) -> Result<Vec<Id<Person>>, DbFault>;
    /// `None` for someone who is no client any more.
    fn client(
        &self,
        among: AmongClients<'_>,
        person: &Id<Person>,
    ) -> Result<Option<NearClient>, DbFault>;

    /// All that went out to someone or is about to, but for this one.
    fn had(&self, person: &Id<Person>, but: Option<&Id<AutoEmail>>) -> Result<Vec<Had>, DbFault>;
    /// `false` if they had the same one already.
    fn add(&self, one: &AutoEmailToOne, once_key: &str, now: Timestamp) -> Result<bool, DbFault>;
    fn get(&self, id: &Id<AutoEmail>) -> Result<Option<AutoEmailToOne>, DbFault>;
    /// Notes that it is about to be handed over, and what it offers. The first time stays, also of the
    /// offer.
    fn hand_over(
        &self,
        id: &Id<AutoEmail>,
        offer: Option<&AutoOffer>,
        now: Timestamp,
    ) -> Result<(), DbFault>;
    /// How many of the company failed since then, and since the last one that was taken.
    fn failed_in_a_row(&self, since: Timestamp) -> Result<u32, DbFault>;
    /// It did not get through, for sure, so it is as if it had never been handed over.
    fn take_back(&self, id: &Id<AutoEmail>) -> Result<(), DbFault>;
    fn settle(
        &self,
        id: &Id<AutoEmail>,
        state: DeliveryState,
        now: Timestamp,
    ) -> Result<(), DbFault>;
    /// It is not true any more, so it was never meant. If it comes true again, it can go out.
    fn drop_it(&self, id: &Id<AutoEmail>) -> Result<(), DbFault>;

    fn promise(&self, one: &AutoEmailToOne) -> Result<Option<Promise>, DbFault>;
    /// Whether they took more time on the pass it is about, from any email.
    fn has_more_time(&self, one: &AutoEmailToOne) -> Result<bool, DbFault>;
    fn take(&self, id: &Id<AutoEmail>, now: Timestamp) -> Result<(), DbFault>;
    /// Replaces an earlier answer to the same email.
    fn answer(
        &self,
        id: &Id<AutoEmail>,
        answer: &str,
        note: Option<&str>,
        now: Timestamp,
    ) -> Result<(), DbFault>;
    fn is_answered(&self, id: &Id<AutoEmail>) -> Result<bool, DbFault>;
    fn answers_of(&self, person: &Id<Person>) -> Result<Vec<AnswerRow>, DbFault>;
    /// Each answer, and what was taken, since then. The most frequent first.
    fn answered(&self, since: Timestamp) -> Result<Vec<AnsweredAuto>, DbFault>;

    fn pause_we_miss_you(&self, person: &Id<Person>, now: Timestamp) -> Result<(), DbFault>;
    fn end_pause(&self, person: &Id<Person>) -> Result<(), DbFault>;
    fn is_paused(&self, person: &Id<Person>) -> Result<bool, DbFault>;
}
