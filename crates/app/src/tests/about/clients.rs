//! What clients do for themselves, for those they look after, and for a membership they pay for.

use std::num::{NonZeroU8, NonZeroU16};

use openmind_contract::appointments::{BookAppointment, ListFreeTimes, MoveAppointment};
use openmind_contract::bookings::{BookingMade, GetFeeTerms, ListMyPasses};
use openmind_contract::checkout::{CheckCheckout, GetCardForm, LeaveCheckout, StartCheckout};
use openmind_contract::forms::{
    CreateForm, FormCreated, FormSigned, GetMyForm, ListMyForms, PublishForm, SignForm,
};
use openmind_contract::homes::{AddMyPlace, ListMyPlaces, PlaceAdded, RemoveMyPlace};
use openmind_contract::memberships::{
    EndMyMembership, FreezeMyMembership, KeepMyMembership, ListMyMemberships, UnfreezeMyMembership,
};
use openmind_contract::photos::RemoveMyPhoto;
use openmind_contract::requests::{
    AcceptOffer, AppointmentRequested, ListMyRequests, RequestAppointment, WithdrawRequest,
};
use openmind_contract::sales::{ListMyOrders, SaleLine};
use openmind_contract::saved_cards::PayMyBill;
use openmind_contract::saved_cards::{RemoveMyCard, UseMyCard};
use openmind_contract::standing::ListMyStandingTimes;
use openmind_contract::telling::{GetMyReminders, SetMyReminders};
use openmind_core::id::{Booking, ClientForm, Person};
use openmind_core::membership::Agreement;
use openmind_core::money::Cents;
use openmind_core::product::{BillingInterval, FreezePolicy, MembershipTerms, UsesPerPeriod};

use super::super::booking::{Desk, EVE, FLO, GUS};
use super::super::office::{ANA, CY};
use super::super::private::Private;
use super::super::second_factor::read;
use super::super::*;
use super::{Case, EVERYONE, Scene, command, look_after, missing, query};

/// A month that Flo pays for Gus, and one that Eve has. Each has a card, a paid order and a bill.
const BOUGHT: &str = r#"
  INSERT INTO products
  VALUES ('prd_00000000030000000000000000', 'mer_00000000010000000000000000', 'membership',
    '{"en":{"name":"A month"}}',
    '{"type":"membership","every":{"months":1},"uses":"unlimited","commitment":null,"freeze":"never","sign_up_fee":0,"rollover":null}',
    'none', NULL, NULL, 1, 1, NULL);
  INSERT INTO memberships (membership_id, person_id, payer_id, product_id, merchant_id, studio_id,
    state, terms_json, anchor_day, started_on, next_bill_on, created_at, version)
  SELECT value ->> 0, value ->> 1, value ->> 2, 'prd_00000000030000000000000000',
    'mer_00000000010000000000000000', 'stu_00000000010000000000000000', 'active', '{}', 1,
    '2027-01-01', '2027-02-01', 0, 1
  FROM json_each('[
    ["mbr_00000000010000000000000000", "per_00000000050000000000000000", "per_00000000050000000000000000"],
    ["mbr_00000000020000000000000000", "per_00000000070000000000000000", "per_00000000060000000000000000"]]');
  INSERT INTO payment_methods (payment_method_id, person_id, merchant_id, provider_ref, kind, brand,
    last4, expires, is_default, state)
  VALUES ('pmt_00000000010000000000000000', 'per_00000000050000000000000000',
      'mer_00000000010000000000000000', 'pm_1', 'card', 'visa', '4242', '2030-01', 1, 'usable'),
    ('pmt_00000000020000000000000000', 'per_00000000070000000000000000',
      'mer_00000000010000000000000000', 'pm_2', 'card', 'visa', '4242', '2030-01', 1, 'usable');
  INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, channel, state, currency,
    subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents, created_at, paid_at, version)
  SELECT value ->> 0, key + 900, 'mer_00000000010000000000000000', 'stu_00000000010000000000000000',
    value ->> 1, value ->> 2, 'paid', 'USD', 100, 0, 0, 0, 100, 0, 1, 1
  FROM json_each('[
    ["ord_00000000010000000000000000", "per_00000000050000000000000000", "web"],
    ["ord_00000000020000000000000000", "per_00000000070000000000000000", "web"],
    ["ord_00000000030000000000000000", "per_00000000050000000000000000", "billing"],
    ["ord_00000000040000000000000000", "per_00000000050000000000000000", "desk"]]');"#;

/// Eve, or Gus, for whom she may book.
type Whose = Option<Id<Person>>;

fn everyone() -> [Whose; 3] {
    [None, Some(id(EVE)), Some(id(GUS))]
}

fn agreement() -> Agreement {
    Agreement {
        terms: MembershipTerms {
            every: BillingInterval::Months(NonZeroU8::MIN),
            uses: UsesPerPeriod::Unlimited,
            commitment: None,
            freeze: FreezePolicy::DaysInAYear(NonZeroU16::new(30).unwrap()),
            sign_up_fee: Cents::ZERO,
            rollover: None,
        },
        price: Cents::new(100).unwrap(),
    }
}

pub fn buys(desk: &Desk) {
    let terms = serde_json::to_string(&agreement()).unwrap();
    let studio = &desk.classes.office.studio;
    studio.script(BOUGHT);
    let agreed = studio.store.0.transact(|tx| {
        let set = "UPDATE memberships SET terms_json = ?";
        tx.run(set, &[terms.as_str().into()])
    });
    assert_eq!(agreed, Ok(2));
}

pub fn scene() -> Scene {
    let private = Private::open();
    look_after(&private.desk);
    buys(&private.desk);
    let form = form(&private.desk);
    let mut cases = lists();
    cases.extend(sessions(&private));
    cases.extend(requests(&private));
    cases.extend(places(&private));
    cases.extend(forms(&private, &form));
    cases.extend(memberships());
    cases.extend(money(&private));
    Scene {
        office: private.desk.classes.office,
        cases,
        who: EVERYONE,
    }
}

fn lists() -> Vec<Case> {
    let mut cases = Vec::new();
    for person_id in everyone() {
        cases.push(query(&ListMyPasses {
            person_id: person_id.clone(),
        }));
        cases.push(command(&RemoveMyPhoto {
            person_id: person_id.clone(),
        }));
        cases.push(query(&ListMyRequests {
            person_id: person_id.clone(),
        }));
        cases.push(query(&ListMyStandingTimes {
            person_id: person_id.clone(),
        }));
        cases.push(query(&ListMyOrders {
            person_id: person_id.clone(),
        }));
        cases.push(query(&ListMyMemberships {
            person_id: person_id.clone(),
        }));
        cases.push(query(&GetMyReminders {
            person_id: person_id.clone(),
        }));
        cases.push(command(&SetMyReminders {
            person_id: person_id.clone(),
            hours_before: Some(2.into()),
        }));
        cases.push(query(&GetFeeTerms {
            studio_id: id(1),
            person_id,
            booking_id: None,
        }));
    }
    cases
}

fn sessions(private: &Private) -> Vec<Case> {
    let mut cases = Vec::new();
    let of = |person, at| {
        let made: BookingMade = read(private.desk.act(CY, &private.for_client(person, at)));
        made.booking_id
    };
    let free = ListFreeTimes {
        appointment_option_id: private.option.clone(),
        from: "2027-01-12".into(),
        to: "2027-01-12".into(),
        person_id: None,
        ..ListFreeTimes::example()
    };
    let of_eve = of(EVE, "2027-01-15T14:00:00Z");
    for person_id in everyone() {
        let is_of_gus = person_id == Some(id(GUS));
        let terms = query(&GetFeeTerms {
            studio_id: id(1),
            person_id,
            booking_id: Some(of_eve.clone()),
        });
        // Not this child's, though Eve may see both.
        cases.push(if is_of_gus { missing(terms) } else { terms });
    }
    for person_id in everyone() {
        cases.push(query(&ListFreeTimes {
            person_id: person_id.clone(),
            ..free.clone()
        }));
        cases.push(command(&BookAppointment {
            person_id,
            ..private.asks("2027-01-12T14:00:00Z")
        }));
    }
    for (person, at) in [(EVE, "2027-01-13T14:00:00Z"), (GUS, "2027-01-13T16:00:00Z")] {
        let booking_id = of(person, at);
        cases.push(query(&ListFreeTimes {
            moving: Some(booking_id.clone()),
            ..free.clone()
        }));
        cases.push(command(&MoveAppointment {
            booking_id,
            starts_at: "2027-01-14T14:00:00Z".parse().unwrap(),
            instructor_id: None,
        }));
    }
    cases.push(missing(query(&ListFreeTimes {
        moving: Some(id(99)),
        ..free
    })));
    cases
}

fn requests(private: &Private) -> Vec<Case> {
    let mut cases = Vec::new();
    for person_id in everyone() {
        let asks = RequestAppointment {
            person_id,
            ..private.asks_for(&["2027-01-15T20:00:00Z"], "After work")
        };
        cases.push(command(&asks));
        if asks.person_id.is_none() {
            continue;
        }
        let made: AppointmentRequested = read(private.desk.act(EVE, &asks));
        cases.push(command(&AcceptOffer {
            request_id: made.request_id.clone(),
            version: 1,
            pass_id: None,
        }));
        cases.push(command(&WithdrawRequest {
            request_id: made.request_id,
        }));
    }
    cases
}

fn places(private: &Private) -> Vec<Case> {
    let mut cases = Vec::new();
    for person_id in everyone() {
        let add = AddMyPlace {
            person_id: person_id.clone(),
            ..AddMyPlace::example()
        };
        let added: PlaceAdded = read(private.desk.act(EVE, &add));
        cases.push(command(&add));
        cases.push(query(&ListMyPlaces { person_id }));
        cases.push(command(&RemoveMyPlace {
            client_place_id: added.client_place_id,
        }));
    }
    cases
}

pub fn form(desk: &Desk) -> Id<ClientForm> {
    let made: FormCreated = read(desk.act(ANA, &CreateForm::example()));
    let publish = PublishForm {
        form_id: made.form_id.clone(),
        content: CreateForm::example().content,
        version: 1,
        ..PublishForm::example()
    };
    let published = desk.act(ANA, &publish);
    assert!(published.is_ok(), "{published:?}");
    made.form_id
}

fn forms(private: &Private, form: &Id<ClientForm>) -> Vec<Case> {
    let mut cases = Vec::new();
    for person_id in everyone() {
        let sign = SignForm {
            person_id: person_id.clone(),
            form_id: form.clone(),
            edition: 1,
            ..SignForm::example()
        };
        let signed: FormSigned = read(private.desk.act(EVE, &sign));
        cases.push(command(&sign));
        cases.push(query(&ListMyForms { person_id }));
        cases.push(query(&GetMyForm {
            form_answer_id: signed.form_answer_id,
        }));
    }
    cases
}

fn memberships() -> Vec<Case> {
    let mut cases = Vec::new();
    for number in [1, 2] {
        cases.push(command(&FreezeMyMembership {
            membership_id: id(number),
            ..FreezeMyMembership::example()
        }));
        let membership_id = id(number);
        cases.push(command(&UnfreezeMyMembership { membership_id }));
        let membership_id = id(number);
        cases.push(command(&EndMyMembership { membership_id }));
        let membership_id = id(number);
        cases.push(command(&KeepMyMembership { membership_id }));
    }
    cases
}

/// Whoever may book for a child may not touch what the child bought, or the child's card.
fn money(private: &Private) -> Vec<Case> {
    let mut cases = Vec::new();
    let book = |person: u8, at: &str| -> Id<Booking> {
        let made: BookingMade = read(private.desk.act(CY, &private.for_client(person, at)));
        made.booking_id
    };
    let bookings = [
        book(EVE, "2027-01-10T14:00:00Z"),
        book(GUS, "2027-01-10T16:00:00Z"),
        book(FLO, "2027-01-11T14:00:00Z"),
    ];
    for number in [1, 2, 3, 4] {
        let order_id = id(number);
        cases.push(query(&GetCardForm { order_id }));
        let order_id = id(number);
        cases.push(command(&CheckCheckout { order_id }));
        let order_id = id(number);
        cases.push(command(&LeaveCheckout { order_id }));
        let order_id = id(number);
        cases.push(command(&PayMyBill { order_id }));
    }
    for number in [1, 2] {
        let card_id = id(number);
        cases.push(command(&UseMyCard { card_id }));
        let card_id = id(number);
        cases.push(command(&RemoveMyCard { card_id }));
    }
    let line = |person: Option<u8>| SaleLine {
        product_id: id(2),
        quantity: 1,
        for_person_id: person.map(id),
        amount: None,
    };
    for people in [
        vec![None],
        vec![Some(GUS)],
        vec![None, Some(GUS)],
        vec![Some(FLO), Some(GUS)],
    ] {
        cases.push(command(&StartCheckout {
            lines: people.into_iter().map(line).collect(),
            ..StartCheckout::example()
        }));
    }
    cases.push(command(&StartCheckout {
        lines: Vec::new(),
        ..StartCheckout::example()
    }));
    for booking_id in bookings {
        cases.push(command(&StartCheckout {
            lines: Vec::new(),
            booking_id: Some(booking_id),
            ..StartCheckout::example()
        }));
    }
    cases
}
