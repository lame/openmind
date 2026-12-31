//! What one row says, in one way of writing for all sources: days as `2026-12-25`, times as
//! `18:30`, money in cents.

use std::collections::BTreeMap;
use std::num::NonZeroU8;

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::ImportPart;
use super::columns::Field;
use crate::contact::{Email, Phone};
use crate::keys::hex;
use crate::money::Cents;
use crate::pass::UsesLeft;
use crate::product::BillingInterval;
use crate::search::words_of_name;

/// Enough to never meet the same twice.
const SHORT_HASH: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutsideMembership {
    Active,
    Frozen,
    /// It ends on its last day.
    Ending,
    PastDue,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutsideBooking {
    Booked,
    Waiting,
    Attended,
    NoShow,
    LateCancelled,
    Cancelled,
}

impl OutsideMembership {
    pub const WORDS: [(Self, &'static str); 5] = [
        (Self::Active, "active"),
        (Self::Frozen, "frozen"),
        (Self::Ending, "ending"),
        (Self::PastDue, "past_due"),
        (Self::Ended, "ended"),
    ];
}

impl OutsideBooking {
    pub const WORDS: [(Self, &'static str); 6] = [
        (Self::Booked, "booked"),
        (Self::Waiting, "waiting"),
        (Self::Attended, "attended"),
        (Self::NoShow, "no_show"),
        (Self::LateCancelled, "late_cancelled"),
        (Self::Cancelled, "cancelled"),
    ];
}

/// What one row says. `Debug` prints no value: they are about people.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Record(BTreeMap<Field, String>);

impl std::fmt::Debug for Record {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.0.keys()).finish()
    }
}

impl Record {
    pub fn set(&mut self, field: Field, value: String) {
        self.0.insert(field, value);
    }

    pub fn take(&mut self, field: Field) -> Option<String> {
        self.0.remove(&field)
    }

    pub fn has(&self, field: Field) -> bool {
        self.0.contains_key(&field)
    }

    pub fn text(&self, field: Field) -> Option<&str> {
        self.0.get(&field).map(String::as_str)
    }

    pub fn day(&self, field: Field) -> Option<Date> {
        self.text(field)?.parse().ok()
    }

    pub fn moment(&self, field: Field) -> Option<Timestamp> {
        self.text(field)?.parse().ok()
    }

    pub fn time(&self, field: Field) -> Option<Time> {
        self.text(field)?.parse().ok()
    }

    pub fn cents(&self, field: Field) -> Option<Cents> {
        Cents::new(self.text(field)?.parse().ok()?).ok()
    }

    pub fn count(&self, field: Field) -> Option<u32> {
        self.text(field)?.parse().ok()
    }

    pub fn email(&self) -> Option<Email> {
        self.text(Field::Email)?.parse().ok()
    }

    pub fn phone(&self) -> Option<Phone> {
        self.text(Field::Phone)?.parse().ok()
    }

    pub fn is_yes(&self, field: Field) -> Option<bool> {
        self.text(field).map(|answer| answer == YES)
    }

    pub fn uses(&self, field: Field) -> Option<UsesLeft> {
        match self.text(field)? {
            UNLIMITED => Some(UsesLeft::Unlimited),
            count => count.parse().ok().map(UsesLeft::Count),
        }
    }

    pub fn every(&self) -> Option<BillingInterval> {
        read_interval(self.text(Field::BilledEvery)?)
    }

    pub fn membership_state(&self) -> Option<OutsideMembership> {
        word_of(
            &OutsideMembership::WORDS,
            self.text(Field::MembershipState)?,
        )
    }

    pub fn booking_state(&self) -> Option<OutsideBooking> {
        word_of(&OutsideBooking::WORDS, self.text(Field::BookingState)?)
    }

    pub fn into_values(self) -> BTreeMap<Field, String> {
        self.0
    }

    /// Changes with anything that the row says.
    pub fn hash(&self) -> String {
        hash_of(self.0.iter().map(|(field, value)| (*field, value.as_str())))
    }

    /// What the other system calls it, or a name made of what does not change about it. Such a name
    /// begins with `~`, and two rows can have the same. The code of a gift card is money, so its row
    /// is called by a hash of it, which is marked with a key before it is kept.
    pub fn outside_id(&self, part: ImportPart) -> String {
        let (own, about) = identity(part);
        if let Some(id) = self.text(own).filter(|_| part != ImportPart::GiftCards) {
            return id.to_owned();
        }
        let about = about
            .iter()
            .filter_map(|field| self.text(*field).map(|value| (*field, value)));
        format!("~{}", hash_of(about))
    }

    /// The field that says who or what a row is about.
    pub fn name_field(part: ImportPart) -> Field {
        identity(part).0
    }

    /// Another way in which rows of other files name this one: a client by the email, a class by
    /// what it is and when.
    pub fn other_name(&self, part: ImportPart) -> Option<String> {
        match part {
            ImportPart::People => self.text(Field::Email).map(str::to_owned),
            ImportPart::Sessions => self.class_key(),
            ImportPart::Credit
            | ImportPart::GiftCards
            | ImportPart::Passes
            | ImportPart::Memberships
            | ImportPart::Bookings
            | ImportPart::Appointments
            | ImportPart::PastVisits
            | ImportPart::PastSales
            | ImportPart::SavedCards => None,
        }
    }

    /// The client it is about, as the other system knows them, or else by email.
    pub fn who(&self, part: ImportPart) -> Option<&str> {
        let is_about = !matches!(
            part,
            ImportPart::People | ImportPart::GiftCards | ImportPart::Sessions
        );
        let who = self.text(Field::PersonId).or(self.text(Field::Email));
        who.filter(|_| is_about)
    }

    /// The order in which rows of one part are worked on. Of the people who share an address, the
    /// one who came last is first, because the first one gets the sign-in.
    pub fn sort(&self, part: ImportPart) -> String {
        const AFTER_ALL: i32 = 99_999_999;
        if part == ImportPart::People {
            let day = self.day(Field::LastVisitOn).map_or(0, |day| {
                let month = i32::from(day.year()).saturating_mul(100);
                let month = month.saturating_add(i32::from(day.month()));
                month
                    .saturating_mul(100)
                    .saturating_add(i32::from(day.day()))
            });
            return format!("{:08}", AFTER_ALL.saturating_sub(day));
        }
        // Nothing depends on what is past, and there may be millions of it.
        if part.is_history() {
            return String::new();
        }
        let text = |field| self.text(field).unwrap_or_default();
        format!("{} {}", text(Field::Day), text(Field::Time))
    }

    /// What a class is and when.
    pub fn class_key(&self) -> Option<String> {
        let service = words_of_name(self.text(Field::Service)?).join(" ");
        let day = self.text(Field::Day)?;
        let time = self.text(Field::Time)?;
        Some(format!("{day} {time} {service}"))
    }
}

pub const YES: &str = "yes";
pub const NO: &str = "no";
pub const UNLIMITED: &str = "unlimited";

pub(super) fn word_of<T: Copy>(words: &[(T, &str)], text: &str) -> Option<T> {
    words
        .iter()
        .find(|(_, word)| *word == text)
        .map(|(value, _)| *value)
}

pub fn write_interval(every: BillingInterval) -> String {
    match every {
        BillingInterval::Weeks(count) => format!("{count} weeks"),
        BillingInterval::Months(count) => format!("{count} months"),
        BillingInterval::Years(count) => format!("{count} years"),
    }
}

fn read_interval(text: &str) -> Option<BillingInterval> {
    let (count, unit) = text.split_once(' ')?;
    let count: NonZeroU8 = count.parse().ok()?;
    match unit {
        "weeks" => Some(BillingInterval::Weeks(count)),
        "months" => Some(BillingInterval::Months(count)),
        "years" => Some(BillingInterval::Years(count)),
        _ => None,
    }
}

fn hash_of<'a>(values: impl Iterator<Item = (Field, &'a str)>) -> String {
    let mut hasher = Sha256::new();
    for (field, value) in values {
        hasher.update(format!("{field:?}\0{value}\0"));
    }
    let mut hash = hex(&hasher.finalize());
    hash.truncate(SHORT_HASH);
    hash
}

/// The field with a name of its own, and otherwise the fields that tell one row from another. What
/// changes from one reading to the next, such as the visits left, is not among them.
fn identity(part: ImportPart) -> (Field, &'static [Field]) {
    use Field as F;
    match part {
        ImportPart::People => (
            F::PersonId,
            &[F::Email, F::FullName, F::GivenName, F::FamilyName],
        ),
        ImportPart::Credit | ImportPart::SavedCards => (F::PersonId, &[F::Email]),
        ImportPart::GiftCards => (F::GiftCode, &[F::GiftCode]),
        ImportPart::Passes => (
            F::PassId,
            &[F::PersonId, F::Email, F::Product, F::BoughtOn, F::StartsOn],
        ),
        ImportPart::Memberships => (F::MembershipId, &[F::PersonId, F::Email, F::Product]),
        ImportPart::Sessions => (F::SessionId, &[F::Service, F::Day, F::Time]),
        ImportPart::Bookings => (
            F::BookingId,
            &[
                F::PersonId,
                F::Email,
                F::SessionId,
                F::Service,
                F::Day,
                F::Time,
            ],
        ),
        ImportPart::Appointments | ImportPart::PastVisits => (
            F::BookingId,
            &[F::PersonId, F::Email, F::Service, F::Day, F::Time],
        ),
        ImportPart::PastSales => (
            F::SaleId,
            &[F::PersonId, F::Email, F::Description, F::Day, F::Total],
        ),
    }
}
