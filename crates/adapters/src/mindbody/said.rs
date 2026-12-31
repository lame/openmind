//! What Mindbody answers, and what it says of each thing. A field that has to be there and is not
//! makes the whole answer one that we do not understand.

use std::collections::BTreeMap;

use jiff::civil::{Date, DateTime};
use openmind_core::import::ImportPart;
use openmind_core::import::columns::Field;
use openmind_core::import::fetch::{BookedClass, Told};
use openmind_ports::old_system::ToldRow;
use serde::Deserialize;

/// So long a class may wait for someone to put down who came.
const UNSETTLED_DAYS: i32 = 3;

/// Ids are numbers in some answers and text in others.
#[derive(Clone, Deserialize)]
#[serde(untagged)]
pub(super) enum Id {
    Number(i64),
    Text(String),
}

impl Id {
    pub(super) fn text(&self) -> String {
        match self {
            Self::Number(number) => number.to_string(),
            Self::Text(text) => text.trim().to_owned(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Pagination {
    total_results: u32,
}

/// How many rows a page has, and how many there are.
#[derive(Clone, Copy, Debug)]
pub struct Counted {
    pub rows: u32,
    pub total: u32,
}

pub trait Paged {
    fn counted(&self) -> Counted;
}

macro_rules! lists {
    ($($(#[$about:meta])* $name:ident $field:ident: $row:ident,)+) => {
        $(
            $(#[$about])*
            #[derive(Deserialize)]
            #[serde(rename_all = "PascalCase")]
            pub struct $name {
                $field: Vec<$row>,
                pagination_response: Pagination,
            }

            impl Paged for $name {
                fn counted(&self) -> Counted {
                    Counted {
                        rows: u32::try_from(self.$field.len()).unwrap_or(u32::MAX),
                        total: self.pagination_response.total_results,
                    }
                }
            }
        )+
    };
}

lists! {
    ClientList clients: Client,
    ClassList classes: Class,
    /// No program that we know reads more of these than the client, the day and the state.
    AppointmentList appointments: Appointment,
    StaffList staff_members: Staff,
    /// Not read by any program that we know.
    KindList session_types: Named,
    SaleList sales: Sale,
    ServiceList client_services: ClientService,
    VisitList visits: Visit,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Client {
    id: Id,
    first_name: Option<String>,
    last_name: Option<String>,
    email: Option<String>,
    mobile_phone: Option<String>,
    birth_date: Option<String>,
    send_promotional_emails: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Named {
    id: Id,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Staff {
    id: Option<Id>,
    name: Option<String>,
    display_name: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
}

impl Staff {
    /// The one that clients see, wherever it stands. All answers must name a person alike.
    fn called(&self) -> Option<String> {
        let whole = || {
            let parts = [&self.first_name, &self.last_name].into_iter().flatten();
            let parts: Vec<&str> = parts.map(|part| part.trim()).collect();
            Some(parts.join(" "))
        };
        let own = [self.name.clone(), self.display_name.clone(), whole()];
        let mut own = own.into_iter().flatten();
        own.find(|name| !name.trim().is_empty())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Description {
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Class {
    id: Id,
    start_date_time: String,
    end_date_time: Option<String>,
    #[serde(default)]
    is_canceled: bool,
    max_capacity: Option<u32>,
    total_booked: Option<u32>,
    #[serde(rename = "ClassDescription")]
    description: Description,
    staff: Option<Staff>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ClassAnswer {
    class: VisitsOfClass,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct VisitsOfClass {
    id: Option<Id>,
    visits: Vec<Visit>,
}

/// What became of a visit.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Outcome {
    signed_in: Option<bool>,
    late_cancelled: Option<bool>,
    missed: Option<bool>,
    cancelled: Option<bool>,
}

impl Outcome {
    /// `None`: it is booked, and nobody put down more yet.
    fn word(self) -> Option<&'static str> {
        let words = [
            (self.cancelled, "cancelled"),
            (self.late_cancelled, "late_cancelled"),
            (self.missed, "no_show"),
            (self.signed_in, "attended"),
        ];
        let found = words.into_iter().find(|(is_so, _)| *is_so == Some(true));
        found.map(|(_, word)| word)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Visit {
    id: Id,
    client_id: Option<Id>,
    /// Which of the client's passes paid. That it is the number of the pass, and not of the product,
    /// was not seen yet.
    service_id: Option<Id>,
    name: Option<String>,
    start_date_time: Option<String>,
    staff: Option<Staff>,
    #[serde(flatten)]
    outcome: Outcome,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Appointment {
    id: Id,
    client_id: Option<Id>,
    status: Option<String>,
    start_date_time: String,
    end_date_time: Option<String>,
    #[serde(default)]
    is_waitlist: bool,
    session_type_id: Option<Id>,
    staff_id: Option<Id>,
    client_service_id: Option<Id>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ClientService {
    id: Id,
    #[serde(alias = "ClientID")]
    client_id: Option<Id>,
    name: String,
    count: Option<i64>,
    remaining: Option<i64>,
    payment_date: Option<String>,
    active_date: Option<String>,
    expiration_date: Option<String>,
    #[serde(default)]
    returned: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Sale {
    id: Id,
    client_id: Option<Id>,
    /// Both names were seen written down, and neither in an answer.
    #[serde(rename = "SaleDateTime", alias = "SaleDate")]
    sold_at: String,
    purchased_items: Option<Vec<Item>>,
    payments: Option<Vec<Payment>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    description: Option<String>,
    /// With its tax.
    total_amount: serde_json::Number,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Payment {
    #[serde(rename = "Type")]
    kind: Option<String>,
}

/// The names that private sessions show only by number.
#[derive(Debug, Default)]
pub struct Names {
    pub staff: BTreeMap<String, String>,
    pub kinds: BTreeMap<String, String>,
}

const PEOPLE: &[Field] = &[
    Field::PersonId,
    Field::GivenName,
    Field::FamilyName,
    Field::Email,
    Field::Phone,
    Field::BornOn,
    Field::Marketing,
];
const PASSES: &[Field] = &[
    Field::PersonId,
    Field::PassId,
    Field::Product,
    Field::VisitsLeft,
    Field::VisitsTotal,
    Field::BoughtOn,
    Field::StartsOn,
    Field::ExpiresOn,
];
const SESSIONS: &[Field] = &[
    Field::SessionId,
    Field::Service,
    Field::Day,
    Field::EndTime,
    Field::Staff,
    Field::Capacity,
    Field::BookingState,
];
const BOOKINGS: &[Field] = &[
    Field::PersonId,
    Field::BookingId,
    Field::SessionId,
    Field::Service,
    Field::Day,
    Field::PassId,
    Field::BookingState,
];
const APPOINTMENTS: &[Field] = &[
    Field::PersonId,
    Field::BookingId,
    Field::Service,
    Field::Staff,
    Field::Day,
    Field::EndTime,
    Field::PassId,
    Field::BookingState,
];
const PAST_VISITS: &[Field] = &[
    Field::PersonId,
    Field::BookingId,
    Field::Service,
    Field::Day,
    Field::Staff,
    Field::BookingState,
];
const PAST_SALES: &[Field] = &[
    Field::PersonId,
    Field::SaleId,
    Field::Description,
    Field::Day,
    Field::Total,
    Field::PaidWith,
];

/// What Mindbody says of each part, in the order of the columns that they would be in a file.
pub fn fields(part: ImportPart) -> &'static [Field] {
    match part {
        ImportPart::People => PEOPLE,
        ImportPart::Passes => PASSES,
        ImportPart::Sessions => SESSIONS,
        ImportPart::Bookings => BOOKINGS,
        ImportPart::Appointments => APPOINTMENTS,
        ImportPart::PastVisits => PAST_VISITS,
        ImportPart::PastSales => PAST_SALES,
        ImportPart::Credit
        | ImportPart::GiftCards
        | ImportPart::Memberships
        | ImportPart::SavedCards => &[],
    }
}

/// Leaves out what is not said.
fn row<const N: usize>(part: ImportPart, said: [(Field, Option<String>); N]) -> ToldRow {
    let said = said.into_iter();
    let told = said.filter_map(|(field, text)| Some((field, text?)));
    ToldRow {
        part,
        told: told.collect(),
    }
}

fn id(id: Option<&Id>) -> Option<String> {
    // Mindbody writes 0 where there is none.
    id.map(Id::text).filter(|id| !id.is_empty() && id != "0")
}

fn day_of(moment: &str) -> Option<Date> {
    moment.parse::<DateTime>().ok().map(DateTime::date)
}

/// Whether what is put down about a day will hardly change any more.
fn is_settled(day: Date, today: Date) -> bool {
    let gone = today.since(day).map(|gone| gone.get_days());
    gone.is_ok_and(|days| days >= UNSETTLED_DAYS)
}

/// A visit for the past, once it is over and someone put down what became of it, or did not for
/// some days.
fn past(told: &Told, day: Date, today: Date) -> Option<ToldRow> {
    let is_known = told.get(&Field::BookingState);
    let is_known = is_known.is_some_and(|state| state != "booked");
    if day >= today || !(is_known || is_settled(day, today)) {
        return None;
    }
    let kept = fields(ImportPart::PastVisits).iter();
    let kept = kept.filter_map(|field| Some((*field, told.get(field)?.clone())));
    let mut told: Told = kept.collect();
    if !is_known {
        told.remove(&Field::BookingState);
    }
    Some(ToldRow {
        part: ImportPart::PastVisits,
        told,
    })
}

/// An amount with two decimals at most. The number was a fraction on its way to us, so `12.35` can
/// come as `12.350000000000001`.
fn amount(number: &serde_json::Number) -> String {
    let text = number.to_string();
    let Some((whole, rest)) = text.split_once('.') else {
        return text;
    };
    let is_plain = rest.bytes().all(|digit| digit.is_ascii_digit());
    let Some((cents, more)) = rest.split_at_checked(2).filter(|_| is_plain) else {
        return text;
    };
    if more.starts_with("00000") {
        format!("{whole}.{cents}")
    } else if more.starts_with("99999") {
        rounded_up(whole, cents).unwrap_or(text)
    } else {
        // A real part of a cent is nothing that we may drop, so the row says that it is unreadable.
        text
    }
}

fn rounded_up(whole: &str, cents: &str) -> Option<String> {
    let cents: u32 = cents.parse().ok()?;
    if cents < 99 {
        return Some(format!("{whole}.{:02}", cents.saturating_add(1)));
    }
    let (sign, digits) = whole.strip_prefix('-').map_or(("", whole), |it| ("-", it));
    let whole: u64 = digits.parse().ok()?;
    Some(format!("{sign}{}.00", whole.saturating_add(1)))
}

impl ClientList {
    pub fn rows(self) -> Vec<ToldRow> {
        let rows = self.clients.into_iter().map(|client| {
            let news = client.send_promotional_emails;
            row(
                ImportPart::People,
                [
                    (Field::PersonId, Some(client.id.text())),
                    (Field::GivenName, client.first_name),
                    (Field::FamilyName, client.last_name),
                    (Field::Email, client.email),
                    (Field::Phone, client.mobile_phone),
                    (Field::BornOn, client.birth_date),
                    (
                        Field::Marketing,
                        news.map(|yes| if yes { "yes" } else { "no" }.to_owned()),
                    ),
                ],
            )
        });
        rows.collect()
    }
}

impl Class {
    fn told(&self) -> ToldRow {
        let state = self.is_canceled.then(|| "cancelled".to_owned());
        let places = self.max_capacity.filter(|places| *places > 0);
        row(
            ImportPart::Sessions,
            [
                (Field::SessionId, Some(self.id.text())),
                (Field::Service, self.description.name.clone()),
                (Field::Day, Some(self.start_date_time.clone())),
                (Field::EndTime, self.end_date_time.clone()),
                (Field::Staff, self.staff.as_ref().and_then(Staff::called)),
                (Field::Capacity, places.map(|places| places.to_string())),
                (Field::BookingState, state),
            ],
        )
    }
}

impl ClassList {
    pub fn rows(&self) -> Vec<ToldRow> {
        self.classes.iter().map(Class::told).collect()
    }

    /// Whether every class in it is one of these.
    pub fn is_of(&self, ids: &[String]) -> bool {
        self.classes
            .iter()
            .all(|class| ids.iter().any(|id| *id == class.id.text()))
    }

    /// Of a class that is over, also one without bookings can have someone who cancelled late.
    pub fn booked(&self, today: Date) -> Option<Vec<BookedClass>> {
        let mut booked = Vec::new();
        for class in self.classes.iter().filter(|class| !class.is_canceled) {
            let day = day_of(&class.start_date_time)?;
            if day < today || class.total_booked != Some(0) {
                let mut told = class.told().told;
                told.retain(|field, _| matches!(field, Field::Service | Field::Day | Field::Staff));
                let id = class.id.text();
                booked.push(BookedClass { id, day, told });
            }
        }
        Some(booked)
    }
}

impl ClassAnswer {
    /// `None` if it is about another class than the one we asked for.
    pub fn rows(self, class: &BookedClass, today: Date) -> Option<Vec<ToldRow>> {
        let is_other = self.class.id.is_some_and(|id| id.text() != class.id);
        if is_other {
            return None;
        }
        let mut rows = Vec::new();
        for visit in self.class.visits {
            // A place that is kept for nobody in particular.
            let Some(person) = id(visit.client_id.as_ref()) else {
                continue;
            };
            let state = visit.outcome.word().unwrap_or("booked");
            let mut told = class.told.clone();
            told.insert(Field::PersonId, person);
            told.insert(Field::BookingId, visit.id.text());
            told.insert(Field::SessionId, class.id.clone());
            told.insert(Field::BookingState, state.to_owned());
            if let Some(pass) = id(visit.service_id.as_ref()) {
                told.insert(Field::PassId, pass);
            }
            rows.extend(past(&told, class.day, today));
            rows.push(ToldRow {
                part: ImportPart::Bookings,
                told,
            });
        }
        Some(rows)
    }
}

impl StaffList {
    pub fn names(self) -> impl Iterator<Item = (String, String)> {
        let staff = self.staff_members.into_iter();
        staff.filter_map(|one| Some((one.id.as_ref()?.text(), one.called()?)))
    }
}

impl KindList {
    pub fn names(self) -> impl Iterator<Item = (String, String)> {
        let kinds = self.session_types.into_iter();
        kinds.filter_map(|one| Some((one.id.text(), one.name?)))
    }
}

impl AppointmentList {
    pub fn is_empty(&self) -> bool {
        self.appointments.is_empty()
    }

    pub fn rows(self, names: &Names, today: Date) -> Option<Vec<ToldRow>> {
        let mut rows = Vec::new();
        for one in self.appointments {
            let person = id(one.client_id.as_ref());
            // Time that is blocked has no client, and nobody has a place while they wait.
            let Some(person) = person.filter(|_| !one.is_waitlist) else {
                continue;
            };
            let day = day_of(&one.start_date_time)?;
            let word = |list: &BTreeMap<String, String>, of: Option<&Id>| {
                let id = id(of)?;
                // A name that we do not find must still be seen by a person.
                Some(list.get(&id).cloned().unwrap_or(id))
            };
            let said = row(
                ImportPart::Appointments,
                [
                    (Field::PersonId, Some(person)),
                    (Field::BookingId, Some(one.id.text())),
                    (
                        Field::Service,
                        word(&names.kinds, one.session_type_id.as_ref()),
                    ),
                    (Field::Staff, word(&names.staff, one.staff_id.as_ref())),
                    (Field::Day, Some(one.start_date_time)),
                    (Field::EndTime, one.end_date_time),
                    (Field::PassId, id(one.client_service_id.as_ref())),
                    (Field::BookingState, one.status.map(|status| state(&status))),
                ],
            );
            rows.extend(past(&said.told, day, today));
            rows.push(said);
        }
        Some(rows)
    }
}

/// One that we do not know, such as `Requested`, stays as it is, and its row says so.
fn state(word: &str) -> String {
    let known = match word {
        "Booked" | "Confirmed" => "booked",
        "Arrived" | "Completed" => "attended",
        "NoShow" => "no_show",
        "LateCancelled" => "late_cancelled",
        "Cancelled" => "cancelled",
        other => other,
    };
    known.to_owned()
}

impl SaleList {
    /// A row for each thing that was sold. A sale without a client is not read, because nobody would
    /// find it here.
    pub fn rows(self) -> Vec<ToldRow> {
        let mut rows = Vec::new();
        for sale in self.sales {
            let Some(person) = id(sale.client_id.as_ref()) else {
                continue;
            };
            let kinds = sale.payments.unwrap_or_default().into_iter();
            let kinds: Vec<String> = kinds.filter_map(|payment| payment.kind).collect();
            let items = sale.purchased_items.unwrap_or_default().into_iter();
            for (number, item) in (1_u32..).zip(items) {
                // As a file with several rows of one sale is read.
                let name = match number {
                    1 => sale.id.text(),
                    more => format!("{}#{more}", sale.id.text()),
                };
                rows.push(row(
                    ImportPart::PastSales,
                    [
                        (Field::PersonId, Some(person.clone())),
                        (Field::SaleId, Some(name)),
                        (Field::Description, item.description),
                        (Field::Day, Some(sale.sold_at.clone())),
                        (Field::Total, Some(amount(&item.total_amount))),
                        (
                            Field::PaidWith,
                            Some(kinds.join(", ")).filter(|kinds| !kinds.is_empty()),
                        ),
                    ],
                ));
            }
        }
        rows
    }
}

/// Whether an answer is about someone else than the one we asked for. Then the question was not
/// understood, and all of it is worth nothing.
fn is_of_other(said: Option<&Id>, person: &str) -> bool {
    said.is_some_and(|id| id.text() != person)
}

impl ServiceList {
    pub fn rows(self, person: &str, today: Date) -> Option<Vec<ToldRow>> {
        let mut rows = Vec::new();
        for pass in self.client_services {
            if is_of_other(pass.client_id.as_ref(), person) {
                return None;
            }
            // One that was given back is over. To say nothing of it would leave ours as it is.
            let over = pass.returned.then(|| today.yesterday().ok()).flatten();
            let ends = over.map(|day| day.to_string()).or(pass.expiration_date);
            // Below zero, someone came more often than they had paid for. Nothing is left then.
            let count = |count: Option<i64>| count.map(|count| count.max(0).to_string());
            rows.push(row(
                ImportPart::Passes,
                [
                    (Field::PersonId, Some(person.to_owned())),
                    (Field::PassId, Some(pass.id.text())),
                    (Field::Product, Some(pass.name)),
                    (Field::VisitsLeft, count(pass.remaining)),
                    (Field::VisitsTotal, count(pass.count)),
                    (Field::BoughtOn, pass.payment_date),
                    (Field::StartsOn, pass.active_date),
                    (Field::ExpiresOn, ends),
                ],
            ));
        }
        Some(rows)
    }
}

impl VisitList {
    pub fn rows(self, person: &str) -> Option<Vec<ToldRow>> {
        let mut rows = Vec::new();
        for visit in self.visits {
            if is_of_other(visit.client_id.as_ref(), person) {
                return None;
            }
            let state = visit.outcome.word().map(str::to_owned);
            rows.push(row(
                ImportPart::PastVisits,
                [
                    (Field::PersonId, Some(person.to_owned())),
                    (Field::BookingId, Some(visit.id.text())),
                    (Field::Service, visit.name),
                    (Field::Day, visit.start_date_time),
                    (Field::Staff, visit.staff.as_ref().and_then(Staff::called)),
                    (Field::BookingState, state),
                ],
            ));
        }
        Some(rows)
    }
}
