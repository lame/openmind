//! Private sessions: what can be booked, when, and with whom.

use jiff::civil::Date;
use jiff::civil::Time;
use std::collections::BTreeMap;
use std::num::NonZeroU16;

use jiff::Timestamp;
use openmind_core::appointment::{Deposit, HeldAt, PaidWhen, TimeRules, Way};
use openmind_core::id::{
    AppointmentOption, Booking, ClientPlace, Id, Pass, Person, Product, Room, Service, Studio,
};
use openmind_core::looks::As;
use openmind_core::money::Cents;
use openmind_core::schedule::Day;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::bookings::AgreedFees;
use crate::schedule::When;
use crate::typed::{Line, Typed, Within};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OptionCopy {
    /// Such as "60 minutes".
    pub name: Line<1, 80>,
    /// One or two sentences for a list.
    #[serde(default)]
    pub summary: Line<0, 300>,
}

/// Someone who gives the session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OptionStaff {
    pub person_id: Id<Person>,
    /// What it costs with them. Nothing means the same as with everyone else.
    #[serde(default)]
    pub own_product_id: Option<Id<Product>>,
}

/// One way to have a private service, such as "60 minutes, alone, at the studio".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OptionPlan {
    /// A service of the kind `appointment`.
    pub service_id: Id<Service>,
    /// A single visit. Its price is what the session costs.
    pub product_id: Id<Product>,
    /// By language. It must have the company's own.
    pub copy: BTreeMap<String, OptionCopy>,
    pub minutes: Within<u32, 5, 1440>,
    /// How many the client can bring, and the client too.
    pub people_max: Within<u16, 1, 50>,
    pub held_at: HeldAt,
    /// Minutes to set up. They block the calendar, and clients do not see them.
    #[serde(default)]
    pub before_minutes: Within<u16, 0, 240>,
    #[serde(default)]
    pub after_minutes: Within<u16, 0, 240>,
    pub way: Way,
    pub paid: PaidWhen,
    /// How many days someone has to pay the bill. Only for `invoice`, and needed there.
    #[serde(default)]
    #[schemars(range(min = 1, max = 90))]
    pub pay_days: Option<NonZeroU16>,
    /// Only for `deposit`, and needed there.
    #[serde(default)]
    pub deposit: Option<Deposit>,
    /// Visits it takes from a pass, however many people come.
    pub uses: NonZeroU16,
    /// The lowest is shown first.
    #[serde(default)]
    pub position: u32,
    /// Any one of these is used. None means that no room is needed.
    #[serde(default)]
    #[schemars(length(max = 50))]
    pub room_ids: Vec<Id<Room>>,
    #[schemars(length(min = 1, max = 100))]
    pub staff: Vec<OptionStaff>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateAppointmentOption {
    pub option: OptionPlan,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AppointmentOptionCreated {
    pub appointment_option_id: Id<AppointmentOption>,
}

/// Replaces all of it. What is booked stays as it was booked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeAppointmentOption {
    pub appointment_option_id: Id<AppointmentOption>,
    pub option: OptionPlan,
    /// As it was read. A change by someone else meanwhile is refused, not undone.
    pub version: u32,
}

/// It can no longer be booked. What is booked stays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveAppointmentOption {
    pub appointment_option_id: Id<AppointmentOption>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OfficeOptions {
    pub items: Vec<OfficeOption>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OfficeOption {
    pub appointment_option_id: Id<AppointmentOption>,
    pub option: OptionPlan,
    /// To send with the next change. It differs once anything in it does.
    pub version: u32,
}

/// What clients can book or ask for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AppointmentOptions {
    pub items: Vec<AppointmentOptionInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AppointmentOptionInfo {
    pub appointment_option_id: Id<AppointmentOption>,
    pub service_id: Id<Service>,
    pub copy: BTreeMap<String, OptionCopy>,
    pub minutes: u32,
    pub people_max: u16,
    pub held_at: HeldAt,
    pub way: Way,
    pub paid: PaidWhen,
    /// For `invoice`: how many days there are to pay the bill.
    pub pay_days: Option<NonZeroU16>,
    /// For `deposit`: what is paid when it is booked, and when it is lost.
    pub deposit: Option<Deposit>,
    /// Visits it takes from a pass.
    pub uses: NonZeroU16,
    /// Three letters, such as `USD`.
    pub currency: String,
    /// What everyone pays now for the whole session.
    pub price: Option<Cents>,
    /// Tax is added to the price, and to the deposit.
    pub adds_tax: bool,
    /// Without it, nobody can pay on the web, so a client needs a pass where it is paid at booking.
    pub takes_cards: bool,
    /// Those that the company shows.
    pub instructors: Vec<OptionInstructor>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OptionInstructor {
    pub instructor_id: Id<Person>,
    /// What it costs with them, where that differs.
    pub own_price: Option<Cents>,
}

/// When hours count.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum OnDays {
    Every {
        weekday: Day,
    },
    Only {
        /// Such as `2027-01-05`.
        day: Typed<Date>,
    },
}

/// Hours in which someone can be booked, on the studio's clock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenHours {
    pub on: OnDays,
    /// Such as `09:30`.
    pub from: Typed<Time>,
    /// `00:00` is the end of the day.
    pub until: Typed<Time>,
    /// False takes these hours out of the usual ones, only for a single day.
    pub open: bool,
}

/// When one person can be booked in a studio, and how they want it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetBookableHours {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookableHours {
    pub hours: Vec<OpenHours>,
    /// To send when the hours are set. It differs once any of them does.
    pub hours_version: u32,
    pub rules: TimeRules,
    /// To send when the rules are set.
    pub rules_version: u32,
}

/// Replaces all hours of one person in one studio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetBookableHours {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    #[schemars(length(max = 500))]
    pub hours: Vec<OpenHours>,
    /// The `hours_version` as it was read. A change by someone else meanwhile is refused, not undone.
    pub version: u32,
}

/// Replaces how one person wants to be booked. It counts in every studio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetTimeRules {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    pub rules: TimeRules,
    /// The `rules_version` as it was read.
    pub version: u32,
}

/// The times that are free for a private session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListFreeTimes {
    pub studio_id: Id<Studio>,
    pub appointment_option_id: Id<AppointmentOption>,
    /// Such as `2027-01-04`.
    pub from: Typed<Date>,
    /// Included. At most 31 days in all.
    pub to: Typed<Date>,
    /// Only with them.
    #[serde(default)]
    pub instructor_id: Option<Id<Person>>,
    /// Someone the caller looks after.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    /// Where, if the option is held at the client's place. One of the client's own places.
    #[serde(default)]
    pub client_place_id: Option<Id<ClientPlace>>,
    /// A private session of theirs that is to be moved. It stays with whoever it is with, and where
    /// it is, and its own time counts as free.
    #[serde(default)]
    pub moving: Option<Id<Booking>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FreeTimes {
    /// The studio's clock, which every `when` is of.
    pub time_zone: String,
    pub items: Vec<FreeTimeInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FreeTimeInfo {
    pub when: When,
    /// Who it would be with, if the company shows them.
    pub instructor_id: Option<Id<Person>>,
    /// `ask_first` when this time can only be asked for.
    pub way: Way,
}

/// Books a free time. The session and its place are made together, or not at all.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BookAppointment {
    pub studio_id: Id<Studio>,
    pub appointment_option_id: Id<AppointmentOption>,
    #[schemars(with = "As<Timestamp>")]
    pub starts_at: Timestamp,
    /// Nothing means anyone who is free.
    #[serde(default)]
    pub instructor_id: Option<Id<Person>>,
    /// Someone the caller looks after. Without it, the caller.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    /// Without it, the best one.
    #[serde(default)]
    pub pass_id: Option<Id<Pass>>,
    /// Where, if the option is held at the client's place. One of the client's own places.
    #[serde(default)]
    pub client_place_id: Option<Id<ClientPlace>>,
    /// What they agreed to have charged to their card. Counts only on our own pages.
    #[serde(default)]
    pub agrees_to_fees: Option<AgreedFees>,
}

/// The same for a client, at any time that the instructor and a room are free.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BookAppointmentForClient {
    pub studio_id: Id<Studio>,
    pub appointment_option_id: Id<AppointmentOption>,
    #[schemars(with = "As<Timestamp>")]
    pub starts_at: Timestamp,
    pub instructor_id: Id<Person>,
    pub person_id: Id<Person>,
    /// Without it, the best one. Without any pass, they pay at the session.
    #[serde(default)]
    pub pass_id: Option<Id<Pass>>,
    /// Leave their passes alone.
    #[serde(default)]
    pub pays_at_desk: bool,
    /// Where, if the option is held at the client's place. One of the client's own places.
    #[serde(default)]
    pub client_place_id: Option<Id<ClientPlace>>,
}

/// Moves a private session of the caller, or of someone they look after, to another free time.
/// What was paid stays with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveAppointment {
    pub booking_id: Id<Booking>,
    #[schemars(with = "As<Timestamp>")]
    pub starts_at: Timestamp,
    /// Nothing means whoever it is with now.
    #[serde(default)]
    pub instructor_id: Option<Id<Person>>,
}

/// The same for a client, at any time that the instructor and a room are free.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveAppointmentForClient {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
    #[schemars(with = "As<Timestamp>")]
    pub starts_at: Timestamp,
    #[serde(default)]
    pub instructor_id: Option<Id<Person>>,
    /// The `version` of the session as it was read. A change by someone else meanwhile is refused,
    /// not undone. Nothing means that nobody looks.
    #[serde(default)]
    pub version: Option<u32>,
}
