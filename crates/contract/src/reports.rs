//! How many came, who comes back, and who is behind each number.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::id::{Id, Order, Person, Product, Service, Studio};
use openmind_core::money::Cents;
use openmind_core::report::{AttendanceCounts, Every, FirstVisitCounts, PeopleBehind, SalesBehind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::Typed;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetAttendance {
    /// Nothing means every studio whose reports the caller may see.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
    /// The first day, such as `2027-01-01`.
    #[schemars(with = "Typed<Date>")]
    pub from: Date,
    /// The last day. It counts too, and is at most a year after the first.
    #[schemars(with = "Typed<Date>")]
    pub until: Date,
}

/// Only sessions that are over count.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceReport {
    /// Everything that happened until then is counted. What changed later may be missing.
    #[schemars(with = "String")]
    pub counted_until: Timestamp,
    #[schemars(with = "String")]
    pub from: Date,
    /// Not after today, on the clock of the studio.
    #[schemars(with = "String")]
    pub until: Date,
    pub total: AttendanceSum,
    pub before: AttendanceBefore,
    pub by_service: Vec<AttendanceOf>,
    /// Sessions without an instructor are in no line of it.
    pub by_instructor: Vec<AttendanceOf>,
    /// Classes only, from Monday on.
    pub by_time: Vec<AttendanceAt>,
    /// The first one first. Months without a session are left out.
    pub by_month: Vec<AttendanceInMonth>,
    /// From the system that the studio used before. In no other number here.
    pub brought: BroughtVisits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceSum {
    pub counts: AttendanceCounts,
    /// Of a hundred places in classes, how many were used. Nothing where there were no places.
    pub filled_percent: Option<u32>,
}

/// The days that this is held against: the same days as many months earlier, or, when it does not
/// begin on the first of a month, as many days right before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceBefore {
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
    pub sum: AttendanceSum,
}

/// The sessions of one service, or of one instructor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceOf {
    /// Of the service or the person.
    pub id: String,
    pub name: String,
    pub sum: AttendanceSum,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceAt {
    /// From Monday, 0, to Sunday, 6.
    pub weekday: u8,
    /// On the clock of the studio, such as "09:30".
    pub time: String,
    pub sum: AttendanceSum,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AttendanceInMonth {
    /// Such as "2027-01".
    pub month: String,
    pub sum: AttendanceSum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BroughtVisits {
    pub visits: u32,
    pub no_shows: u32,
    pub late_cancels: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetRetention {
    /// Nothing means every studio whose reports the caller may see.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
    /// The first day, such as `2027-01-01`.
    #[schemars(with = "Typed<Date>")]
    pub from: Date,
    /// The last day. It counts too, and is at most a year after the first.
    #[schemars(with = "Typed<Date>")]
    pub until: Date,
}

/// Which clients stay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RetentionReport {
    /// Everything that happened until then is counted. What changed later may be missing.
    #[schemars(with = "String")]
    pub counted_until: Timestamp,
    #[schemars(with = "String")]
    pub from: Date,
    /// Not after today, on the clock of the studio.
    #[schemars(with = "String")]
    pub until: Date,
    pub total: RetentionSum,
    /// Clients whose last pass was over in these days, with no pass or membership that lasted
    /// longer. The days before have no such number: it would always be lower, because those
    /// clients had longer to buy another.
    pub passes_ended: u32,
    pub before: RetentionBefore,
    /// New clients by the service of their first visit.
    pub by_service: Vec<FirstVisitsOf>,
    /// New clients by the instructor of their first visit.
    pub by_instructor: Vec<FirstVisitsOf>,
    /// New clients whose first visit is known from the system that the studio used before. They are in
    /// the total, and in no line by service or instructor.
    pub brought: FirstVisits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RetentionSum {
    pub first_visits: FirstVisits,
    /// Clients who became a member and were none the day before.
    pub members_joined: u32,
    /// Clients whose membership ended, and who had no other the day after.
    pub members_left: u32,
    /// Members on the last of these days, those on a break too.
    pub members_at_end: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FirstVisits {
    pub counts: FirstVisitCounts,
    /// Of a hundred new clients, how many came back. Without those who still have time to.
    pub came_back_percent: Option<u32>,
}

/// The days that this is held against, as for the attendance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RetentionBefore {
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
    pub sum: RetentionSum,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FirstVisitsOf {
    /// Of the service or the person.
    pub id: String,
    pub name: String,
    pub sum: FirstVisits,
}

/// The clients behind one number of a report, the latest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListReportPeople {
    pub number: PeopleBehind,
    /// Nothing means every studio where the caller may see both reports and clients.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
    #[schemars(with = "Typed<Date>")]
    pub from: Date,
    #[schemars(with = "Typed<Date>")]
    pub until: Date,
    /// Only for visits, no-shows, late cancels and new clients.
    #[serde(default)]
    pub service_id: Option<Id<Service>>,
    /// Only for visits, no-shows, late cancels and new clients.
    #[serde(default)]
    pub instructor_id: Option<Id<Person>>,
    /// The day and the person of the last line of the page before. Both, or neither.
    #[serde(default)]
    #[schemars(with = "Option<Typed<Date>>")]
    pub after_day: Option<Date>,
    #[serde(default)]
    pub after_person_id: Option<Id<Person>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReportPeople {
    /// Everything that happened until then is counted. What changed later may be missing.
    #[schemars(with = "String")]
    pub counted_until: Timestamp,
    pub items: Vec<ReportPerson>,
    /// Whether there are more after the last line.
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReportPerson {
    pub person_id: Id<Person>,
    pub given_name: String,
    pub family_name: String,
    /// How often in these days.
    pub times: u32,
    /// The day it happened, or the last one.
    #[schemars(with = "String")]
    pub on_day: Date,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSalesReport {
    /// Nothing means every studio where the caller may see both reports and money.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
    #[schemars(with = "Typed<Date>")]
    pub from: Date,
    #[schemars(with = "Typed<Date>")]
    pub until: Date,
}

/// What was sold, and what visits were worth. Amounts are without tax and tips, unless they say so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SalesReport {
    /// Everything that happened until then is counted. What changed later may be missing.
    #[schemars(with = "String")]
    pub counted_until: Timestamp,
    #[schemars(with = "String")]
    pub from: Date,
    /// Not after today, on the clock of the studio.
    #[schemars(with = "String")]
    pub until: Date,
    /// Of all amounts.
    pub currency: String,
    pub total: SalesSum,
    pub before: SalesBefore,
    /// The most money first. Gift cards are left out.
    pub by_product: Vec<SoldOf>,
    /// What visits were worth: each one's share of the pass or price that paid for it. Visits of
    /// memberships are worth nothing by themselves, because a membership is not paid by the visit.
    pub by_service: Vec<WorthOf>,
    /// The same by who led the session. Sessions without an instructor are in no line of it.
    pub by_instructor: Vec<WorthOf>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SalesSum {
    /// How many orders were paid.
    pub orders: u32,
    /// After discounts. Gift cards are left out, because what is bought with them counts.
    pub sold: Cents,
    pub discounts: Cents,
    /// Gift cards sold.
    pub gift_cards: Cents,
    /// Given back in these days, also of what was sold before them. Not of gift cards or tips.
    pub refunded: Cents,
    pub tips: Cents,
    pub tax: Cents,
    /// What the visits in these days were worth.
    pub visits_worth: Cents,
}

/// The days that this is held against, as for the attendance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SalesBefore {
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
    pub sum: SalesSum,
}

/// What was sold of one product.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SoldOf {
    pub product_id: Id<Product>,
    pub name: String,
    pub count: u32,
    pub sold: Cents,
    pub discounts: Cents,
    pub refunded: Cents,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorthOf {
    /// Of the service or the person.
    pub id: String,
    pub name: String,
    pub worth: Cents,
}

/// The orders behind one number of the sales, the latest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListReportSales {
    pub number: SalesBehind,
    /// Nothing means every studio where the caller may see both reports and money.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
    #[schemars(with = "Typed<Date>")]
    pub from: Date,
    #[schemars(with = "Typed<Date>")]
    pub until: Date,
    /// Only for what was sold, discounts and refunds.
    #[serde(default)]
    pub product_id: Option<Id<Product>>,
    /// The number of the last order of the page before.
    #[serde(default)]
    pub below: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReportSales {
    /// Everything that happened until then is counted. What changed later may be missing.
    #[schemars(with = "String")]
    pub counted_until: Timestamp,
    pub currency: String,
    pub items: Vec<ReportSale>,
    /// Whether there are more after the last line.
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReportSale {
    pub order_id: Id<Order>,
    pub number: u32,
    /// Who bought it. Missing for a sale at the desk to someone who gave no name.
    pub buyer_name: Option<String>,
    /// What of this order is in the number.
    pub amount: Cents,
    /// The day it was paid, or on which money last went back.
    #[schemars(with = "String")]
    pub on_day: Date,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyReportEmail {}

/// How often the person who asks gets the numbers by email.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReportEmail {
    /// Nothing: no email.
    pub every: Option<Every>,
    /// Nothing means every studio whose reports they may see.
    pub studio_id: Option<Id<Studio>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetMyReportEmail {
    /// Nothing stops the email.
    #[serde(default)]
    pub every: Option<Every>,
    /// Nothing means every studio whose reports they may see.
    #[serde(default)]
    pub studio_id: Option<Id<Studio>>,
}
