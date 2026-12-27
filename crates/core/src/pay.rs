//! What people who work here are paid. The terms are data, and a statement follows from them and
//! from what is known of their work. Where something is missing it says what, and never guesses.
//!
//! Every line is about one thing, such as a class or the hours of a week, and holds what it is worth
//! now without what was paid for it before. So nothing is paid twice, and what changes after a
//! statement was released comes on the next one by itself.

use jiff::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{Id, PayAgreement, PayExtra, Service, Session};
use crate::money::{AmountError, Cents};
use crate::split::{Bps, Rounding};
use crate::time_card::after;

mod statement;

pub use statement::{Extra, HoursOn, OwedLine, Paid, Statement, Worked, statement};

/// Who counts where pay follows how many people there were. It also says whether a private session
/// is paid that its client called off too late.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WhoCounts {
    /// Only those who came.
    Came,
    /// Also those who did not come or cancelled too late.
    HadAPlace,
}

/// More for each person above a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bonus {
    pub above: u16,
    pub each: Cents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum PayTerms {
    /// The same for each class or private session.
    PerSession {
        base: Cents,
        #[serde(default)]
        bonus: Option<Bonus>,
        who: WhoCounts,
    },
    /// For each person in it.
    PerPerson {
        each: Cents,
        /// At least this much, also when nobody came.
        least: Cents,
        #[serde(default)]
        most: Option<Cents>,
        who: WhoCounts,
    },
    /// By how long the class or private session is.
    PerTaughtHour { rate: Cents, who: WhoCounts },
    /// A part of what the session brought in, without tax.
    Share {
        /// In hundredths of a percent.
        #[schemars(with = "u16", range(max = 10000))]
        share: Bps,
        /// Taken off first, for what the payment provider keeps, in hundredths of a percent.
        #[schemars(with = "u16", range(max = 10000))]
        fees: Bps,
        /// Taken off after that, such as for materials.
        costs: Cents,
        /// What a visit counts as that somebody made with a membership or another pass without a
        /// limit, because no single visit has a price there.
        member_visit: Cents,
        /// At least this much.
        least: Cents,
    },
    /// For approved hours on the time card.
    Hourly { rate: Cents },
    /// By the year, whatever was done. It covers every session and hour without terms of its own.
    Salary { yearly: Cents },
    /// Openmind pays them nothing for what has no terms of its own, such as an owner.
    NotPaidHere,
}

/// What terms are for. A person has at most one of each at a time, and one for each service.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PayPart {
    Teaching,
    Hours,
    /// Everything that has no other terms.
    Rest,
}

impl PayTerms {
    pub fn part(&self) -> PayPart {
        match self {
            Self::PerSession { .. }
            | Self::PerPerson { .. }
            | Self::PerTaughtHour { .. }
            | Self::Share { .. } => PayPart::Teaching,
            Self::Hourly { .. } => PayPart::Hours,
            Self::Salary { .. } | Self::NotPaidHere => PayPart::Rest,
        }
    }

    /// Whether the amounts can be meant.
    pub fn is_sound(&self) -> bool {
        let amounts = match *self {
            Self::PerSession { base, bonus, .. } => {
                [Some(base), bonus.map(|bonus| bonus.each), None]
            }
            Self::PerPerson {
                each, least, most, ..
            } => [Some(each), Some(least), most],
            Self::PerTaughtHour { rate, .. } | Self::Hourly { rate } => [Some(rate), None, None],
            Self::Share {
                costs,
                least,
                member_visit,
                ..
            } => [Some(costs), Some(least), Some(member_visit)],
            Self::Salary { yearly } => [Some(yearly), None, None],
            Self::NotPaidHere => [None; 3],
        };
        let turned =
            matches!(self, Self::PerPerson { least, most: Some(most), .. } if most < least);
        !turned && amounts.into_iter().flatten().all(can_be_pay)
    }
}

/// Ten million. More than that is a slip of the finger, and could not be added up safely.
const MOST_PAY: u64 = 1_000_000_000;

/// Not below zero.
pub fn can_be_pay(amount: Cents) -> bool {
    amount >= Cents::ZERO && amount.size() <= MOST_PAY
}

/// What was agreed with someone in a studio. It is never changed: other terms begin on a day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agreed {
    pub id: Id<PayAgreement>,
    /// Only this service. Nothing means every one.
    pub service: Option<Id<Service>>,
    pub terms: PayTerms,
    pub from: Date,
    /// The last day. A day before `from` means that it was taken back.
    pub until: Option<Date>,
}

impl Agreed {
    /// Not one that was taken back.
    pub fn stands(&self) -> bool {
        self.until.is_none_or(|until| self.from <= until)
    }

    /// Whether both are for the same, from the same day on. Only one of them can stand.
    pub fn is_same_as(&self, other: &Self) -> bool {
        self.stands()
            && self.terms.part() == other.terms.part()
            && self.service == other.service
            && self.from == other.from
    }

    /// Whether this can be its last day. The day before the first one takes it back.
    pub fn can_end(&self, until: Date) -> bool {
        self.stands() && until >= after(self.from, -1)
    }
}

/// The terms that began last. Those before them do not come back when they end.
fn begun_last<'a>(agreed: impl Iterator<Item = &'a Agreed>, day: Date) -> Option<&'a Agreed> {
    let begun = agreed.filter(|one| one.stands() && one.from <= day);
    let last = begun.max_by(|one, other| (one.from, &one.id).cmp(&(other.from, &other.id)));
    last.filter(|one| one.until.is_none_or(|until| day <= until))
}

fn for_part(agreed: &[Agreed], part: PayPart, day: Date) -> Option<&Agreed> {
    let of_part = |one: &&Agreed| one.terms.part() == part && one.service.is_none();
    begun_last(agreed.iter().filter(of_part), day)
}

/// The terms for a session: those for its service, or else those for all.
fn for_session<'a>(agreed: &'a [Agreed], service: &Id<Service>, day: Date) -> Option<&'a Agreed> {
    let own = agreed.iter().filter(|one| {
        one.terms.part() == PayPart::Teaching && one.service.as_ref() == Some(service)
    });
    begun_last(own, day)
        .or_else(|| for_part(agreed, PayPart::Teaching, day))
        .or_else(|| for_part(agreed, PayPart::Rest, day))
}

/// Whether these terms can be for what they name: only those for teaching can be for one service.
pub fn can_begin(new: &Agreed) -> bool {
    new.service.is_none() || new.terms.part() == PayPart::Teaching
}

/// Whether what is known of a session is final.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    /// It is not over.
    Ahead,
    /// Who came can still be set right, and what it brought in is not counted yet.
    NotFinal,
    Final,
}

/// A class or private session that someone gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taught {
    pub session: Id<Session>,
    pub service: Id<Service>,
    pub label: String,
    pub day: Date,
    pub minutes: u32,
    pub came: u32,
    /// Did not come, or cancelled too late.
    pub missed: u32,
    /// What its visits were worth, without tax. Those without a price of their own are not in it.
    pub brought_in: Cents,
    /// Those with a membership or another pass without a limit.
    pub member_visits: u32,
    pub known: Known,
    /// Not where the client of a private session called it off too late.
    pub took_place: bool,
}

impl Taught {
    /// Whether there is anything to pay at all.
    fn counts_for(&self, terms: &PayTerms) -> bool {
        let who = match terms {
            PayTerms::PerSession { who, .. }
            | PayTerms::PerPerson { who, .. }
            | PayTerms::PerTaughtHour { who, .. } => *who,
            PayTerms::Share { .. } => {
                return self.took_place || !self.brought_in.is_zero();
            }
            PayTerms::Hourly { .. } | PayTerms::Salary { .. } | PayTerms::NotPaidHere => {
                return false;
            }
        };
        self.took_place || who == WhoCounts::HadAPlace
    }
}

/// What something is worth, and how that was worked out. It is kept with the statement as it was
/// shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PayBasis {
    Session {
        terms: PayTerms,
        /// The people who count.
        people: u32,
        minutes: u32,
        /// Only where pay is a share of it.
        income: Option<ClassIncome>,
    },
    /// Approved hours of a week, by rate.
    Hours { parts: Vec<HoursAtRate> },
    /// A week of a salary, by the days it held.
    Salary { parts: Vec<DaysOfSalary> },
    /// Something a person added.
    Extra,
    /// It was paid and does not count any more, such as a class that someone else gave after all.
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClassIncome {
    pub brought_in: Cents,
    pub member_visits: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HoursAtRate {
    pub rate: Cents,
    pub minutes: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DaysOfSalary {
    pub yearly: Cents,
    pub days: u32,
}

/// What a line is about. One thing is paid once.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "of", rename_all = "snake_case")]
pub enum PayAbout {
    Session(Id<Session>),
    /// The week that begins on this Monday.
    Hours(#[schemars(with = "String")] Date),
    Salary(#[schemars(with = "String")] Date),
    Extra(Id<PayExtra>),
}

/// How the money got to someone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaidHow {
    /// By a transfer.
    Bank,
    /// From the drawer of the studio.
    Cash,
    Check,
    /// By the service that runs the payroll, from the bank.
    Payroll,
}

/// Where a statement stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PayState {
    /// Something is missing. Its gaps say what.
    Open,
    /// A person can release it.
    Ready,
    /// A person said that it has to wait.
    Held,
    /// It is right, and never changes any more.
    Released,
    Paid,
    /// There is nothing to pay.
    Nothing,
}

/// Why a statement cannot be released yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PayGap {
    /// Its last day is not over.
    NotOver,
    /// Nobody said what a class is paid.
    NoTermsForSession {
        session_id: Id<Session>,
        label: String,
        #[schemars(with = "String")]
        day: Date,
    },
    /// Nobody said what an hour is paid, or for how long.
    NoTermsForHours {
        #[schemars(with = "String")]
        monday: Date,
    },
    HoursNotApproved {
        #[schemars(with = "String")]
        monday: Date,
    },
    /// Who came, and what that brought in, is final a day after the class.
    NotFinal {
        session_id: Id<Session>,
        label: String,
        #[schemars(with = "String")]
        day: Date,
    },
}

/// `amount × number / whole`, rounded half up. Neither number is below zero.
fn part_of(amount: Cents, number: u32, whole: u32) -> Result<Cents, AmountError> {
    let whole = i128::from(whole.max(1));
    let product = i128::from(amount.get()).saturating_mul(i128::from(number));
    let doubled = product.saturating_mul(2).saturating_add(whole);
    let rounded = doubled.div_euclid(whole.saturating_mul(2));
    Cents::new(i64::try_from(rounded).unwrap_or(i64::MAX))
}

/// What a session is worth by these terms, and who counts. `None`: these terms are not for sessions.
fn worth(terms: &PayTerms, taught: &Taught) -> Result<Option<(Cents, u32)>, AmountError> {
    let counted = |who: WhoCounts| match who {
        WhoCounts::Came => taught.came,
        WhoCounts::HadAPlace => taught.came.saturating_add(taught.missed),
    };
    Ok(match *terms {
        PayTerms::PerSession { base, bonus, who } => {
            let people = counted(who);
            let more = bonus.map(|bonus| {
                let above = people.saturating_sub(u32::from(bonus.above));
                bonus.each.times(above)
            });
            Some((base.plus(more.transpose()?.unwrap_or_default())?, people))
        }
        PayTerms::PerPerson {
            each,
            least,
            most,
            who,
        } => {
            let people = counted(who);
            let sum = each.times(people)?.max(least);
            Some((most.map_or(sum, |most| sum.min(most)), people))
        }
        PayTerms::PerTaughtHour { rate, who } => {
            Some((part_of(rate, taught.minutes, HOUR)?, counted(who)))
        }
        PayTerms::Share { .. } => Some((share_of(terms, taught)?, taught.came)),
        PayTerms::Hourly { .. } | PayTerms::Salary { .. } | PayTerms::NotPaidHere => None,
    })
}

const HOUR: u32 = 60;

fn share_of(terms: &PayTerms, taught: &Taught) -> Result<Cents, AmountError> {
    let PayTerms::Share {
        share,
        fees,
        costs,
        member_visit,
        least,
    } = *terms
    else {
        return Ok(Cents::ZERO);
    };
    let income = taught.brought_in;
    let left = income
        .minus(income.share(fees, Rounding::HalfUp))?
        .plus(member_visit.times(taught.member_visits)?)?
        .minus(costs)?;
    Ok(left.share(share, Rounding::HalfUp).max(least))
}

/// 52 weeks, so that every week and every pay period is worth the same.
const YEAR: u32 = 364;
/// Any Monday, before everything that is paid.
const START: Date = Date::constant(2001, 1, 1);

/// What a yearly salary comes to until the day before this one, counted from a fixed Monday. The
/// difference of two days is the pay for the days between, and no cent is lost over a year.
fn salary_before(yearly: Cents, day: Date) -> Result<Cents, AmountError> {
    let days = day.duration_since(START).as_hours() / 24;
    let days = u32::try_from(days).unwrap_or(0);
    let years = days.div_euclid(YEAR);
    let rest = part_of(yearly, days.rem_euclid(YEAR), YEAR)?;
    yearly.times(years)?.plus(rest)
}

#[cfg(test)]
mod tests;
