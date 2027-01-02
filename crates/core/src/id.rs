//! Ids that know what they name, so one can never be passed for another.
//!
//! ```compile_fail,E0308
//! use openmind_core::id::{Id, Person, Session};
//! fn book(_session: &Id<Session>) {}
//! fn wrong(person: &Id<Person>) {
//!     book(person);
//! }
//! ```

use std::borrow::Cow;
use std::fmt;
use std::marker::PhantomData;
use std::str::FromStr;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// What an id names. Its prefix is the start of every such id.
pub trait Kind: Copy + Ord + std::hash::Hash + fmt::Debug {
    const PREFIX: &'static str;
}

macro_rules! kinds {
    ($($name:ident = $prefix:literal),+ $(,)?) => {
        $(
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub enum $name {}
            impl Kind for $name {
                const PREFIX: &'static str = $prefix;
            }
        )+

        #[cfg(test)]
        const PREFIXES: &[&str] = &[$($prefix),+];
    };
}

kinds! {
    Merchant = "mer",
    Studio = "stu",
    Person = "per",
    Session = "ses",
    Tag = "tag",
    CourseRun = "crn",
    CourseEnrolment = "enr",
    AppointmentOption = "opt",
    AppointmentRequest = "req",
    StandingTime = "std",
    Substitution = "sub",
    ClientPlace = "plc",
    ClientForm = "frm",
    FormAnswer = "fan",
    Pass = "pas",
    Product = "prd",
    Price = "prc",
    TaxRate = "tax",
    Discount = "dsc",
    CreditMove = "crd",
    GiftCard = "gft",
    Order = "ord",
    OrderLine = "oln",
    Payment = "pay",
    Refund = "rfd",
    Payout = "pyt",
    CashCount = "csh",
    Expense = "xpn",
    PayAgreement = "agr",
    PayStatement = "stm",
    PayExtra = "xtr",
    JournalEntry = "jrn",
    EffectRow = "eff",
    ApiClient = "apc",
    ApiGrant = "grt",
    AuthSession = "aus",
    DeskComputer = "dkc",
    Challenge = "cha",
    Company = "com",
    ContactPoint = "cnt",
    RoleGrant = "rol",
    Experiment = "exp",
    ExperimentVersion = "exv",
    FlagPlan = "fpl",
    FlagTrigger = "ftr",
    FlagTest = "fts",
    Channel = "chn",
    MarketingPlan = "mpl",
    Idea = "ide",
    SocialPost = "pst",
    Campaign = "cmp",
    AutoEmail = "aem",
    MediaItem = "med",
    SocialFeed = "fed",
    StoredFile = "fil",
    CustomRole = "cro",
    ClientLevel = "lev",
    PersonLevel = "ple",
    Location = "loc",
    Room = "roo",
    Service = "svc",
    Series = "ser",
    Booking = "bkg",
    PassUse = "use",
    ChangeSet = "chg",
    Backup = "bak",
    Generation = "gen",
    Membership = "mbr",
    PaymentMethod = "pmt",
    CardReader = "rdr",
    Connection = "con",
    Task = "tsk",
    TaskLane = "tln",
    TaskKind = "tkd",
    TimeLine = "tim",
    Project = "prj",
    Site = "sit",
    SiteSession = "sis",
    Import = "imp",
    Export = "xpt",
    Note = "nte",
    SiteKey = "sik",
    WebhookTarget = "whk",
    Video = "vid",
    LiveEvent = "liv",
    LiveGuest = "lvg",
}

/// Letters and digits without i, l, o and u, in the order of their ASCII codes. So ids sort by the
/// time they were made.
const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
const BODY: usize = 26;

/// Made by [`id_text`] through the `IdSource` port, or read by `parse`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id<K: Kind>(String, PhantomData<K>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAnId;

impl fmt::Display for NotAnId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not an id of the kind asked for")
    }
}

impl std::error::Error for NotAnId {}

impl<K: Kind> FromStr for Id<K> {
    type Err = NotAnId;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let body = text
            .strip_prefix(K::PREFIX)
            .and_then(|rest| rest.strip_prefix('_'))
            .ok_or(NotAnId)?;
        if body.len() != BODY || !body.bytes().all(|byte| ALPHABET.contains(&byte)) {
            return Err(NotAnId);
        }
        Ok(Self(text.to_owned(), PhantomData))
    }
}

impl<K: Kind> Id<K> {
    /// The same id each time, for examples and tests. No real one is this old.
    pub fn example(number: u8) -> Self {
        let text = id_text(K::PREFIX, u64::from(number), [0; 10]);
        Self(text, PhantomData)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// When it was made, in milliseconds, as [`id_text`] wrote it.
    pub fn made_at_ms(&self) -> u64 {
        let body = self.0.bytes().skip(K::PREFIX.len().saturating_add(1));
        let bits = body.fold(0_u128, |bits, letter| {
            let five = ALPHABET.iter().position(|known| *known == letter);
            (bits << 5) | u128::try_from(five.unwrap_or_default()).unwrap_or_default()
        });
        u64::try_from((bits >> 80) & 0xffff_ffff_ffff).unwrap_or_default()
    }
}

impl<K: Kind> fmt::Display for Id<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<K: Kind> fmt::Debug for Id<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<K: Kind> Serialize for Id<K> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.0)
    }
}

impl<'de, K: Kind> Deserialize<'de> for Id<K> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        // The message does not repeat what was sent.
        Cow::<str>::deserialize(from)?
            .parse()
            .map_err(de::Error::custom)
    }
}

impl<K: Kind> JsonSchema for Id<K> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("Id_{}", K::PREFIX).into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "pattern": format!("^{}_[0-9a-z]{{{BODY}}}$", K::PREFIX),
        })
    }
}

/// The text of a new id: the prefix, then 48 bits of time and 80 random bits, five bits a letter.
pub fn id_text(prefix: &str, epoch_ms: u64, random: [u8; 10]) -> String {
    let random = random
        .iter()
        .fold(0_u128, |bits, byte| (bits << 8) | u128::from(*byte));
    let bits = (u128::from(epoch_ms & 0xffff_ffff_ffff) << 80) | random;
    let letters = (0..BODY).rev().filter_map(|place| {
        let five = (bits >> (place.saturating_mul(5))) & 31;
        ALPHABET.get(usize::try_from(five).ok()?)
    });
    format!(
        "{prefix}_{}",
        letters
            .map(|letter| char::from(*letter))
            .collect::<String>()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn prefixes_are_different_and_short() {
        let mut seen = PREFIXES.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), PREFIXES.len());
        assert!(PREFIXES.iter().all(|prefix| prefix.len() == 3));
    }

    #[test]
    fn refuses_what_is_not_an_id_of_this_kind() {
        let person = id_text("per", 1, [7; 10]);
        assert!(person.parse::<Id<Person>>().is_ok());
        assert_eq!(person.parse::<Id<Session>>(), Err(NotAnId));
        for text in [
            "",
            "per_",
            "per",
            "per_1",
            &person.to_uppercase(),
            &format!("{person}0"),
        ] {
            assert_eq!(text.parse::<Id<Person>>(), Err(NotAnId), "{text}");
        }
    }

    #[test]
    fn every_made_id_reads_back() {
        proptest!(|(at in 0_u64..1 << 48, random: [u8; 10])| {
            let text = id_text(Person::PREFIX, at, random);
            let id: Id<Person> = text.parse().unwrap();
            prop_assert_eq!(id.as_str(), text);
            prop_assert_eq!(id.made_at_ms(), at);
        });
    }

    #[test]
    fn an_id_goes_over_the_wire_as_text_and_only_as_its_kind() {
        let text = id_text("per", 1, [7; 10]);
        let json = format!("\"{text}\"");
        let id: Id<Person> = serde_json::from_str(&json).unwrap();
        assert_eq!(serde_json::to_string(&id).unwrap(), json);
        let wrong = serde_json::from_str::<Id<Session>>(&json).unwrap_err();
        assert!(!wrong.to_string().contains(&text));
    }

    #[test]
    fn a_later_id_sorts_after() {
        proptest!(|(at in 0_u64..(1 << 48) - 1, a: [u8; 10], b: [u8; 10])| {
            let later = at.saturating_add(1);
            prop_assert!(id_text("per", at, a) < id_text("per", later, b));
        });
    }
}
