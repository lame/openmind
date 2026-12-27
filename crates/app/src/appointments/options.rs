//! What can be booked privately: the list for clients, and the one that staff change.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU16;

use openmind_contract::appointments::{
    AppointmentOptionCreated, AppointmentOptionInfo, AppointmentOptions, ArchiveAppointmentOption,
    ChangeAppointmentOption, CreateAppointmentOption, OfficeOption, OfficeOptions, OptionCopy,
    OptionInstructor, OptionPlan, OptionStaff,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::appointment::{Around, HeldAt, PaidWhen, Way};
use openmind_core::id::{AppointmentOption, Id, Person, Product};
use openmind_core::money::Cents;
use openmind_core::order::{TaxMode, TaxRate};
use openmind_core::product::ProductKind;
use openmind_core::service::ServiceKind;
use openmind_ports::database::DbFault;
use openmind_ports::repos::appointments::OptionRow;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::products::{PriceRow, ProductRow};
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::standing::{check_none, keep_to_rooms};
use super::{offered, option};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::card_accounts::takes_cards;
use crate::form::{Form, LONGEST_NAME, LONGEST_SUMMARY};
use crate::instructors::shown_instructors;
use crate::products::{price_for_everyone, product, runs_offer};
use crate::sales::billing::tax_today;
use crate::services::{LONGEST_MINUTES, SHORTEST_MINUTES};
use crate::version::{check_unchanged, version_of};

const MOST_PEOPLE: u16 = 50;
const MOST_ROOMS: usize = 50;
const MOST_STAFF: usize = 100;
const LONGEST_AROUND: u16 = 240;
const MOST_PAY_DAYS: u16 = 90;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListAppointmentOptions {}

/// What the options are told with.
struct Told {
    shown: BTreeSet<Id<Person>>,
    prices: Vec<PriceRow>,
}

impl Told {
    fn info(
        &self,
        row: OptionRow,
        repos: &dyn Repos,
        ask: &Ask<'_>,
    ) -> Result<AppointmentOptionInfo, Stop> {
        let price = |product: &Id<Product>| price_for_everyone(&self.prices, product, ask);
        let price_of_all = price(&row.product);
        let staff = row.staff.iter();
        let shown = staff.filter(|one| self.shown.contains(&one.person_id));
        let instructors = shown.map(|one| OptionInstructor {
            instructor_id: one.person_id.clone(),
            own_price: one.own_product_id.as_ref().and_then(price),
        });
        let seller = seller_of(&row.product, repos)?;
        let tax = tax_today(&row.product, &seller, repos, ask.now)?;
        Ok(AppointmentOptionInfo {
            instructors: instructors.collect(),
            price: price_of_all,
            currency: seller.currency.to_string(),
            adds_tax: seller.tax_mode == TaxMode::Exclusive && tax != TaxRate::NONE,
            takes_cards: takes_cards(&seller.id, repos)?,
            appointment_option_id: row.id,
            service_id: row.service,
            copy: row.copy,
            minutes: row.minutes,
            people_max: row.people_max,
            held_at: row.held_at,
            way: row.way,
            paid: row.paid,
            pay_days: row.pay_days,
            deposit: row.deposit,
            uses: row.uses,
        })
    }
}

fn seller_of(id: &Id<Product>, repos: &dyn Repos) -> Result<MerchantRow, Stop> {
    let seller = product(id, repos)?.merchant;
    let mut merchants = repos.books().merchants()?.into_iter();
    let found = merchants.find(|one| one.id == seller);
    Ok(found.ok_or(DbFault::Corrupt {
        column: "merchant_id",
    })?)
}

impl Query for ListAppointmentOptions {
    type Answer = AppointmentOptions;
    const FACTS: Facts = Facts {
        name: "list_appointment_options",
        path: "/api/v1/appointments/options",
        title: "Private sessions",
        description: "What can be booked privately: how long it takes, for how many, where, what it costs and with whom. `list_free_times` then says when.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AppointmentOptions, Stop> {
        let told = Told {
            shown: shown_instructors(repos)?,
            prices: repos.products().prices(ask.now)?,
        };
        let mut items = Vec::new();
        for row in offered(repos)? {
            if row.way != Way::StaffOnly {
                items.push(told.info(row, repos, ask)?);
            }
        }
        Ok(AppointmentOptions { items })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListOfficeOptions {}

fn plan(row: OptionRow) -> OptionPlan {
    OptionPlan {
        service_id: row.service,
        product_id: row.product,
        copy: row.copy,
        minutes: row.minutes,
        people_max: row.people_max,
        held_at: row.held_at,
        before_minutes: row.around.before,
        after_minutes: row.around.after,
        way: row.way,
        paid: row.paid,
        pay_days: row.pay_days,
        deposit: row.deposit,
        uses: row.uses,
        position: row.position,
        room_ids: row.rooms,
        staff: row.staff,
    }
}

fn office(row: OptionRow) -> Result<OfficeOption, Stop> {
    let id = row.id.clone();
    let option = plan(row);
    Ok(OfficeOption {
        appointment_option_id: id,
        version: version_of(&option)?,
        option,
    })
}

impl Query for ListOfficeOptions {
    type Answer = OfficeOptions;
    const FACTS: Facts = Facts {
        name: "list_office_options",
        path: "/api/v1/appointments/options/office",
        title: "Private sessions for staff",
        description: "Every way to have a private session, also those that only staff book, with its rooms, its people and the time around it.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::ScheduleView)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<OfficeOptions, Stop> {
        let rows = repos.appointments().options()?.into_iter();
        let items: Result<_, Stop> = rows.map(office).collect();
        Ok(OfficeOptions { items: items? })
    }
}

fn read_copy(form: &mut Form, copy: &OptionCopy) -> OptionCopy {
    OptionCopy {
        name: form.text("option.copy.name", &copy.name, LONGEST_NAME),
        summary: form.maybe_text("option.copy.summary", &copy.summary, LONGEST_SUMMARY),
    }
}

/// The option as it was described, once all that it names is there.
fn read(
    id: Id<AppointmentOption>,
    plan: &OptionPlan,
    repos: &dyn Repos,
) -> Result<OptionRow, Stop> {
    let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
    let mut form = Form::default();
    form.languages("option.copy", &plan.copy, &company.default_locale);
    let copy = plan.copy.iter();
    let copy = copy.map(|(language, copy)| (language.clone(), read_copy(&mut form, copy)));
    let copy = copy.collect();
    check_numbers(&mut form, plan);
    check_service(&mut form, plan, repos)?;
    check_products(&mut form, plan, repos)?;
    check_rooms(&mut form, plan, repos)?;
    check_staff(&mut form, plan, repos)?;
    form.finish()?;
    Ok(OptionRow {
        id,
        copy,
        service: plan.service_id.clone(),
        product: plan.product_id.clone(),
        minutes: plan.minutes,
        people_max: plan.people_max,
        held_at: plan.held_at,
        around: Around {
            before: plan.before_minutes,
            after: plan.after_minutes,
        },
        way: plan.way,
        paid: plan.paid,
        pay_days: plan.pay_days,
        deposit: plan.deposit,
        uses: plan.uses,
        position: plan.position,
        rooms: plan.room_ids.clone(),
        staff: plan.staff.clone(),
    })
}

fn check_numbers(form: &mut Form, plan: &OptionPlan) {
    let fits = (SHORTEST_MINUTES..=LONGEST_MINUTES).contains(&plan.minutes);
    form.check("option.minutes", fits);
    let fits = (1..=MOST_PEOPLE).contains(&plan.people_max);
    form.check("option.people_max", fits);
    form.check(
        "option.before_minutes",
        plan.before_minutes <= LONGEST_AROUND,
    );
    form.check("option.after_minutes", plan.after_minutes <= LONGEST_AROUND);
    let fits = match plan.paid {
        PaidWhen::Invoice => plan
            .pay_days
            .is_some_and(|days| days.get() <= MOST_PAY_DAYS),
        PaidWhen::AtBooking | PaidWhen::Deposit | PaidWhen::After => plan.pay_days.is_none(),
    };
    form.check("option.pay_days", fits);
    let is_asked = plan.paid == PaidWhen::Deposit;
    let fits = plan.deposit.map_or(!is_asked, |deposit| {
        is_asked && deposit.amount > Cents::ZERO
    });
    form.check("option.deposit", fits);
}

fn check_service(form: &mut Form, plan: &OptionPlan, repos: &dyn Repos) -> Result<(), DbFault> {
    let mut services = repos.services().all()?.into_iter();
    let service =
        services.find(|one| one.id == plan.service_id && one.kind == ServiceKind::Appointment);
    form.check("option.service_id", service.is_some());
    let is_held = service.is_none_or(|service| match plan.held_at {
        HeldAt::Studio | HeldAt::Client => service.delivery.is_in_person(),
        HeldAt::Online => service.delivery.is_online(),
    });
    form.check("option.held_at", is_held);
    Ok(())
}

fn check_products(form: &mut Form, plan: &OptionPlan, repos: &dyn Repos) -> Result<(), DbFault> {
    let products = repos.products().all()?;
    let is_visit = |id: &Id<Product>| {
        let found = products.iter().find(|one: &&ProductRow| one.id == *id);
        found.is_some_and(|one| one.terms.kind() == ProductKind::DropIn)
    };
    form.check("option.product_id", is_visit(&plan.product_id));
    let own = plan
        .staff
        .iter()
        .filter_map(|one| one.own_product_id.as_ref());
    let fits = own.clone().take(MOST_STAFF).all(is_visit);
    form.check("option.staff", fits);
    Ok(())
}

fn check_rooms(form: &mut Form, plan: &OptionPlan, repos: &dyn Repos) -> Result<(), DbFault> {
    let named: BTreeSet<_> = plan.room_ids.iter().collect();
    let rooms = repos.places().rooms()?;
    let known = rooms.iter().filter(|room| named.contains(&room.id)).count();
    let fits = plan.room_ids.len() <= MOST_ROOMS && known == plan.room_ids.len();
    // Nobody brings a room along.
    let fits = fits && (plan.held_at != HeldAt::Client || plan.room_ids.is_empty());
    form.check("option.room_ids", fits);
    Ok(())
}

fn check_staff(form: &mut Form, plan: &OptionPlan, repos: &dyn Repos) -> Result<(), DbFault> {
    let named: BTreeSet<_> = plan.staff.iter().map(|one| &one.person_id).collect();
    let count = plan.staff.len();
    form.check(
        "option.staff",
        (1..=MOST_STAFF).contains(&count) && named.len() == count,
    );
    for person in named.into_iter().take(MOST_STAFF) {
        let row = repos.directory().get(person)?;
        let is_here = row.is_some_and(|row| row.presence == Presence::Active);
        form.check("option.staff", is_here);
    }
    Ok(())
}

fn note(id: Id<AppointmentOption>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::AppointmentOptionChanged { option: id };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

fn example_plan() -> OptionPlan {
    let copy = OptionCopy {
        name: "60 minutes".to_owned(),
        summary: "One hour, just for you.".to_owned(),
    };
    OptionPlan {
        service_id: Id::example(1),
        product_id: Id::example(1),
        copy: BTreeMap::from([("en".to_owned(), copy)]),
        minutes: 60,
        people_max: 1,
        held_at: HeldAt::Studio,
        before_minutes: 0,
        after_minutes: 15,
        way: Way::AtOnce,
        paid: PaidWhen::AtBooking,
        pay_days: None,
        deposit: None,
        uses: NonZeroU16::MIN,
        position: 1,
        room_ids: Vec::new(),
        staff: vec![OptionStaff {
            person_id: Id::example(1),
            own_product_id: None,
        }],
    }
}

impl Command for CreateAppointmentOption {
    type Done = AppointmentOptionCreated;
    const FACTS: Facts = Facts {
        name: "create_appointment_option",
        path: "/api/v1/appointments/options/create",
        title: "Add a private session",
        description: "Adds one way to have a private service, such as 60 minutes alone at the studio: how it is booked and paid, in which rooms and with whom. Its people need bookable hours before anyone can take a time.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            option: example_plan(),
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<AppointmentOptionCreated, Stop> {
        let row = read(ask.new_id()?, &self.option, repos)?;
        repos.appointments().add_option(&row)?;
        note(row.id.clone(), repos, ask)?;
        Ok(AppointmentOptionCreated {
            appointment_option_id: row.id,
        })
    }
}

impl Command for ChangeAppointmentOption {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_appointment_option",
        path: "/api/v1/appointments/options/change",
        title: "Change a private session",
        description: "Replaces one way to have a private service. What is booked already keeps its time and what was paid.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            appointment_option_id: Id::example(1),
            option: example_plan(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        runs_offer()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let old = option(&self.appointment_option_id, repos)?;
        let was_away = old.held_at == HeldAt::Client;
        let row = read(old.id.clone(), &self.option, repos)?;
        check_unchanged(&plan(old), self.version)?;
        // A standing time has either a home or a studio.
        if was_away != (row.held_at == HeldAt::Client) {
            check_none(&row.id, repos)?;
        }
        repos.appointments().change_option(&row)?;
        keep_to_rooms(&row, repos)?;
        note(row.id, repos, ask)
    }
}

impl Command for ArchiveAppointmentOption {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "archive_appointment_option",
        path: "/api/v1/appointments/options/archive",
        title: "Stop offering a private session",
        description: "Nobody can book it any more. What is booked already takes place.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            appointment_option_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::OfferEdit, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        // Also one whose service is gone.
        let row = repos.appointments().option(&self.appointment_option_id)?;
        let id = row.ok_or(ProblemCode::NotFound)?.id;
        check_none(&id, repos)?;
        repos.appointments().archive_option(&id, ask.now)?;
        note(id, repos, ask)
    }
}
