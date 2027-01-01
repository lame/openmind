//! What the names of the old system stand for: finding what a person decided, and what of ours a
//! name could mean.

use std::collections::BTreeMap;

use openmind_contract::imports::ImportChoice;
use openmind_contract::products::{CoverageLine, ProductCopy};
use openmind_contract::services::ServiceCopy;
use openmind_core::id::{Id, Product, Service};
use openmind_core::import::NameKind;
use openmind_core::import::columns::Field;
use openmind_core::import::matching::suggest;
use openmind_core::import::record::Record;
use openmind_core::pass::UsesLeft;
use openmind_core::product::{
    Digital, Lasts, MembershipTerms, ProductKind, ProductTerms, StartsOn, Validity,
};
use openmind_core::search::words_of_name;
use openmind_core::service::{Delivery, ServiceKind};
use openmind_core::slug::Slug;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::imports::{ImportRow, NameRow};
use openmind_ports::repos::products::ProductRow;
use openmind_ports::repos::services::ServiceRow;

use super::round::Round;
use crate::form::LONGEST_NAME;

const USUAL_MINUTES: u32 = 60;
const USUAL_PLACES: u32 = 20;

/// In small letters without signs, so `10-Class Pass` and `10 class pass` are one.
pub(super) fn plain(name: &str) -> String {
    words_of_name(name).join(" ")
}

pub(super) struct Names(pub Vec<NameRow>);

impl Names {
    pub fn get(&self, kind: NameKind, name: &str) -> Option<&NameRow> {
        let plain = plain(name);
        let mut rows = self.0.iter();
        rows.find(|row| row.kind == kind && row.plain == plain)
    }
}

/// The id of one of ours, and what it is called.
type Known = (String, Vec<String>);

/// Everything of ours that a name can stand for, by kind.
pub(super) struct Ours(BTreeMap<NameKind, Vec<Known>>);

impl Ours {
    pub fn read(import: &ImportRow, repos: &dyn Repos) -> Result<Self, DbFault> {
        let mut all: BTreeMap<_, Vec<_>> = BTreeMap::new();
        let services = repos.services().all()?.into_iter();
        let services = services.filter(|one| one.kind.is_planned()).map(|one| {
            let names = one.copy.into_values().map(|copy| copy.name.into_typed());
            (one.id.to_string(), names.collect())
        });
        all.insert(NameKind::Service, services.collect());
        let staff = repos.schedule().staff_of(&import.studio)?.into_iter();
        let staff = staff.map(|one| {
            let name = format!("{} {}", one.name.given, one.name.family);
            (one.person.to_string(), vec![name])
        });
        all.insert(NameKind::Staff, staff.collect());
        all.insert(NameKind::Room, rooms(import, repos)?);
        all.insert(NameKind::Appointment, options(repos)?);
        for product in repos.products().all()? {
            let kind = match product.terms.kind() {
                ProductKind::DropIn | ProductKind::Pack => NameKind::Pass,
                ProductKind::Membership => NameKind::Membership,
                ProductKind::Course
                | ProductKind::GiftCard
                | ProductKind::Retail
                | ProductKind::Fee
                | ProductKind::Rental => continue,
            };
            if product.merchant == import.merchant {
                let names = product
                    .copy
                    .into_values()
                    .map(|copy| copy.name.into_typed());
                let one = (product.id.to_string(), names.collect());
                all.entry(kind).or_default().push(one);
            }
        }
        Ok(Self(all))
    }

    fn of(&self, kind: NameKind) -> &[Known] {
        self.0.get(&kind).map_or(&[], Vec::as_slice)
    }

    pub fn has(&self, kind: NameKind, id: &str) -> bool {
        self.of(kind).iter().any(|(one, _)| one == id)
    }

    /// All of them, as a person chooses.
    pub fn choices(&self) -> Vec<ImportChoice> {
        let all = self.0.iter().flat_map(|(kind, known)| {
            known.iter().map(|(id, names)| ImportChoice {
                kind: *kind,
                our_id: id.clone(),
                name: names.first().cloned().unwrap_or_default(),
            })
        });
        all.collect()
    }

    /// The one that a name most likely means.
    pub fn likely(&self, kind: NameKind, name: &str) -> Option<String> {
        suggest(name, self.of(kind)).cloned()
    }
}

fn rooms(import: &ImportRow, repos: &dyn Repos) -> Result<Vec<Known>, DbFault> {
    let mut places = repos.places().locations()?;
    places.retain(|place| place.studio == import.studio);
    let rooms = repos.places().rooms()?.into_iter();
    let rooms = rooms.filter(|room| places.iter().any(|place| place.id == room.location));
    Ok(rooms
        .map(|room| (room.id.to_string(), vec![room.name]))
        .collect())
}

/// Each with the name of its service too, such as "Private yoga 60 minutes".
fn options(repos: &dyn Repos) -> Result<Vec<Known>, DbFault> {
    let services = repos.services().all()?;
    let options = repos.appointments().options()?.into_iter().map(|option| {
        let service = services.iter().find(|one| one.id == option.service);
        let mut names = Vec::new();
        for (language, copy) in option.copy {
            let of_service = service.and_then(|service| service.copy.get(&language));
            let of_service = of_service.map_or("", |copy| copy.name.as_typed());
            names.push(format!("{of_service} {}", copy.name));
            names.push(copy.name.as_typed().to_owned());
        }
        (option.id.to_string(), names)
    });
    Ok(options.collect())
}

fn short(name: &str) -> String {
    name.trim().chars().take(LONGEST_NAME).collect()
}

fn language(round: &Round<'_>) -> Result<String, DbFault> {
    let company = round.repos.company().get()?;
    let column = "default_locale";
    let company = company.ok_or(DbFault::Corrupt { column })?;
    Ok(company.default_locale.as_str().to_owned())
}

/// Notes what was made for a name. `None`: no person asked for a new one, or an earlier row made it.
fn to_make((kind, name): (NameKind, &str), round: &Round<'_>) -> Result<Option<NameRow>, DbFault> {
    let rows = Names(round.repos.imports().names(&round.import.id)?);
    let row = rows.get(kind, name).cloned();
    Ok(row.filter(|row| row.our_id.is_none()))
}

fn note(row: NameRow, id: String, round: &Round<'_>) -> Result<(), DbFault> {
    let row = NameRow {
        our_id: Some(id),
        made: true,
        ..row
    };
    round.repos.imports().decide(&round.import.id, &row, None)
}

fn known(kind: NameKind, name: &str, round: &Round<'_>) -> Result<Option<String>, DbFault> {
    let rows = Names(round.repos.imports().names(&round.import.id)?);
    Ok(rows.get(kind, name).and_then(|row| row.our_id.clone()))
}

/// The service of a class. Makes it the first time, if a person wanted that.
pub(super) fn service(record: &Record, round: &Round<'_>) -> Result<Id<Service>, DbFault> {
    let name = record.text(Field::Service).unwrap_or_default();
    if let Some(row) = to_make((NameKind::Service, name), round)? {
        let repos = round.repos;
        let otherwise: Slug = "class"
            .parse()
            .map_err(|_| DbFault::Corrupt { column: "slug" })?;
        let copy = ServiceCopy {
            name: short(name).into(),
            summary: String::new().into(),
            description: String::new().into(),
        };
        let new = ServiceRow {
            id: round.ask.new_id()?,
            kind: ServiceKind::Class,
            slug: Slug::of(name, &otherwise).apart_from(&repos.services().slugs()?),
            copy: BTreeMap::from([(language(round)?, copy)]),
            minutes: record.count(Field::Minutes).unwrap_or(USUAL_MINUTES),
            default_capacity: record.count(Field::Capacity).unwrap_or(USUAL_PLACES),
            delivery: Delivery::InPerson,
            version: 1,
        };
        repos.services().add(&new)?;
        note(row, new.id.to_string(), round)?;
        return Ok(new.id);
    }
    super::round::ours(known(NameKind::Service, name, round)?.as_deref())
}

/// The product of a pass or membership. Makes it the first time, if a person wanted that: not for
/// sale, and good for every class.
pub(super) fn product(
    kind: NameKind,
    record: &Record,
    terms: impl FnOnce() -> ProductTerms,
    round: &Round<'_>,
) -> Result<Id<Product>, DbFault> {
    let name = record.text(Field::Product).unwrap_or_default();
    let Some(row) = to_make((kind, name), round)? else {
        return super::round::ours(known(kind, name, round)?.as_deref());
    };
    let copy = ProductCopy {
        name: short(name).into(),
        summary: String::new().into(),
    };
    let new = ProductRow {
        id: round.ask.new_id()?,
        merchant: round.import.merchant.clone(),
        terms: terms(),
        copy: BTreeMap::from([(language(round)?, copy)]),
        digital: Digital::None,
        level: None,
        tax_rate: None,
        on_sale: false,
        coverage: vec![CoverageLine::default()],
        version: 1,
    };
    round.repos.products().add(&new)?;
    note(row, new.id.to_string(), round)?;
    Ok(new.id)
}

/// A pack like the one that a row is of.
pub(super) fn pack(record: &Record) -> ProductTerms {
    let left = match record.uses(Field::VisitsLeft) {
        Some(UsesLeft::Count(left)) => left,
        Some(UsesLeft::Unlimited) | None => 1,
    };
    let uses = record.count(Field::VisitsTotal).unwrap_or(left);
    let uses = u16::try_from(uses).ok().and_then(std::num::NonZeroU16::new);
    ProductTerms::Pack {
        uses: uses.unwrap_or(std::num::NonZeroU16::MIN),
        valid: Validity {
            starts: StartsOn::Purchase,
            lasts: Lasts::Forever,
        },
    }
}

/// The terms of the membership of ours that a name stands for, if it is there already.
pub(super) fn terms_of(
    record: &Record,
    round: &Round<'_>,
) -> Result<Option<MembershipTerms>, DbFault> {
    let name = record.text(Field::Product).unwrap_or_default();
    let Some(id) = known(NameKind::Membership, name, round)? else {
        return Ok(None);
    };
    let terms = round
        .repos
        .products()
        .terms(&super::round::ours(Some(&id))?)?;
    Ok(match terms {
        Some(ProductTerms::Membership(terms)) => Some(terms),
        Some(_) | None => None,
    })
}
