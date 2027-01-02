//! The people a company knows, for its staff.

use jiff::civil::Date;
use openmind_core::contact::{Email, Phone};
use openmind_core::id::{ClientLevel, ContactPoint, Id, Person, PersonLevel, Tag};
use openmind_core::locale::Locale;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::bookings::PassInfo;
use crate::typed::{Line, Typed, or_blank};

/// Whether a list of people has those who work here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StaffInList {
    /// With everyone else.
    #[default]
    Too,
    /// Only clients.
    Without,
    /// Nobody else.
    Only,
}

/// Everyone who is not archived, by family name. With `search`, those who fit best, archived or not.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPeople {
    /// The start of a name, an email, or the end of a phone number. At least two letters.
    #[serde(default)]
    pub search: Option<String>,
    /// Only those who have this tag. Not together with `search`.
    #[serde(default)]
    pub tag_id: Option<Id<Tag>>,
    /// Only for the whole list: a search or a tag finds everyone.
    #[serde(default)]
    pub staff: StaffInList,
    /// Each line also gets what they come with, and when they last came.
    #[serde(default)]
    pub at_a_glance: bool,
    /// The `next` of the page before.
    #[serde(default)]
    pub after: Option<Id<Person>>,
    #[serde(default)]
    #[schemars(range(min = 1, max = 200))]
    pub limit: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct People {
    pub items: Vec<PersonLine>,
    /// Asks for the page that follows, if there is one.
    pub next: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PersonLine {
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    /// The main one.
    pub email: Option<String>,
    pub phone: Option<String>,
    pub tag_ids: Vec<Id<Tag>>,
    pub archived: bool,
    /// Where the app loads their photo from, if there is one. No program can.
    pub photo: Option<String>,
    /// Only in a list that was asked for with `at_a_glance`.
    pub glance: Option<Glance>,
}

/// What one wants to know of a client before opening their page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Glance {
    /// Those they can come with today, the oldest first, and after them those on hold, whose `state`
    /// says so. Not one that is used up or still to begin: all of them are in the passes of that
    /// person.
    pub passes: Vec<PassInfo>,
    /// The day, at the studio. Also from the system before this one.
    #[schemars(with = "Option<String>")]
    pub last_visit: Option<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetPerson {
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PersonRecord {
    pub person_id: Id<Person>,
    pub details: PersonDetails,
    /// Where the app loads their photo from, if there is one. No program can.
    pub photo: Option<String>,
    pub archived: bool,
    /// They work here, so only owners and admins change how to reach them.
    pub is_staff: bool,
    pub contacts: Vec<Contact>,
    /// Those who look after this person.
    pub guardians: Vec<Guardianship>,
    /// Those this person looks after.
    pub dependents: Vec<Guardianship>,
    pub tag_ids: Vec<Id<Tag>>,
    pub levels: Vec<HeldClientLevel>,
    /// To send with the next change.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PersonDetails {
    pub given_name: Line<1, 80>,
    #[serde(default)]
    pub family_name: Line<0, 80>,
    #[serde(default)]
    pub pronouns: Line<0, 40>,
    /// The day of birth, such as `1990-06-30`.
    #[serde(default, deserialize_with = "or_blank")]
    pub born_on: Option<Typed<Date>>,
    /// The language they want to read, such as `en` or `es-US`.
    #[serde(default, deserialize_with = "or_blank")]
    pub language: Option<Typed<Locale>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Contact {
    pub contact_point_id: Id<ContactPoint>,
    pub address: ContactAddress,
    /// The one that messages go to.
    pub main: bool,
    /// They sign in with it.
    pub signs_in: bool,
    /// It was written down later, and does not open an account that keeps a card, answers to forms or
    /// their scans.
    /// They sign in as before and prove it, or a manager lets them in with it.
    pub kept_closed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContactAddress {
    Email {
        email: Typed<Email>,
    },
    /// With the country's code, such as `+1`.
    Phone {
        phone: Typed<Phone>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Guardianship {
    /// The other of the two.
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    pub can_book: bool,
    pub can_pay: bool,
}

/// A level that staff gave by hand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HeldClientLevel {
    pub person_level_id: Id<PersonLevel>,
    pub client_level_id: Id<ClientLevel>,
    pub name: String,
    #[schemars(with = "Option<String>")]
    pub last_day: Option<Date>,
}

/// Adds someone. Look first whether they are here already.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreatePerson {
    pub details: PersonDetails,
    #[serde(default, deserialize_with = "or_blank")]
    pub email: Option<Typed<Email>>,
    #[serde(default, deserialize_with = "or_blank")]
    pub phone: Option<Typed<Phone>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PersonCreated {
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangePerson {
    pub person_id: Id<Person>,
    pub details: PersonDetails,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchivePerson {
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestorePerson {
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddContact {
    pub person_id: Id<Person>,
    pub address: ContactAddress,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ContactAdded {
    pub contact_point_id: Id<ContactPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveContact {
    pub person_id: Id<Person>,
    pub contact_point_id: Id<ContactPoint>,
}

/// Lets someone sign in with an email that was written down later. It forgets their saved cards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LetClientIn {
    pub person_id: Id<Person>,
    pub contact_point_id: Id<ContactPoint>,
}

/// Messages go to it from now on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MakeMainContact {
    pub person_id: Id<Person>,
    pub contact_point_id: Id<ContactPoint>,
}

/// Lets one person look after another, such as a parent and a child, or changes what they may do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetGuardian {
    pub guardian_id: Id<Person>,
    pub dependent_id: Id<Person>,
    pub can_book: bool,
    pub can_pay: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveGuardian {
    pub guardian_id: Id<Person>,
    pub dependent_id: Id<Person>,
}

/// Those whom the caller looks after, such as their children.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyFamily {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Family {
    /// Whether the caller may book and pay for them stands with each.
    pub items: Vec<Guardianship>,
}
