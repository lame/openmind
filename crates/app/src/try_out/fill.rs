//! Fills an empty try-out studio with what anyone can read at a real one, under the same ids. So a
//! website that was built on it needs only another address for the real one.
//!
//! Left out: courses, taxes, and what can't be read, such as rooms and tags. A full class has one
//! place here, because a class without any can't be.

use std::collections::BTreeMap;
use std::str::FromStr;

use jiff::Timestamp;
use jiff::civil::Time;
use openmind_contract::appointments::{AppointmentOptionInfo, OptionStaff};
use openmind_contract::instructors::InstructorInfo;
use openmind_contract::places::StudioInfo;
use openmind_contract::products::{CoverageLine, Offer, ProductCopy};
use openmind_contract::schedule::PublicSession;
use openmind_contract::services::ServiceInfo;
use openmind_contract::snapshot::Snapshot;
use openmind_core::access::{HeldRole, Role, RoleAt, Scope};
use openmind_core::appointment::hours::{Hours, OpenLine, OpenOn, OpenTimes, Opening};
use openmind_core::appointment::{Around, TimeRules};
use openmind_core::id::{Id, Kind, Merchant, Person, Product, Studio};
use openmind_core::money::Cents;
use openmind_core::product::{
    Audience, Digital, Lasts, Price, ProductKind, ProductTerms, StartsOn, Validity,
};
use openmind_core::schedule::{Changed, Day, SessionState, Slot};
use openmind_core::studio::StudioState;
use openmind_ports::database::DbFault;
use openmind_ports::repos::appointments::OptionRow;
use openmind_ports::repos::people::{NewEmail, NewPerson, PersonName, SignsIn};
use openmind_ports::repos::places::{LocationRow, StudioRow};
use openmind_ports::repos::products::{PriceRow, ProductRow};
use openmind_ports::repos::saved_cards::{CardState, Payer, SavedCardRow};
use openmind_ports::repos::schedule::{Profile, SessionRow, Staging};
use openmind_ports::repos::services::ServiceRow;
use openmind_ports::repos::team::NewGrant;
use openmind_ports::repos::{Company, Ending, NewCompany, Repos, Store};

use crate::action::Ask;
use crate::card_accounts::made_up;

/// Private sessions can be had at these hours of each day. The real ones are nobody's business.
const OPENS: i8 = 9;
const CLOSES: i8 = 18;
const OWNER: &str = "owner@example.com";
const CLIENT: &str = "client@example.com";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotFilled {
    /// It is no try-out studio, or it has something already.
    NotEmpty,
    /// It is not what a studio of this release answers.
    Unreadable,
    Db(DbFault),
}

impl From<DbFault> for NotFilled {
    fn from(fault: DbFault) -> Self {
        Self::Db(fault)
    }
}

struct Filling<'a> {
    from: &'a Snapshot,
    repos: &'a dyn Repos,
    ask: &'a Ask<'a>,
    now: Timestamp,
}

pub fn fill(store: &dyn Store, from: &Snapshot, ask: &Ask<'_>) -> Result<(), NotFilled> {
    let mut filled = Err(NotFilled::Unreadable);
    let done = store.change(&mut |repos| {
        let filling = Filling {
            from,
            repos,
            ask,
            now: ask.now,
        };
        filled = filling.all();
        Ok(if filled.is_ok() {
            Ending::Keep
        } else {
            Ending::Undo
        })
    });
    // Something that it names is not there.
    if let Err(NotFilled::Db(DbFault::Constraint(_))) = &filled {
        return Err(NotFilled::Unreadable);
    }
    done?;
    filled
}

fn read<T: FromStr>(text: &str) -> Result<T, NotFilled> {
    text.parse().map_err(|_| NotFilled::Unreadable)
}

fn studio_row(info: &StudioInfo) -> Result<StudioRow, NotFilled> {
    Ok(StudioRow {
        id: info.studio_id.clone(),
        slug: read(&info.slug)?,
        name: info.name.clone(),
        style: info.style,
        time_zone: read(&info.time_zone)?,
        locale: read(&info.language)?,
        state: StudioState::Open,
        version: 1,
    })
}

/// Which services have a tag can't be read. So a pass for some of them is one for all here.
fn coverage(lines: &[CoverageLine]) -> Vec<CoverageLine> {
    let mut found = Vec::new();
    for line in lines {
        // The option comes later than what is sold.
        let line = CoverageLine {
            service_tag_id: None,
            appointment_option_id: None,
            ..line.clone()
        };
        if !found.contains(&line) {
            found.push(line);
        }
    }
    found
}

fn names(line: &CoverageLine, option: &AppointmentOptionInfo) -> bool {
    line.service_id.as_ref() == Some(&option.service_id)
}

impl Filling<'_> {
    fn new_id<K: Kind>(&self) -> Result<Id<K>, NotFilled> {
        Ok(self.ask.new_id()?)
    }

    fn all(&self) -> Result<(), NotFilled> {
        let is_empty = self.repos.try_out().is_one()? && self.repos.company().get()?.is_none();
        if !is_empty {
            return Err(NotFilled::NotEmpty);
        }
        let merchant = self.company()?;
        self.owner()?;
        self.client(&merchant)?;
        for service in &self.from.facts.services.items {
            self.service(service)?;
        }
        for (position, instructor) in (0..).zip(&self.from.facts.instructors.items) {
            self.instructor(instructor, position)?;
        }
        // A course needs its runs, which are left out.
        let offers = self.from.facts.products.items.iter();
        for offer in offers.filter(|one| one.terms.kind() != ProductKind::Course) {
            self.offer(offer, &merchant)?;
        }
        for (position, option) in (0..).zip(&self.from.facts.private_sessions.items) {
            self.option(option, position, &merchant)?;
        }
        for schedule in &self.from.schedules {
            for session in &schedule.sessions {
                self.session(session, &schedule.studio_id)?;
            }
        }
        Ok(())
    }

    fn company(&self) -> Result<Id<Merchant>, NotFilled> {
        let facts = &self.from.facts;
        let (first, others) = facts
            .studios
            .items
            .split_first()
            .ok_or(NotFilled::Unreadable)?;
        let studio = studio_row(first)?;
        let offer = facts.products.items.first();
        let currency = offer.map_or("USD", |offer| offer.currency.as_str());
        let merchant: Id<Merchant> = match offer {
            Some(offer) => offer.merchant_id.clone(),
            None => self.new_id()?,
        };
        let language = facts.company.languages.first();
        let locale = read(language.ok_or(NotFilled::Unreadable)?)?;
        self.repos.company().found(
            &NewCompany {
                company: self.new_id()?,
                merchant: merchant.clone(),
                studio: studio.id.clone(),
                name: facts.company.name.clone(),
                studio_name: studio.name,
                studio_slug: studio.slug,
                studio_style: studio.style,
                locale: studio.locale,
                time_zone: studio.time_zone,
                currency: read(currency)?,
            },
            self.now,
        )?;
        self.repos.company().change(&Company {
            name: facts.company.name.clone(),
            default_locale: locale,
            brand: facts.company.brand.clone(),
            version: 1,
        })?;
        self.repos
            .places()
            .set_state(&studio.id, StudioState::Open)?;
        self.repos.books().go_live(&merchant, self.now)?;
        for other in others {
            self.repos
                .places()
                .add_studio(&studio_row(other)?, self.now)?;
        }
        for studio in &facts.studios.items {
            for place in &studio.locations {
                self.repos.places().add_location(&LocationRow {
                    id: place.location_id.clone(),
                    studio: studio.studio_id.clone(),
                    name: place.name.clone(),
                    address: place.address.clone(),
                    version: 1,
                })?;
            }
        }
        Ok(merchant)
    }

    fn person(&self, (given, family): (&str, &str), email: &str) -> Result<Id<Person>, NotFilled> {
        let person: Id<Person> = self.new_id()?;
        let name = PersonName {
            given: given.to_owned(),
            family: family.to_owned(),
        };
        let new = NewPerson {
            id: person.clone(),
            name,
            locale: None,
        };
        self.repos.people().add(&new, self.now)?;
        self.repos.people().add_email(&NewEmail {
            id: self.new_id()?,
            person: person.clone(),
            email: read(email)?,
            signs_in: SignsIn::Yes,
            verified_at: Some(self.now),
        })?;
        Ok(person)
    }

    /// Cards are paid at the made-up provider, which knows this client and two cards of theirs.
    fn client(&self, merchant: &Id<Merchant>) -> Result<(), NotFilled> {
        made_up(merchant, self.repos, self.ask)?;
        let payer = Payer {
            person: self.person(("Cleo", "Client"), CLIENT)?,
            merchant: merchant.clone(),
        };
        let cards = self.repos.saved_cards();
        cards.keep_customer(&payer, &read("cus_000")?)?;
        for (known_as, last4, is_default) in [("pm_001", "0005", false), ("pm_000", "4242", true)] {
            cards.add(&SavedCardRow {
                id: self.new_id()?,
                payer: payer.clone(),
                known_as: read(known_as)?,
                brand: "visa".to_owned(),
                last4: last4.to_owned(),
                expires: Some("2030-12".to_owned()),
                is_default,
                state: CardState::Usable,
            })?;
        }
        Ok(())
    }

    /// So that someone can look at the office too.
    fn owner(&self) -> Result<(), NotFilled> {
        let person = self.person(("Olive", "Owner"), OWNER)?;
        let grant = NewGrant {
            id: self.new_id()?,
            person,
            role: RoleAt {
                role: HeldRole::Named(Role::Owner),
                at: Scope::Company,
            },
            by: None,
        };
        Ok(self.repos.team().give(&grant, self.now)?)
    }

    fn service(&self, info: &ServiceInfo) -> Result<(), NotFilled> {
        self.repos.services().add(&ServiceRow {
            id: info.service_id.clone(),
            kind: info.kind,
            slug: read(&info.slug)?,
            copy: info.copy.clone(),
            minutes: info.minutes,
            default_capacity: info.default_capacity,
            delivery: info.delivery,
            version: 1,
        })?;
        Ok(())
    }

    fn instructor(&self, info: &InstructorInfo, position: u32) -> Result<(), NotFilled> {
        let name = info.copy.values().next().map(|copy| copy.name.clone());
        let person = NewPerson {
            id: info.person_id.clone(),
            name: PersonName {
                given: name.unwrap_or_default().as_typed().to_owned(),
                family: String::new(),
            },
            locale: None,
        };
        self.repos.people().add(&person, self.now)?;
        self.repos.schedule().set_profile(&Profile {
            person: info.person_id.clone(),
            slug: read(&info.slug)?,
            copy: info.copy.clone(),
            position,
            published: true,
        })?;
        Ok(())
    }

    fn offer(&self, offer: &Offer, merchant: &Id<Merchant>) -> Result<(), NotFilled> {
        self.repos.products().add(&ProductRow {
            id: offer.product_id.clone(),
            merchant: merchant.clone(),
            terms: offer.terms.clone(),
            copy: offer.copy.clone(),
            digital: Digital::None,
            level: None,
            tax_rate: None,
            on_sale: true,
            coverage: coverage(&offer.coverage),
            version: 1,
        })?;
        self.price(&offer.product_id, offer.price, Audience::Everyone)?;
        self.price(
            &offer.product_id,
            offer.new_client_price,
            Audience::NewClients,
        )
    }

    fn price(
        &self,
        product: &Id<Product>,
        amount: Option<Cents>,
        audience: Audience,
    ) -> Result<(), NotFilled> {
        let Some(amount) = amount else {
            return Ok(());
        };
        self.repos.products().add_price(&PriceRow {
            id: self.new_id()?,
            product: product.clone(),
            price: Price {
                amount,
                from: self.now,
                until: None,
                audience,
            },
            label: None,
        })?;
        Ok(())
    }

    /// One private session is a product too, with the price of the option. It can be bought alone if
    /// nothing else that is sold covers it.
    fn hour(
        &self,
        info: &AppointmentOptionInfo,
        merchant: &Id<Merchant>,
        price: Option<Cents>,
        is_for_all: bool,
    ) -> Result<Id<Product>, NotFilled> {
        let mut offers = self.from.facts.products.items.iter();
        let is_sold = offers.any(|offer| offer.coverage.iter().any(|line| names(line, info)));
        let id: Id<Product> = self.new_id()?;
        let copy = info.copy.iter().map(|(language, copy)| {
            let copy = ProductCopy {
                name: copy.name.clone(),
                summary: copy.summary.clone(),
            };
            (language.clone(), copy)
        });
        self.repos.products().add(&ProductRow {
            id: id.clone(),
            merchant: merchant.clone(),
            terms: ProductTerms::DropIn {
                valid: Validity {
                    starts: StartsOn::Purchase,
                    lasts: Lasts::Forever,
                },
            },
            copy: copy.collect::<BTreeMap<_, _>>(),
            digital: Digital::None,
            level: None,
            tax_rate: None,
            on_sale: is_for_all && !is_sold,
            coverage: vec![CoverageLine {
                service_id: Some(info.service_id.clone()),
                ..CoverageLine::default()
            }],
            version: 1,
        })?;
        self.price(&id, price, Audience::Everyone)?;
        Ok(id)
    }

    fn option(
        &self,
        info: &AppointmentOptionInfo,
        position: u32,
        merchant: &Id<Merchant>,
    ) -> Result<(), NotFilled> {
        let mut staff = Vec::new();
        for one in &info.instructors {
            let own = match one.own_price {
                Some(price) => Some(self.hour(info, merchant, Some(price), false)?),
                None => None,
            };
            staff.push(OptionStaff {
                person_id: one.instructor_id.clone(),
                own_product_id: own,
            });
            for studio in &self.from.facts.studios.items {
                self.open_hours(one.instructor_id.as_str(), &studio.studio_id)?;
            }
        }
        self.repos.appointments().add_option(&OptionRow {
            id: info.appointment_option_id.clone(),
            service: info.service_id.clone(),
            product: self.hour(info, merchant, info.price, true)?,
            copy: info.copy.clone(),
            minutes: info.minutes,
            people_max: info.people_max,
            held_at: info.held_at,
            around: Around::default(),
            way: info.way,
            paid: info.paid,
            pay_days: info.pay_days,
            deposit: info.deposit,
            uses: info.uses,
            position,
            rooms: Vec::new(),
            staff,
        })?;
        Ok(())
    }

    fn open_hours(&self, person: &str, studio: &Id<Studio>) -> Result<(), NotFilled> {
        let person = read(person)?;
        let hours = Hours::new(
            Time::constant(OPENS, 0, 0, 0),
            Time::constant(CLOSES, 0, 0, 0),
        );
        let hours = hours.map_err(|_| NotFilled::Unreadable)?;
        let days = Day::ALL.into_iter().map(|day| OpenLine {
            on: OpenOn::Every(day),
            hours,
            opening: Opening::Open,
        });
        let appointments = self.repos.appointments();
        appointments.set_hours(&person, studio, &OpenTimes(days.collect()))?;
        appointments.set_time_rules(&person, &TimeRules::default())?;
        Ok(())
    }

    fn session(&self, one: &PublicSession, studio: &Id<Studio>) -> Result<(), NotFilled> {
        let is_course = one.course_run_id.is_some();
        let is_past = one.when.starts_at <= self.now;
        if one.cancelled || is_course || is_past {
            return Ok(());
        }
        let shown = &self.from.facts.instructors.items;
        let instructor = one.instructor_id.clone();
        let instructor = instructor.filter(|id| shown.iter().any(|one| one.person_id == *id));
        self.repos.schedule().add_session(&SessionRow {
            id: one.session_id.clone(),
            service: one.service_id.clone(),
            studio: studio.clone(),
            in_series: None,
            course: None,
            slot: Slot {
                day: one.when.day,
                time: read(&one.when.time)?,
                starts_at: one.when.starts_at,
                ends_at: one.when.ends_at,
            },
            staging: Staging {
                room: None,
                instructor,
                capacity: one.places_left.max(1),
                online_capacity: one.online_places_left,
            },
            private: None,
            state: SessionState::Open,
            changed: Changed::default(),
            cancelled_reason: None,
            version: 1,
        })?;
        Ok(())
    }
}
