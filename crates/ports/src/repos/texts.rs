//! The accounts that text messages are sent through, what was sent, and who wants them.

use jiff::Timestamp;
use openmind_core::card_account::AccountState;
use openmind_core::consent::Consent;
use openmind_core::contact::Phone;
use openmind_core::id::{Connection, EffectRow, Id, Merchant, Person};
use openmind_core::texting::{Registration, TextKind, TextState};
use serde::{Deserialize, Serialize};

use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextAccountRow {
    pub id: Id<Connection>,
    pub merchant: Id<Merchant>,
    /// Its name at the provider, which is no secret.
    pub account: String,
    /// What opens it. `None` once it is removed.
    pub sealed: Option<String>,
    pub state: AccountState,
    pub registration: Registration,
    /// Whether answers are brought to us.
    pub hears: bool,
    pub checked_at: Timestamp,
    /// The most parts of texts in a month.
    pub monthly_parts: u32,
}

/// One text, without its words and without the number it went to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextRow {
    /// What asked for it, so it is sent once.
    pub effect: Id<EffectRow>,
    pub person: Id<Person>,
    pub merchant: Id<Merchant>,
    pub kind: TextKind,
    /// "2027-01", where the merchant is.
    pub month: String,
    pub parts: u32,
    pub state: TextState,
    pub outside_id: Option<String>,
    pub at: Timestamp,
}

/// Texts about what someone booked or gives, or news and offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextPurpose {
    Service,
    Marketing,
}

pub trait TextRepo {
    /// Without those that were removed.
    fn text_accounts(&self) -> Result<Vec<TextAccountRow>, DbFault>;
    /// Adds it, or keeps what is new.
    fn keep_text_account(&self, row: &TextAccountRow, now: Timestamp) -> Result<(), DbFault>;

    /// The limit that a merchant set last, also for an account that is removed by now.
    fn last_limit(&self, merchant: &Id<Merchant>) -> Result<Option<u32>, DbFault>;

    fn text(&self, effect: &Id<EffectRow>) -> Result<Option<TextRow>, DbFault>;
    fn keep_text(&self, row: &TextRow) -> Result<(), DbFault>;
    /// It never left.
    fn forget_text(&self, effect: &Id<EffectRow>) -> Result<(), DbFault>;
    /// How many parts a merchant pays for in a month, with those that are on their way.
    fn parts_in(&self, merchant: &Id<Merchant>, month: &str) -> Result<u32, DbFault>;
    /// How many first texts someone was sent since then.
    fn welcomes_since(&self, person: &Id<Person>, since: Timestamp) -> Result<u32, DbFault>;
    /// Whether anything went out to someone since then.
    fn was_texted(&self, person: &Id<Person>, since: Timestamp) -> Result<bool, DbFault>;

    /// Where someone gets texts.
    fn phone(&self, person: &Id<Person>) -> Result<Option<Phone>, DbFault>;
    /// Everyone who gets them at this number.
    fn at_phone(&self, phone: &Phone) -> Result<Vec<Id<Person>>, DbFault>;

    fn text_consent(
        &self,
        person: &Id<Person>,
        purpose: TextPurpose,
    ) -> Result<Option<Consent>, DbFault>;
    fn set_text_consent(
        &self,
        person: &Id<Person>,
        purpose: TextPurpose,
        consent: &Consent,
    ) -> Result<(), DbFault>;
}
