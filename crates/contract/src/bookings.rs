//! Booking a place, for clients and for the front desk.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::booking::policy::{
    self, BookingPolicy, FeeFor, LateRule, MissedRule, OwnCheckIn, UnpaidClass, WaitlistRule,
    WithoutPass,
};
use openmind_core::booking::{Attendance, BookingState};
use openmind_core::id::{
    AppointmentOption, Booking, ClientPlace, Id, Merchant, Pass, Person, Product, Service, Session,
    StandingTime, Studio,
};
use openmind_core::money::Cents;
use openmind_core::pass::{PassProblem, PassState};
use openmind_core::telling::EARLIEST_REMINDER_HOURS;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::forms::{FormToScan, MissingForm};
use crate::people::PersonLine;
use crate::problem::ProblemCode;
use crate::saved_cards::SavedCard;
use crate::schedule::When;

use crate::typed::{Typed, Within};

/// Books a place, or takes one that was offered. Doing it twice books it once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BookSession {
    pub session_id: Id<Session>,
    /// Someone the caller looks after. Without it, the caller.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    /// Without it, in the room if there is one.
    #[serde(default)]
    pub attendance: Option<Attendance>,
    /// Without it, the best one: for this course, of a membership, then the first to end.
    #[serde(default)]
    pub pass_id: Option<Id<Pass>>,
    /// Wait in line if it is full.
    #[serde(default)]
    pub wait: bool,
    /// What they agreed to have charged to their card. Counts only on our own pages.
    #[serde(default)]
    pub agrees_to_fees: Option<AgreedFees>,
}

/// The fees that stood beside the button when the person said yes to them, with their tax. Their
/// saved card is never charged more than this by itself. Without a yes, a fee is a bill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AgreedFees {
    #[serde(default)]
    pub late_cancel: Option<Cents>,
    #[serde(default)]
    pub no_show: Option<Cents>,
}

/// What a late cancel or a missed visit costs in this studio, before someone books.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetFeeTerms {
    pub studio_id: Id<Studio>,
    /// Someone the caller looks after. Without it, the caller.
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    /// One of theirs. Then the fees are those that count for it, such as none with a deposit.
    #[serde(default)]
    pub booking_id: Option<Id<Booking>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FeeTerms {
    /// With its tax. Nothing if there is no such fee.
    pub late_cancel: Option<Cents>,
    pub no_show: Option<Cents>,
    pub fee_for: FeeFor,
    pub currency: String,
    /// The card of the caller that a fee can be charged to, if they agree. Nothing if they have
    /// none, or if someone else pays for this person.
    pub card: Option<SavedCard>,
    /// The caller pays, and not someone else who looks after this person.
    pub is_yours: bool,
    /// With `booking_id`: what it costs in all to cancel that now. Nothing while it is free.
    pub late: Option<LateCost>,
}

/// What a late cancel takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LateLoss {
    Nothing,
    /// The visit of the pass is used up.
    Visit,
    /// They pay a fee, and keep the visit.
    Fee,
    /// The deposit is not paid back, or is still owed.
    Deposit,
    /// The whole price, on a bill.
    Price,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LateCost {
    pub loss: LateLoss,
    /// Set where the loss is a fee.
    pub fee: Option<LateFee>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LateFee {
    /// With its tax.
    pub amount: Cents,
    pub currency: String,
    /// When it is asked for. The studio can let it pass until then. Nothing once it is on a bill.
    #[schemars(with = "Option<String>")]
    pub due_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookingMade {
    pub booking_id: Id<Booking>,
    pub state: BookingState,
    /// The place is kept until then: a held one for the payment, an offered one for a yes.
    #[schemars(with = "Option<String>")]
    pub kept_until: Option<Timestamp>,
}

/// Whether the caller, or someone they look after, can book, and how it would be paid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetBookingOptions {
    pub session_id: Id<Session>,
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
    #[serde(default)]
    pub attendance: Option<Attendance>,
}

/// What booking would do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Outlook {
    UsesPass,
    PayAtDesk,
    PayNow,
    /// It is full, and there is a line to wait in.
    CanWait,
    /// There is a booking. `state` says which.
    Booked,
    /// `problem` says why.
    NotPossible,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookingOptions {
    pub outlook: Outlook,
    pub state: Option<BookingState>,
    pub booking_id: Option<Id<Booking>>,
    pub problem: Option<ProblemCode>,
    /// The first moment to book, when it is too early now.
    #[schemars(with = "Option<String>")]
    pub opens_at: Option<Timestamp>,
    /// The pass that would be used.
    pub pass_id: Option<Id<Pass>>,
    /// Every pass of the person, and whether it can be used here.
    pub passes: Vec<PassChoice>,
    /// The last moment to cancel for free.
    #[schemars(with = "String")]
    pub cancel_until: Timestamp,
    /// Whether a later cancel still uses up the visit.
    pub late_cancel_costs_visit: bool,
    /// Whoever waits is booked as soon as a place is free, which uses a visit. Otherwise, and in the
    /// time in which a cancel is not free any more, they are asked first.
    pub waitlist_books: bool,
    /// Whoever has to pay now, has a place kept until they do, or needs a pass first: what they can
    /// buy by card that gives a pass for it. Their prices are in the list of products.
    pub offers: Vec<Id<Product>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PassChoice {
    pub pass: PassInfo,
    /// Why it cannot be used. Nothing when it can.
    pub problem: Option<PassProblem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PassInfo {
    /// The bank of whoever bought it took the money back. It pays for nothing until that is settled.
    pub stopped: bool,
    pub pass_id: Id<Pass>,
    /// By language.
    pub name: BTreeMap<String, String>,
    pub state: PassState,
    /// Visits left. Nothing when there is no limit.
    pub left: Option<u32>,
    /// Visits it had at first.
    pub granted: Option<u32>,
    /// The first good day, while that is still to come. A member has the pass of the next period
    /// ahead of it.
    #[schemars(with = "Option<String>")]
    pub from: Option<Date>,
    /// The last good day, once it is known.
    #[schemars(with = "Option<String>")]
    pub until: Option<Date>,
    /// It follows the membership, so it is not changed by itself.
    pub of_membership: bool,
    /// The old system still keeps it, so it pays for nothing here yet.
    pub followed: bool,
}

/// Cancels a booking of the caller or of someone they look after. Also leaves a waitlist, and turns
/// down an offered place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelBooking {
    pub booking_id: Id<Booking>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookingCancelled {
    pub state: BookingState,
    /// The visit was given back to the pass it came from.
    pub visit_returned: bool,
    /// What they will be asked to pay for it, before tax that is added, unless the desk lets it
    /// pass.
    pub fee: Option<Cents>,
}

/// Takes a booked class to another one of the same studio. Either both happen or neither. Until the
/// last moment to cancel for free it costs nothing. After that it costs what a late cancel costs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeClass {
    pub booking_id: Id<Booking>,
    /// The class they want instead.
    pub session_id: Id<Session>,
    /// Without it, as in the class they had.
    #[serde(default)]
    pub attendance: Option<Attendance>,
    /// What they agreed to have charged to their card. Counts only on our own pages.
    #[serde(default)]
    pub agrees_to_fees: Option<AgreedFees>,
}

/// The same for a client, by staff.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeClassForClient {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
    pub session_id: Id<Session>,
    /// Without it, as in the class they had, or as the new one is held.
    #[serde(default)]
    pub attendance: Option<Attendance>,
    /// It costs nothing, however late it is.
    #[serde(default)]
    pub forgive: bool,
}

/// What it costs a client if this booking is cancelled now, or changed to another class.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetLateCost {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LateCostNow {
    /// Nothing while it is free.
    pub late: Option<LateCost>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClassChanged {
    /// The booking of the new class.
    pub booking_id: Id<Booking>,
    /// What became of the one before.
    pub before: BookingCancelled,
}

/// The classes to which a booked one can be changed now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClassesToChangeTo {
    pub booking_id: Id<Booking>,
    /// Such as `2027-01-04`.
    pub from: Typed<Date>,
    /// Included. At most 14 days in all.
    pub to: Typed<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClassesToChangeTo {
    /// The studio's clock, which every `when` is of.
    pub time_zone: String,
    /// Until then the change costs nothing.
    #[schemars(with = "String")]
    pub free_until: Timestamp,
    /// What it costs now. Nothing while it is free.
    pub late: Option<LateCost>,
    /// By time. Each has a place, and is paid as the class before.
    pub items: Vec<ClassToChangeTo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClassToChangeTo {
    pub session_id: Id<Session>,
    pub service_id: Id<Service>,
    pub when: When,
    /// Who it is with, if the company shows them.
    pub instructor_id: Option<Id<Person>>,
    /// As in the class before, if there is a place. To send with the change.
    pub attendance: Attendance,
    /// The pass that pays for it. Nothing if they pay at the desk.
    pub pass_id: Option<Id<Pass>>,
    /// The last moment to cancel it for free.
    #[schemars(with = "String")]
    pub cancel_until: Timestamp,
}

/// What the caller, or someone they look after, has booked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyBookings {
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

/// The same of any client, for staff.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClientBookings {
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Bookings {
    /// The soonest first. What was cancelled late stays here until it is over.
    pub coming: Vec<Visit>,
    /// The latest first, at most 50.
    pub past: Vec<Visit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Visit {
    pub booking_id: Id<Booking>,
    pub session_id: Id<Session>,
    pub service_id: Id<Service>,
    pub studio_id: Id<Studio>,
    /// Set for a private session.
    pub appointment_option_id: Option<Id<AppointmentOption>>,
    /// Set when it is one of a standing time. Then its visit is taken from a pass only when it can
    /// no longer be cancelled for free.
    pub standing_id: Option<Id<StandingTime>>,
    /// Who it is with, if the company shows them.
    pub instructor_id: Option<Id<Person>>,
    pub when: When,
    /// The studio's clock, which `when` is of.
    pub time_zone: String,
    pub attendance: Attendance,
    pub state: BookingState,
    #[schemars(with = "Option<String>")]
    pub kept_until: Option<Timestamp>,
    pub payment: Payment,
    /// Set while a visit of a standing time is not due yet: from then on it is taken from a pass.
    #[schemars(with = "Option<String>")]
    pub paid_from: Option<Timestamp>,
    /// The studio cancelled it. A private session that the client cancelled is not.
    pub session_cancelled: bool,
    #[schemars(with = "String")]
    pub cancel_until: Timestamp,
    /// It is a private session that the client can still take to another free time.
    pub can_move: bool,
    /// It is a class that the client can still change to another one.
    pub can_change: bool,
    /// What a late cancel cost. Only for what was cancelled late.
    pub late: Option<LateCost>,
    /// Set when it is at the client's place.
    pub client_place_id: Option<Id<ClientPlace>>,
}

/// Whoever stands at the desk now: those a search finds, or one person. One of the two is given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FindAtDesk {
    pub studio_id: Id<Studio>,
    /// The start of a name, an email, or the end of a phone number. At least two letters.
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AtDesk {
    /// Those who fit best, at most six.
    pub items: Vec<PersonAtDesk>,
}

/// A person with what the desk needs to know of them right now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PersonAtDesk {
    pub person: PersonLine,
    /// Only those that can be used now.
    pub passes: Vec<PassInfo>,
    /// In this studio, from the start of today until a week from now. The soonest first.
    pub bookings: Vec<BookingAtDesk>,
    /// What they still have to sign before what they have booked.
    pub missing_forms: Vec<MissingForm>,
    /// What they signed on paper and nobody has scanned yet.
    pub to_scan: Vec<FormToScan>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookingAtDesk {
    pub visit: Visit,
    /// They can be checked in now.
    pub check_in_open: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Payment {
    Pass,
    Order,
    /// The deposit is paid, and the rest comes once they were there.
    Deposit,
    /// There is a bill for it that nobody has paid yet.
    Bill,
    /// Still to be paid.
    Open,
    /// There is nothing to pay, such as while waiting.
    NotNeeded,
}

/// The passes of the caller, or of someone they look after.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyPasses {
    #[serde(default)]
    pub person_id: Option<Id<Person>>,
}

/// The same of any client, for staff.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListClientPasses {
    pub person_id: Id<Person>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Passes {
    pub items: Vec<PassInfo>,
}

/// What staff want when there is no place left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WhenFull {
    #[default]
    Refuse,
    Wait,
    /// Book one more than there are places.
    AddPlace,
}

/// Books a place for a client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BookForClient {
    pub studio_id: Id<Studio>,
    pub session_id: Id<Session>,
    pub person_id: Id<Person>,
    #[serde(default)]
    pub attendance: Option<Attendance>,
    /// Without it, the best one: for this course, of a membership, then the first to end. Without any pass, they pay at the desk.
    #[serde(default)]
    pub pass_id: Option<Id<Pass>>,
    /// Leave their passes alone. They pay at the desk.
    #[serde(default)]
    pub pays_at_desk: bool,
    #[serde(default)]
    pub when_full: WhenFull,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelForClient {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
    /// Give the visit back, however late it is.
    #[serde(default)]
    pub forgive: bool,
}

/// Who comes to a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetRoster {
    pub studio_id: Id<Studio>,
    pub session_id: Id<Session>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Roster {
    /// By family name. Those who wait stand last, in the order of the line.
    pub items: Vec<RosterLine>,
    /// Whether people can be checked in now.
    pub check_in_open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RosterLine {
    pub booking_id: Id<Booking>,
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    pub attendance: Attendance,
    pub state: BookingState,
    /// They are here, and said so by themselves.
    pub by_themselves: bool,
    pub payment: Payment,
    /// Set while a visit of a standing time is not due yet: from then on it is taken from a pass.
    #[schemars(with = "Option<String>")]
    pub paid_from: Option<Timestamp>,
    /// They have been to nothing here before.
    pub first_visit: bool,
    /// They have yet to fill in a form, such as the waiver. Said of nobody once the session is over.
    pub form_missing: bool,
    /// The pinned notes about them, as far as they are for the person who asks.
    pub notes: Vec<String>,
    /// What they will be asked to pay for a late cancel or a missed visit, unless you let it pass.
    pub fee: Option<WaitingFee>,
    /// Where the app loads their photo from, if there is one. No program can.
    pub photo: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WaitingFee {
    /// Before tax that is added.
    pub amount: Cents,
    pub currency: String,
    #[schemars(with = "String")]
    pub due_at: Timestamp,
}

/// Someone came.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckIn {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
}

/// What the caller, and those they may book for, have booked today in a studio where they stand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyArrival {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyArrival {
    pub studio_name: String,
    /// The studio lets people check themselves in. Otherwise `items` is empty.
    pub is_on: bool,
    /// The soonest first. Only what is held in the studio and is not over.
    pub items: Vec<ArrivingFor>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ArrivingFor {
    pub booking_id: Id<Booking>,
    pub person_id: Id<Person>,
    pub given_name: String,
    pub service_id: Id<Service>,
    /// Set for a private session.
    pub appointment_option_id: Option<Id<AppointmentOption>>,
    pub when: When,
    /// The studio's clock, which `when` is of.
    pub time_zone: String,
    pub step: ArrivalStep,
    /// From when they can check themselves in.
    #[schemars(with = "String")]
    pub opens_at: Timestamp,
    /// It is still to be paid, at the desk or with a bill.
    pub to_pay: bool,
    /// They have yet to fill in a form, such as the waiver.
    pub form_missing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArrivalStep {
    /// It is too early.
    Early,
    /// They can check in now.
    Open,
    /// It is too late to do it by themselves. The desk still can.
    Late,
    /// They are checked in.
    Here,
}

/// The caller came, or someone they may book for. Only for a booking of today, shortly before or
/// after the start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckMyselfIn {
    pub booking_id: Id<Booking>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UndoCheckIn {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
}

/// Someone did not come. The studio's rules say what becomes of the visit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MarkNoShow {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
}

/// Lets a late cancel or a no-show pass, and gives the visit back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForgiveBooking {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
}

/// Pays a booking that is still open with a pass of the client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UsePass {
    pub studio_id: Id<Studio>,
    pub booking_id: Id<Booking>,
    /// Without it, the best one: for this course, of a membership, then the first to end.
    #[serde(default)]
    pub pass_id: Option<Id<Pass>>,
}

/// What a studio decided about bookings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetBookingRules {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BookingRules {
    pub rules: RuleSet,
    /// Of the fees.
    pub currency: String,
    /// To send with the next change.
    pub version: u32,
}

/// Replaces all of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetBookingRules {
    pub studio_id: Id<Studio>,
    pub rules: RuleSet,
    pub version: u32,
}

/// Every rule of a studio about bookings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RuleSet {
    /// How many days before the start booking opens.
    pub opens_days: Within<u16, 1, { policy::YEAR }>,
    /// How many minutes before the start booking closes.
    pub closes_minutes: Within<u32, 0, { policy::ONE_WEEK }>,
    /// How many minutes before the start one can still cancel for free.
    pub cancel_minutes: Within<u32, 0, { policy::TWO_WEEKS }>,
    pub late_cancel: LateRule,
    pub no_show: MissedRule,
    /// Where `late_cancel` is `fee`: how much, before tax that is added.
    #[serde(default)]
    pub late_fee: Cents,
    #[serde(default)]
    pub no_show_fee: Cents,
    #[serde(default = "usual_fee_for")]
    pub fee_for: FeeFor,
    pub waitlist: WaitlistRule,
    /// How many can wait for one session.
    pub waitlist_most: Within<u16, 1, 500>,
    /// How long an offered place is kept.
    pub offer_minutes: Within<u32, 5, { policy::TWO_DAYS }>,
    /// In these last minutes nobody is moved up from the waitlist.
    pub quiet_minutes: Within<u32, 0, { policy::TWO_DAYS }>,
    /// Days added to a pass that ends within a week, when the studio cancels a session.
    pub extra_days: Within<u16, 0, { policy::YEAR }>,
    pub without_pass: WithoutPass,
    /// Whether someone who came to a class and did not pay gets the bill by email. It is made a day
    /// after the class, for what one visit to it costs.
    #[serde(default = "usual_unpaid_class")]
    pub unpaid_class: UnpaidClass,
    /// How many hours before the start clients are reminded by email, unless they chose for
    /// themselves. 0 is never.
    #[serde(default = "usual_reminder")]
    pub remind_hours: Within<u16, 0, { EARLIEST_REMINDER_HOURS }>,
    /// Whether clients can check themselves in with their phone, from a tag or a code at the desk.
    /// Left out, it stays as it is. An answer always names it.
    #[serde(default)]
    pub own_check_in: Option<OwnCheckIn>,
}

fn usual_fee_for() -> FeeFor {
    BookingPolicy::default().fee_for
}

fn usual_unpaid_class() -> UnpaidClass {
    BookingPolicy::default().unpaid_class
}

fn usual_reminder() -> Within<u16, 0, { EARLIEST_REMINDER_HOURS }> {
    BookingPolicy::default().remind_hours.into()
}

macro_rules! same_rules {
    ($to:ident, $source:ident, $own:expr, |$number:ident| $read:expr) => {
        $to {
            opens_days: {
                let $number = $source.opens_days;
                $read
            },
            closes_minutes: {
                let $number = $source.closes_minutes;
                $read
            },
            cancel_minutes: {
                let $number = $source.cancel_minutes;
                $read
            },
            late_cancel: $source.late_cancel,
            no_show: $source.no_show,
            late_fee: $source.late_fee,
            no_show_fee: $source.no_show_fee,
            fee_for: $source.fee_for,
            waitlist: $source.waitlist,
            waitlist_most: {
                let $number = $source.waitlist_most;
                $read
            },
            offer_minutes: {
                let $number = $source.offer_minutes;
                $read
            },
            quiet_minutes: {
                let $number = $source.quiet_minutes;
                $read
            },
            extra_days: {
                let $number = $source.extra_days;
                $read
            },
            without_pass: $source.without_pass,
            unpaid_class: $source.unpaid_class,
            remind_hours: {
                let $number = $source.remind_hours;
                $read
            },
            own_check_in: $own,
        }
    };
}

impl From<BookingPolicy> for RuleSet {
    fn from(rules: BookingPolicy) -> Self {
        same_rules!(RuleSet, rules, Some(rules.own_check_in), |number| number
            .into())
    }
}

impl RuleSet {
    /// The policy, with a rule that was left out taken from before.
    pub fn over(self, before: &BookingPolicy) -> BookingPolicy {
        let own_check_in = self.own_check_in.unwrap_or(before.own_check_in);
        // Whoever reads a request has held it against its limits before.
        same_rules!(BookingPolicy, self, own_check_in, |number| number.get())
    }
}

/// From now on this merchant runs on Openmind: its clients can book.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GoLive {
    /// It may be left out when the company has only one.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
}
