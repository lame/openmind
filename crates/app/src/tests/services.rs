//! What the company offers.

use openmind_contract::services::{
    ArchiveService, ChangeService, CreateService, ServiceCopy, ServiceCreated, Services,
};
use openmind_core::id::Service;

use super::office::{ANA, BO, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::services::ListServices;

fn copy(name: &str) -> ServiceCopy {
    ServiceCopy {
        name: name.to_owned().into(),
        summary: String::new().into(),
        description: "First line\r\n\r\nSecond line \n".into(),
    }
}

fn described(copies: &[(&str, &str)]) -> CreateService {
    let copies = copies.iter();
    CreateService {
        copy: copies
            .map(|(language, name)| ((*language).to_owned(), copy(name)))
            .collect(),
        ..CreateService::example()
    }
}

impl Office {
    fn offers(&self, name: &str) -> Id<Service> {
        let made: ServiceCreated = read(self.act(ANA, &described(&[("en", name)])));
        made.service_id
    }

    fn slugs(&self) -> Vec<String> {
        let services: Services = read(self.look::<ListServices>(BO));
        services.items.into_iter().map(|one| one.slug).collect()
    }
}

#[test]
fn a_service_is_described_in_the_companys_language_and_in_any_other() {
    let office = Office::open();
    let made = office.act(ANA, &described(&[("en", "Flow"), ("es-US", "Yoga")]));
    assert!(made.is_ok());
    let services: Services = read(office.look::<ListServices>(BO));
    let copy = &services.items[0].copy;
    assert_eq!(copy["es-US"].name, "Yoga".into());
    assert_eq!(copy["en"].description, "First line\n\nSecond line".into());
    for copies in [
        &[("es-US", "Yoga")][..],
        &[("en", "Flow"), ("Spanish", "Yoga")],
    ] {
        let refused = office.act(ANA, &described(copies));
        assert_eq!(wrong(refused), [("copy".to_owned(), FieldCode::WrongForm)]);
    }
}

#[test]
fn an_address_on_the_web_is_never_used_twice() {
    let office = Office::open();
    let first = office.offers("Morning flow");
    office.offers("Morning Flow!");
    assert_eq!(office.slugs(), ["morning-flow", "morning-flow-2"]);
    let archive = ArchiveService { service_id: first };
    assert!(office.act(ANA, &archive).is_ok());
    office.offers("Morning flow");
    assert_eq!(office.slugs(), ["morning-flow-2", "morning-flow-3"]);
}

#[test]
fn a_change_keeps_the_kind_and_the_address() {
    let office = Office::open();
    let service_id = office.offers("Flow");
    let change = ChangeService {
        service_id,
        minutes: 75.into(),
        ..ChangeService::example()
    };
    assert!(office.act(ANA, &change).is_ok());
    assert_eq!(office.slugs(), ["flow"]);
    let late = office.act(ANA, &change);
    assert_eq!(code(late), Some(ProblemCode::ChangedMeanwhile));
    let short = ChangeService {
        minutes: 4.into(),
        ..change
    };
    let refused = office.act(ANA, &short);
    assert_eq!(
        wrong(refused),
        [("minutes".to_owned(), FieldCode::WrongForm)]
    );
}

#[test]
fn the_offer_of_the_company_is_not_for_the_manager_of_one_studio() {
    let office = Office::open();
    let make = CreateService::example();
    assert!(office.give(ANA, BO, Role::Manager, Some(1)).is_ok());
    let refused = office.act(BO, &make);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert!(office.give(ANA, BO, Role::Manager, None).is_ok());
    assert!(office.act(BO, &make).is_ok());
}
