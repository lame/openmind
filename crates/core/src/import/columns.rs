//! Which column of a file holds what. No two systems name them alike, and reports change, so what
//! is found here is only a suggestion. A person confirms it.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::ImportPart;
use crate::search::words_of_name;

macro_rules! fields {
    ($($(#[$about:meta])* $name:ident: [$($alias:literal),* $(,)?],)+) => {
        /// What a column can hold.
        #[derive(
            Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
        )]
        #[serde(rename_all = "snake_case")]
        pub enum Field {
            $($(#[$about])* $name,)+
        }

        impl Field {
            pub const ALL: &[Self] = &[$(Self::$name),+];

            /// How the reports of other systems call it, in small letters without signs.
            fn aliases(self) -> &'static [&'static str] {
                match self {
                    $(Self::$name => &[$($alias),*],)+
                }
            }
        }
    };
}

fields! {
    /// The number or code that the other system knows a client by.
    PersonId: ["client id", "customer id", "member id", "clientid", "barcode id", "user id", "id"],
    GivenName: ["first name", "firstname", "first"],
    FamilyName: ["last name", "lastname", "last", "surname"],
    /// Both names in one column.
    FullName: ["name", "client", "client name", "customer", "customer name", "member", "full name"],
    Email: ["email", "email address", "client email", "customer email", "e mail"],
    Phone: ["mobile phone", "phone", "phone number", "mobile", "cell phone", "home phone"],
    BornOn: ["birth date", "birthday", "birthdate", "date of birth", "dob"],
    /// Whether they agreed to get news.
    Marketing: ["send promotional emails", "promotional emails", "email opt in", "marketing opt in",
        "marketing emails", "subscribed", "accepts marketing", "promotional email opt in"],
    Tags: ["tags", "tag", "client tags", "client indexes"],
    LastVisitOn: ["last visit", "last visit date", "last attended"],
    PassId: ["pass id", "client service id", "service id", "package id", "purchase id"],
    /// What the pass or membership is called.
    Product: ["pricing option", "service name", "package", "package name", "product", "membership",
        "membership name", "subscription", "subscription name", "plan", "contract", "contract name",
        "pass"],
    VisitsLeft: ["remaining", "visits remaining", "sessions remaining", "remaining sessions",
        "credits remaining", "remaining credits", "classes remaining", "visits left", "uses left"],
    VisitsTotal: ["count", "total sessions", "sessions", "credits", "total credits", "visits",
        "number of sessions"],
    BoughtOn: ["purchase date", "purchased", "sale date", "date purchased", "payment date",
        "purchased at", "created", "created at"],
    StartsOn: ["activation date", "active date", "start date", "starts", "activated"],
    ExpiresOn: ["expiration date", "expiration", "expires", "expiry date", "expires at", "exp date"],
    /// What was paid for it.
    Price: ["price", "amount paid", "total amount", "payment amount", "autopay amount", "amount",
        "rate"],
    /// The money that is still to be earned.
    ValueLeft: ["remaining value", "value remaining", "deferred revenue", "unearned", "value left"],
    MembershipId: ["membership id", "contract id", "client contract id", "subscription id"],
    /// How often it is billed.
    BilledEvery: ["billing cycle", "interval", "billing interval", "frequency", "billed every",
        "autopay schedule", "recurring"],
    NextBillOn: ["next autopay date", "next billing date", "next payment", "next payment date",
        "next bill date", "renewal date", "renews on", "next bill on"],
    CommittedUntil: ["commitment end", "commitment ends", "contract end date", "committed until",
        "minimum term ends"],
    EndsOn: ["cancellation date", "cancels on", "termination date", "end date", "ends on"],
    MembershipState: ["status", "membership status", "member status", "subscription status",
        "contract status", "state"],
    FrozenUntil: ["suspension end", "suspended until", "frozen until", "resume date", "pause end",
        "paused until", "resumes on"],
    Amount: ["balance", "account balance", "credit balance", "account credit", "credit",
        "remaining balance", "amount"],
    GiftCode: ["gift card", "gift card id", "gift card number", "gift card code", "code",
        "card number"],
    SessionId: ["class id", "session id", "class instance id"],
    Service: ["class", "class name", "class type", "service", "visit type", "session type", "title",
        "event", "service type"],
    Staff: ["staff", "instructor", "teacher", "instructor name", "staff name", "trainer",
        "provider"],
    Day: ["date", "class date", "visit date", "day", "start", "starts at", "start time",
        "class start", "date time", "sale date", "transaction date", "reservation date"],
    Time: ["time", "class time", "visit time", "start time"],
    EndTime: ["end time", "ends at", "end"],
    Minutes: ["duration", "minutes", "length", "duration minutes"],
    Capacity: ["capacity", "max capacity", "class capacity", "spots", "size"],
    Room: ["room", "resource", "studio room"],
    BookingId: ["visit id", "booking id", "reservation id", "appointment id"],
    BookingState: ["status", "booking status", "reservation status", "visit status", "attendance",
        "signed in"],
    /// When the client booked, with the time of day.
    BookedAt: ["booked at", "booking date", "booked on", "created at", "reserved at"],
    /// When the client cancelled, with the time of day.
    CancelledAt: ["cancelled at", "canceled at", "cancelled on", "canceled on"],
    /// Their place in line.
    WaitlistPlace: ["waitlist position", "position", "waitlist"],
    SaleId: ["sale id", "transaction id", "order id", "invoice", "payment id", "sale number"],
    Description: ["item name", "item", "description", "product", "service", "purchase"],
    PaidWith: ["payment method", "payment type", "tender", "paid with", "method"],
    Total: ["total", "item total", "total paid", "amount", "gross", "total amount"],
    /// The client at Stripe, such as `cus_1`.
    CardCustomer: ["stripe customer id", "customer id new", "new customer id", "customer",
        "stripe customer"],
}

impl Field {
    /// Whether a row is as good without it. What touches money, days or passes never is: a blank
    /// last day would be a pass that never ends.
    pub fn is_extra(self) -> bool {
        matches!(
            self,
            Self::Phone
                | Self::BornOn
                | Self::Marketing
                | Self::Tags
                | Self::LastVisitOn
                | Self::Room
                | Self::PaidWith
                | Self::BookedAt
                | Self::CancelledAt
        )
    }
}

/// Whether a file about something is of any use without a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Wanted {
    Needed,
    /// One of these is enough.
    OneOf,
    Optional,
}

type Listed = &'static [(Field, Wanted)];

/// The columns that a file about this can have, the most telling first.
pub fn fields_of(part: ImportPart) -> Listed {
    match part {
        ImportPart::People => PEOPLE,
        ImportPart::Credit => CREDIT,
        ImportPart::GiftCards => GIFT_CARDS,
        ImportPart::Passes => PASSES,
        ImportPart::Memberships => MEMBERSHIPS,
        ImportPart::Sessions => SESSIONS,
        ImportPart::Bookings => BOOKINGS,
        ImportPart::Appointments => APPOINTMENTS,
        ImportPart::PastVisits => PAST_VISITS,
        ImportPart::PastSales => PAST_SALES,
        ImportPart::SavedCards => SAVED_CARDS,
    }
}

const PEOPLE: Listed = &[
    (Field::PersonId, Wanted::OneOf),
    (Field::Email, Wanted::OneOf),
    (Field::GivenName, Wanted::Optional),
    (Field::FamilyName, Wanted::Optional),
    (Field::FullName, Wanted::Optional),
    (Field::Phone, Wanted::Optional),
    (Field::BornOn, Wanted::Optional),
    (Field::Marketing, Wanted::Optional),
    (Field::Tags, Wanted::Optional),
    (Field::LastVisitOn, Wanted::Optional),
];
const CREDIT: Listed = &[
    (Field::PersonId, Wanted::OneOf),
    (Field::Email, Wanted::OneOf),
    (Field::Amount, Wanted::Needed),
];
const GIFT_CARDS: Listed = &[
    (Field::GiftCode, Wanted::Needed),
    (Field::Amount, Wanted::Needed),
    (Field::ExpiresOn, Wanted::Optional),
];
const PASSES: Listed = &[
    (Field::PersonId, Wanted::OneOf),
    (Field::Email, Wanted::OneOf),
    (Field::PassId, Wanted::Optional),
    (Field::Product, Wanted::Needed),
    (Field::VisitsLeft, Wanted::Needed),
    (Field::VisitsTotal, Wanted::Optional),
    (Field::BoughtOn, Wanted::Optional),
    (Field::StartsOn, Wanted::Optional),
    (Field::ExpiresOn, Wanted::Optional),
    (Field::Price, Wanted::Optional),
    (Field::ValueLeft, Wanted::Optional),
];
const MEMBERSHIPS: Listed = &[
    (Field::PersonId, Wanted::OneOf),
    (Field::Email, Wanted::OneOf),
    (Field::MembershipId, Wanted::Optional),
    (Field::Product, Wanted::Needed),
    (Field::Price, Wanted::Needed),
    (Field::NextBillOn, Wanted::Needed),
    (Field::BilledEvery, Wanted::Optional),
    (Field::MembershipState, Wanted::Optional),
    (Field::VisitsLeft, Wanted::Optional),
    (Field::VisitsTotal, Wanted::Optional),
    (Field::CommittedUntil, Wanted::Optional),
    (Field::EndsOn, Wanted::Optional),
    (Field::FrozenUntil, Wanted::Optional),
];
const SESSIONS: Listed = &[
    (Field::SessionId, Wanted::Optional),
    (Field::Service, Wanted::Needed),
    (Field::Day, Wanted::Needed),
    (Field::Time, Wanted::Optional),
    (Field::EndTime, Wanted::Optional),
    (Field::Minutes, Wanted::Optional),
    (Field::Staff, Wanted::Optional),
    (Field::Room, Wanted::Optional),
    (Field::Capacity, Wanted::Optional),
    (Field::BookingState, Wanted::Optional),
];
const BOOKINGS: Listed = &[
    (Field::PersonId, Wanted::OneOf),
    (Field::Email, Wanted::OneOf),
    (Field::BookingId, Wanted::Optional),
    (Field::SessionId, Wanted::Optional),
    (Field::Service, Wanted::Optional),
    (Field::Day, Wanted::Optional),
    (Field::Time, Wanted::Optional),
    (Field::PassId, Wanted::Optional),
    (Field::BookingState, Wanted::Optional),
    (Field::WaitlistPlace, Wanted::Optional),
    (Field::BookedAt, Wanted::Optional),
    (Field::CancelledAt, Wanted::Optional),
];
const APPOINTMENTS: Listed = &[
    (Field::PersonId, Wanted::OneOf),
    (Field::Email, Wanted::OneOf),
    (Field::BookingId, Wanted::Optional),
    (Field::Service, Wanted::Needed),
    (Field::Staff, Wanted::Needed),
    (Field::Day, Wanted::Needed),
    (Field::Time, Wanted::Optional),
    (Field::EndTime, Wanted::Optional),
    (Field::Minutes, Wanted::Optional),
    (Field::PassId, Wanted::Optional),
    (Field::BookingState, Wanted::Optional),
    (Field::BookedAt, Wanted::Optional),
    (Field::CancelledAt, Wanted::Optional),
];
const PAST_VISITS: Listed = &[
    (Field::PersonId, Wanted::OneOf),
    (Field::Email, Wanted::OneOf),
    (Field::BookingId, Wanted::Optional),
    (Field::Service, Wanted::Needed),
    (Field::Day, Wanted::Needed),
    (Field::Staff, Wanted::Optional),
    (Field::BookingState, Wanted::Optional),
];
const PAST_SALES: Listed = &[
    (Field::PersonId, Wanted::OneOf),
    (Field::Email, Wanted::OneOf),
    (Field::SaleId, Wanted::Optional),
    (Field::Description, Wanted::Needed),
    (Field::Day, Wanted::Needed),
    (Field::Total, Wanted::Needed),
    (Field::PaidWith, Wanted::Optional),
];
const SAVED_CARDS: Listed = &[
    (Field::PersonId, Wanted::OneOf),
    (Field::Email, Wanted::OneOf),
    (Field::CardCustomer, Wanted::Needed),
];

/// Where the columns of a file are, from 0.
pub type Columns = BTreeMap<Field, usize>;

/// The words of a header, so `Client_ID`, `clientId` and `Client ID` are the same.
fn plain(header: &str) -> String {
    let mut spaced = String::new();
    let mut before = ' ';
    for letter in header.chars() {
        if letter.is_uppercase() && before.is_lowercase() {
            spaced.push(' ');
        }
        spaced.push(letter);
        before = letter;
    }
    words_of_name(&spaced).join(" ")
}

/// The word of a field, with spaces. Our own templates use it.
fn word(field: Field) -> String {
    header_of(field).replace('_', " ")
}

/// What a column is called in our own templates.
pub fn header_of(field: Field) -> String {
    match serde_json::to_value(field) {
        Ok(serde_json::Value::String(word)) => word,
        Ok(_) | Err(_) => String::new(),
    }
}

/// How well a header fits: 0 is best. `None`: not at all.
fn fit(field: Field, header: &str) -> Option<usize> {
    if header == word(field) {
        return Some(0);
    }
    let place = field.aliases().iter().position(|alias| *alias == header)?;
    Some(place.saturating_add(1))
}

/// The columns of a file about this that its headers name. Each column stands for one field, and
/// goes to the one that it fits best.
pub fn suggest(part: ImportPart, headers: &[String]) -> Columns {
    let headers: Vec<_> = headers.iter().map(|header| plain(header)).collect();
    let mut fits: Vec<(usize, usize, Field)> = Vec::new();
    for (field, _) in fields_of(part).iter().copied() {
        for (column, header) in headers.iter().enumerate() {
            fits.extend(fit(field, header).map(|rank| (rank, column, field)));
        }
    }
    fits.sort_unstable();
    let mut found = Columns::new();
    for (_, column, field) in fits {
        let is_taken = found.values().any(|taken| *taken == column);
        if !is_taken && !found.contains_key(&field) {
            found.insert(field, column);
        }
    }
    found
}

/// The needed fields that no column was chosen for.
pub fn lacking(part: ImportPart, columns: &Columns) -> Vec<Field> {
    missing(part, |field| columns.contains_key(&field))
}

/// The needed fields that are not there. Of those of which one is enough, the first stands for all.
pub(super) fn missing(part: ImportPart, has: impl Fn(Field) -> bool) -> Vec<Field> {
    let of = |asked: Wanted| {
        let fields = fields_of(part).iter();
        fields.filter_map(move |(field, wanted)| (*wanted == asked).then_some(*field))
    };
    let mut missing: Vec<_> = of(Wanted::Needed).filter(|field| !has(*field)).collect();
    if !of(Wanted::OneOf).any(&has) {
        missing.extend(of(Wanted::OneOf).next());
    }
    if part == ImportPart::Bookings && !has(Field::SessionId) {
        let class = [Field::Service, Field::Day];
        missing.extend(class.into_iter().filter(|field| !has(*field)));
    }
    if part == ImportPart::People && !has(Field::GivenName) && !has(Field::FullName) {
        missing.push(Field::GivenName);
    }
    missing
}

/// What a file is about, by its headers: the part that has all it needs, the most besides, and the
/// least that is not there.
pub fn guess(headers: &[String]) -> Option<ImportPart> {
    let mut best = None;
    for part in ImportPart::ALL {
        let columns = suggest(part, headers);
        if !lacking(part, &columns).is_empty() {
            continue;
        }
        let unknown = fields_of(part).len().saturating_sub(columns.len());
        let telling = (columns.len(), std::cmp::Reverse(unknown));
        if best.is_none_or(|(most, _)| telling > most) {
            best = Some((telling, part));
        }
    }
    best.map(|(_, part)| part)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(text: &str) -> Vec<String> {
        text.split(',').map(str::to_owned).collect()
    }

    #[test]
    fn one_header_is_known_in_every_spelling() {
        for header in ["Client ID", "client_id", "ClientId", " CLIENT-ID "] {
            let found = suggest(ImportPart::People, &headers(header));
            assert_eq!(found.get(&Field::PersonId), Some(&0), "{header}");
        }
    }

    #[test]
    fn our_own_templates_need_no_help() {
        for part in ImportPart::ALL {
            let names: Vec<_> = fields_of(part)
                .iter()
                .map(|(field, _)| header_of(*field))
                .collect();
            let found = suggest(part, &names);
            let expected: Columns = fields_of(part)
                .iter()
                .enumerate()
                .map(|(place, (field, _))| (*field, place))
                .collect();
            assert_eq!(found, expected, "{part:?}");
            assert_eq!(lacking(part, &found), [], "{part:?}");
            assert_eq!(guess(&names), Some(part), "{part:?}");
        }
    }

    #[test]
    fn a_file_is_known_by_its_headers() {
        for (names, part) in [
            (
                "ID,First Name,Last Name,Email,Mobile Phone,Birth Date",
                ImportPart::People,
            ),
            (
                "Client ID,Pricing Option,Remaining,Expiration Date,Sale Date",
                ImportPart::Passes,
            ),
            (
                "Client ID,Membership Name,Status,Next Autopay Date,Payment Amount",
                ImportPart::Memberships,
            ),
            ("Email,Account Balance", ImportPart::Credit),
            ("Gift Card Number,Balance", ImportPart::GiftCards),
            (
                "Class,Instructor,Date,Start Time,End Time,Capacity",
                ImportPart::Sessions,
            ),
            (
                "Sale ID,Client ID,Sale Date,Item Name,Payment Method,Total",
                ImportPart::PastSales,
            ),
        ] {
            assert_eq!(guess(&headers(names)), Some(part), "{names}");
        }
        assert_eq!(guess(&headers("Color,Shoe size")), None);
    }

    #[test]
    fn a_column_is_used_once() {
        // Both an amount and a price could be in it.
        let found = suggest(ImportPart::Sessions, &headers("Class,Date,Start Time"));
        assert_eq!(found.get(&Field::Day), Some(&1));
        assert_eq!(found.get(&Field::Time), Some(&2));
    }

    #[test]
    fn what_a_file_lacks_is_named() {
        let found = suggest(ImportPart::Passes, &headers("Pricing Option"));
        let lacks = lacking(ImportPart::Passes, &found);
        assert_eq!(lacks, [Field::VisitsLeft, Field::PersonId]);
        let found = suggest(ImportPart::Bookings, &headers("Client ID,Class"));
        assert_eq!(lacking(ImportPart::Bookings, &found), [Field::Day]);
        let by_id = suggest(ImportPart::Bookings, &headers("Client ID,Class ID"));
        assert_eq!(lacking(ImportPart::Bookings, &by_id), []);
    }
}
