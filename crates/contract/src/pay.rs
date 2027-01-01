//! What people who work here are paid: what was agreed, and a statement for each pay period.

use jiff::civil::Date;
use openmind_core::id::{Id, PayAgreement, PayExtra, PayStatement, Person, Service, Studio};
use openmind_core::money::Cents;
use openmind_core::pay::{OwedLine, PaidHow, PayGap, PayState, PayTerms};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::typed::{Line, Lines, Typed};

/// What everyone is owed for the pay period of a day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPay {
    pub studio_id: Id<Studio>,
    /// Nothing means the last period that is over.
    #[serde(default)]
    #[schemars(with = "Option<Typed<Date>>")]
    pub day: Option<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PeriodPay {
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
    pub currency: String,
    /// Everyone who is owed something, or for whom something is missing.
    pub items: Vec<PaySum>,
    /// What was left open for pay periods before, back to half a year.
    pub left_behind: Vec<PayLeftBehind>,
    /// Released statements of other days that are not paid yet, or that share days with this period
    /// because the pay period was another one then.
    pub others: Vec<OtherStatement>,
}

/// What one person is owed for a pay period.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PaySum {
    pub person_id: Id<Person>,
    pub person: String,
    pub state: PayState,
    /// Once it is released.
    pub statement_id: Option<Id<PayStatement>>,
    /// The sum of its lines. Until it is released it can change.
    pub total: Cents,
    /// Paid too much before. Below zero, or nothing.
    pub carried: Cents,
    /// Never below zero: what is left of that goes to the next statement.
    pub to_pay: Cents,
    /// What is missing before it can be released.
    pub gaps: Vec<PayGap>,
    /// What is missing for days that were released already. It holds nothing up, and comes on a later
    /// statement once it is known.
    pub late: Vec<PayGap>,
    /// Why it waits.
    pub held_because: Option<String>,
    pub paid: Option<PayPaid>,
    /// Whether the caller can change what this person is paid. Only owners and admins change their
    /// own.
    pub may_change: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PayPaid {
    #[schemars(with = "Typed<Date>")]
    pub on: Date,
    pub how: PaidHow,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PayLeftBehind {
    pub person_id: Id<Person>,
    pub person: String,
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OtherStatement {
    pub statement_id: Id<PayStatement>,
    pub person_id: Id<Person>,
    pub person: String,
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
    pub to_pay: Cents,
    pub paid: Option<PayPaid>,
    pub may_change: bool,
}

/// The statement of one person, with every line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetPayStatement {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    /// Any day of the pay period.
    #[schemars(with = "Typed<Date>")]
    pub day: Date,
    /// One that was released, whatever its days are. Then the day does not matter.
    #[serde(default)]
    pub statement_id: Option<Id<PayStatement>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PayDetail {
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
    pub currency: String,
    pub sum: PaySum,
    /// By day.
    pub lines: Vec<OwedLine>,
}

/// The caller's own statements, the newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyPay {
    /// Only those that ended before this day. Nothing means the newest.
    #[serde(default)]
    #[schemars(with = "Option<Typed<Date>>")]
    pub before: Option<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyPay {
    pub items: Vec<MyPayStatement>,
    /// What to send as `before` for older ones. Nothing means that there are none.
    #[schemars(with = "Option<String>")]
    pub older: Option<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MyPayStatement {
    pub statement_id: Id<PayStatement>,
    pub studio: String,
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "String")]
    pub until: Date,
    pub currency: String,
    pub total: Cents,
    pub carried: Cents,
    pub to_pay: Cents,
    pub paid: Option<PayPaid>,
    pub lines: Vec<OwedLine>,
}

/// What was agreed with everyone who works in a studio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPayTerms {
    pub studio_id: Id<Studio>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StudioPayTerms {
    pub currency: String,
    /// The day it is in the studio.
    #[schemars(with = "String")]
    pub today: Date,
    /// Everyone who works there, and those with whom something was agreed before.
    pub items: Vec<PersonPayTerms>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PersonPayTerms {
    pub person_id: Id<Person>,
    pub person: String,
    /// The newest first. Without those that were taken back.
    pub agreed: Vec<AgreedPay>,
    pub may_change: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AgreedPay {
    pub agreement_id: Id<PayAgreement>,
    pub service_id: Option<Id<Service>>,
    /// Its name, in the company's own language.
    pub service: Option<String>,
    pub terms: PayTerms,
    #[schemars(with = "String")]
    pub from: Date,
    #[schemars(with = "Option<String>")]
    pub until: Option<Date>,
}

/// Says what someone is paid from a day on. What was agreed for the same before ends there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AgreePay {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    /// Only this service. Nothing means every one without terms of its own.
    #[serde(default)]
    pub service_id: Option<Id<Service>>,
    pub terms: PayTerms,
    /// Also a day before today. What was released since is then put right on the next statement.
    #[schemars(with = "Typed<Date>")]
    pub from: Date,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PayAgreed {
    pub agreement_id: Id<PayAgreement>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndPayTerms {
    pub studio_id: Id<Studio>,
    pub agreement_id: Id<PayAgreement>,
    /// The last day. The day before the first one takes it back.
    #[schemars(with = "Typed<Date>")]
    pub until: Date,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddPayExtra {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    #[schemars(with = "Typed<Date>")]
    pub day: Date,
    /// What it is for. The person reads it too.
    pub label: Line<1, 200>,
    /// Below zero, it is taken off.
    pub amount: Cents,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PayExtraAdded {
    pub pay_extra_id: Id<PayExtra>,
}

/// If it was paid already, the next statement takes it back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemovePayExtra {
    pub studio_id: Id<Studio>,
    pub pay_extra_id: Id<PayExtra>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HoldPay {
    pub studio_id: Id<Studio>,
    pub person_id: Id<Person>,
    /// Any day of the pay period.
    #[schemars(with = "Typed<Date>")]
    pub day: Date,
    /// Why it has to wait. Nothing means that it goes on.
    #[serde(default)]
    pub because: Option<Lines<1, 500>>,
}

/// Releases the statements of a pay period, all or none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReleasePay {
    pub studio_id: Id<Studio>,
    /// Any day of the pay period.
    #[schemars(with = "Typed<Date>")]
    pub day: Date,
    #[schemars(length(min = 1, max = 200))]
    pub people: Vec<PayToRelease>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PayToRelease {
    pub person_id: Id<Person>,
    /// The sum of the lines as it was shown, so that nobody releases what they did not see.
    pub total: Cents,
    /// The same for what it pays, which also follows from the statements before it.
    pub to_pay: Cents,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MarkPayPaid {
    pub studio_id: Id<Studio>,
    #[schemars(length(min = 1, max = 200))]
    pub statement_ids: Vec<Id<PayStatement>>,
    /// Nothing takes it back: they were not paid after all.
    #[serde(default)]
    pub paid: Option<PayPaid>,
}
