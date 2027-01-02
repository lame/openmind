//! The computer at the front desk: who comes in there with a PIN, and what that opens.

use openmind_contract::bookings::ListMyBookings;
use openmind_contract::desk_computers::{
    Desk as Shown, DeskComputers, EndDeskComputer, OpenDeskComputer, RegisterDeskComputer,
    RemoveDeskPin, SetDeskPin, StayAtDesk, UnlockDesk,
};
use openmind_contract::me::{SignOut, UpdateMe};
use openmind_contract::people::{AddContact, ContactAddress, ListPeople};
use openmind_contract::sign_in::{SecondProof, SecondStep, StartConfirm, Token};
use openmind_core::access::Permission;
use openmind_core::id::{Person, Studio as Place};
use openmind_core::totp;
use openmind_ports::ambient::Clock;
use openmind_ports::repos::people::PersonName;

use super::second_factor::{GOOD, read};
use super::sign_in::{Desk, cookie};
use super::*;
use crate::action::SessionChange;
use crate::desk_computers::{GetDesk, ListDeskComputers, told_apart};

const PIN: &str = "204918";
const MANAGER: &str = "mia@example.com";
const DESK: &str = "bea@example.com";

/// A studio where Mia manages and Bea works at the desk. Both have an app.
struct Front {
    desk: Desk,
    /// On their own phones.
    mia: String,
    bea: String,
    bea_id: Id<Person>,
    mia_app: Token,
    bea_app: Token,
}

fn here() -> Id<Place> {
    "stu_00000000110000000000000000".parse().unwrap()
}

fn hired(desk: &Desk, email: &str, role: &'static str) -> (String, Token) {
    let session = desk.sign_in(email);
    desk.set_password(&session, GOOD).unwrap();
    let (app, _) = desk.add_app(&session);
    let named = UpdateMe {
        given_name: email.split('@').next().unwrap().into(),
        family_name: "".into(),
    };
    desk.act(Some(&session), &named).unwrap();
    let person = desk.me(&session).unwrap().person_id;
    let grant: Id<openmind_core::id::RoleGrant> =
        desk.studio.ask(&Actor::Visitor).new_id().unwrap();
    let given = desk.studio.store.0.transact(|tx| {
        tx.run(
            "INSERT INTO role_grants (role_grant_id, person_id, role, studio_id, granted_at)
             VALUES (?, ?, ?, 'stu_00000000110000000000000000', 0)",
            &[grant.as_str().into(), person.as_str().into(), role.into()],
        )
    });
    given.unwrap();
    (session, app)
}

impl Front {
    fn open() -> Self {
        let desk = Desk::open();
        let (mia, mia_app) = hired(&desk, MANAGER, "manager");
        let (bea, bea_app) = hired(&desk, DESK, "front_desk");
        Self {
            mia,
            bea_id: desk.me(&bea).unwrap().person_id,
            bea,
            mia_app,
            bea_app,
            desk,
        }
    }

    /// Mia has made this browser a computer of the desk, and Bea has a PIN. Nobody is at it.
    fn ready() -> Self {
        let front = Self::open();
        front.set_pin(PIN).unwrap();
        let at_it = front.register();
        front.desk.act(Some(&at_it), &SignOut {}).unwrap();
        front
    }

    /// Signs in with both factors in the browser of this computer.
    fn sign_in_here(&self, email: &str, app: &Token) -> String {
        self.desk.pass(1);
        let step = self.desk.half_way(email);
        let code = totp::shown(&app.0, self.desk.clock.now()).unwrap();
        let proof = SecondProof::Authenticator { code: code.into() };
        cookie(self.desk.show(None, &step, proof))
    }

    fn register(&self) -> String {
        let mia = self.sign_in_here(MANAGER, &self.mia_app);
        let command = RegisterDeskComputer {
            studio_id: here(),
            ..RegisterDeskComputer::example()
        };
        let done = self.desk.act(Some(&mia), &command).unwrap();
        let SessionChange::StartDesk { turn, computer } = done.session else {
            panic!("no computer");
        };
        assert!(!done.body.contains(computer.reveal()));
        self.desk.computer.replace(Some(computer));
        turn.reveal().to_owned()
    }

    fn set_pin(&self, pin: &str) -> Outcome {
        let command = SetDeskPin { pin: pin.into() };
        self.desk.act(Some(&self.bea), &command)
    }

    fn who(&self, session: &str) -> Id<Person> {
        self.desk.me(session).unwrap().person_id
    }

    fn unlock(&self, pin: &str) -> Outcome {
        let person_id = self.bea_id.clone();
        let pin = pin.into();
        self.desk.act(None, &UnlockDesk { person_id, pin })
    }

    fn come_in(&self) -> String {
        cookie(self.unlock(PIN))
    }

    fn shown(&self) -> Shown {
        read(self.desk.read::<GetDesk>(None))
    }

    /// The second factor, at the computer where `session` stands.
    fn show_app(&self, session: &str) {
        self.show_app_of(session, &self.bea_app);
    }

    fn show_app_of(&self, session: &str, app: &Token) {
        self.desk.pass(1);
        let step: SecondStep = read(self.desk.act(Some(session), &StartConfirm {}));
        let code = totp::shown(&app.0, self.desk.clock.now()).unwrap();
        let proof = SecondProof::Authenticator { code: code.into() };
        self.desk.show(Some(session), &step, proof).unwrap();
    }

    fn computers(&self, session: &str) -> DeskComputers {
        let command = serde_json::to_string(&ListDeskComputers { studio_id: here() }).unwrap();
        let sent = Sent {
            input: Input::Json(&command),
            idempotency_key: None,
        };
        let store = &self.desk.studio.store;
        read(self.desk.with(Some(session), |ask| {
            answer::<ListDeskComputers>(store, ask, sent)
        }))
    }
}

fn is(outcome: Outcome, expected: ProblemCode) {
    assert_eq!(code(outcome), Some(expected));
}

#[test]
fn at_the_desk_a_name_and_a_pin_are_enough_for_its_work() {
    let front = Front::ready();
    let shown = front.shown().computer.unwrap();
    let names: Vec<_> = shown
        .people
        .iter()
        .map(|one| one.person_id.clone())
        .collect();
    assert_eq!(names, std::slice::from_ref(&front.bea_id), "Mia has no PIN");

    let session = front.come_in();
    let me = front.desk.me(&session).unwrap();
    let at = me.desk.unwrap();
    assert!(!at.full && !me.needs_second_factor && !me.strong);
    assert_eq!(at.studio_id, here());
    let can = |permission| {
        me.permissions
            .iter()
            .any(|one| one.permission == permission)
    };
    assert!(can(Permission::BookingsEdit) && !can(Permission::MoneyRefund));
    assert!(front.desk.read::<ListPeople>(Some(&session)).is_ok());
}

#[test]
fn a_pin_opens_nothing_of_the_person_and_no_other_part_of_the_studio() {
    let front = Front::ready();
    let session = front.come_in();
    let desk = &front.desk;
    let asks = ProblemCode::NeedsStrongSignIn;
    is(desk.read::<ListMyBookings>(Some(&session)), asks);
    is(desk.act(Some(&session), &UpdateMe::example()), asks);
    is(desk.act(Some(&session), &RemoveDeskPin {}), asks);
    let pin = SetDeskPin::example();
    is(desk.act(Some(&session), &pin), asks);
    // With the second factor the rest is open for ten minutes, and then only the desk again.
    front.show_app(&session);
    assert!(desk.me(&session).unwrap().desk.unwrap().full);
    assert!(desk.read::<ListMyBookings>(Some(&session)).is_ok());
    desk.pass(9);
    desk.act(Some(&session), &StayAtDesk {}).unwrap();
    assert!(desk.read::<ListMyBookings>(Some(&session)).is_ok());
    desk.pass(1);
    is(desk.read::<ListMyBookings>(Some(&session)), asks);
    assert!(desk.read::<ListPeople>(Some(&session)).is_ok());
}

#[test]
fn a_clients_email_changes_at_the_desk_only_with_a_second_factor() {
    let front = Front::ready();
    let client = front.desk.sign_in("cleo@example.com");
    let person_id = front.who(&client);
    let add = |address| AddContact {
        person_id: person_id.clone(),
        address,
    };
    let email = add(ContactAddress::Email {
        email: "other@example.com".into(),
    });
    let phone = add(ContactAddress::Phone {
        phone: "+13055550100".into(),
    });
    let session = front.come_in();
    let asks = ProblemCode::NeedsStrongSignIn;
    is(front.desk.act(Some(&session), &email), asks);
    assert!(front.desk.act(Some(&session), &phone).is_ok());
    front.show_app(&session);
    assert!(front.desk.act(Some(&session), &email).is_ok());
}

#[test]
fn whoever_comes_in_takes_the_place_of_the_one_before() {
    let front = Front::ready();
    let first = front.come_in();
    let second = front.come_in();
    assert!(front.desk.me(&first).is_err());
    assert!(front.desk.me(&second).is_ok());
    front.desk.act(Some(&second), &SignOut {}).unwrap();
    assert!(front.desk.me(&second).is_err());
    assert!(front.shown().computer.is_some(), "it stays ready");
}

#[test]
fn it_locks_itself_without_a_touch_and_at_the_end_of_a_day() {
    let front = Front::ready();
    let session = front.come_in();
    front.desk.pass(14);
    // A screen that reads by itself is no touch.
    assert!(front.desk.me(&session).is_ok());
    front.desk.pass(1);
    assert!(front.desk.me(&session).is_err());

    let session = front.come_in();
    for _ in 0..71 {
        front.desk.pass(10);
        front.desk.act(Some(&session), &StayAtDesk {}).unwrap();
    }
    assert!(front.desk.me(&session).is_ok());
    front.desk.pass(10);
    assert!(front.desk.me(&session).is_err(), "after twelve hours");
}

#[test]
fn a_full_sign_in_at_the_desk_locks_too_and_opens_all() {
    let front = Front::ready();
    let session = front.sign_in_here(DESK, &front.bea_app);
    let at = front.desk.me(&session).unwrap().desk.unwrap();
    assert!(at.full && at.full_until.is_none());
    assert!(front.desk.read::<ListMyBookings>(Some(&session)).is_ok());
    front.desk.pass(15);
    assert!(front.desk.me(&session).is_err());
}

#[test]
fn nobody_goes_on_guessing() {
    let front = Front::ready();
    for _ in 0..5 {
        is(front.unlock("918204"), ProblemCode::WrongCode);
    }
    is(front.unlock(PIN), ProblemCode::TooManyRequests);
    front.desk.pass(5);
    is(front.unlock("918204"), ProblemCode::WrongCode);
    front.desk.pass(5);
    is(front.unlock(PIN), ProblemCode::TooManyRequests);
    front.desk.pass(5);
    front.come_in();
    // A right one forgets the wrong ones before it.
    is(front.unlock("918204"), ProblemCode::WrongCode);
    front.come_in();
}

#[test]
fn after_twenty_wrong_ones_the_computer_takes_none_until_someone_opens_it() {
    let front = Front::ready();
    let guess = |number: u8| {
        let person_id = id(number);
        let pin = "918204".into();
        front.desk.act(None, &UnlockDesk { person_id, pin })
    };
    for number in 30..50 {
        is(guess(number), ProblemCode::WrongCode);
    }
    is(front.unlock(PIN), ProblemCode::NotAllowed);
    assert!(front.shown().computer.unwrap().shut);

    let found = front.computers(&front.mia).items.remove(0);
    assert!(found.shut);
    let open = OpenDeskComputer {
        studio_id: here(),
        desk_computer_id: found.desk_computer_id,
    };
    front.show_app_of(&front.mia, &front.mia_app);
    front.desk.act(Some(&front.mia), &open).unwrap();
    front.come_in();
}

#[test]
fn elsewhere_the_pin_is_of_no_use() {
    let front = Front::ready();
    let computer = front.desk.computer.take();
    is(front.unlock(PIN), ProblemCode::NotFound);
    assert_eq!(front.shown().computer, None);
    let made_up = Secret::new("made-up".to_owned());
    front.desk.computer.replace(Some(made_up));
    is(front.unlock(PIN), ProblemCode::NotFound);
    front.desk.computer.replace(computer);
    front.come_in();
}

#[test]
fn a_computer_that_is_gone_is_out_at_once_from_anywhere() {
    let front = Front::ready();
    let session = front.come_in();
    let found = front.computers(&front.mia).items.remove(0);
    assert_eq!(found.at_it.as_deref(), Some("bea"), "her first name");
    let end = EndDeskComputer {
        studio_id: here(),
        desk_computer_id: found.desk_computer_id,
    };
    front.desk.pass(1);
    front.desk.act(Some(&front.mia), &end).unwrap();
    assert!(front.desk.me(&session).is_err());
    is(front.unlock(PIN), ProblemCode::NotFound);
    assert_eq!(front.computers(&front.mia).items.len(), 0);
}

#[test]
fn a_computer_ends_when_nobody_uses_it_or_after_400_days() {
    const DAY: i64 = 24 * 60;
    let front = Front::ready();
    front.desk.pass(89 * DAY);
    front.come_in();
    front.desk.pass(90 * DAY);
    is(front.unlock(PIN), ProblemCode::NotFound);

    let front = Front::ready();
    for _ in 0..4 {
        front.desk.pass(80 * DAY);
        front.come_in();
    }
    front.desk.pass(81 * DAY);
    is(front.unlock(PIN), ProblemCode::NotFound);
}

#[test]
fn whoever_lost_the_role_or_is_kept_out_stands_at_no_desk() {
    let revoke = "UPDATE role_grants SET revoked_at = 1 WHERE role = 'front_desk'";
    let move_away = "UPDATE role_grants SET studio_id = 'stu_00000000120000000000000000'
                     WHERE role = 'front_desk'";
    let archive = "UPDATE people SET state = 'archived'
                   WHERE person_id IN (SELECT person_id FROM desk_pins)";
    let no_factor = "DELETE FROM authenticators";
    for change in [revoke, move_away, archive, no_factor] {
        let front = Front::ready();
        let session = front.come_in();
        let person_id = front.bea_id.clone();
        front.desk.studio.script(change);
        // Not even as a client, who would see what is theirs.
        assert!(front.desk.me(&session).is_err(), "{change}");
        assert!(
            front.shown().computer.unwrap().people.is_empty(),
            "{change}"
        );
        let pin = PIN.into();
        let again = front.desk.act(None, &UnlockDesk { person_id, pin });
        is(again, ProblemCode::WrongCode);
    }
    let front = Front::ready();
    let session = front.come_in();
    let person_id = front.bea_id.clone();
    front.show_app_of(&front.mia, &front.mia_app);
    // Only who gives roles keeps a colleague out.
    front.desk.studio.script(
        "INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
         SELECT 'rol_000000000z0000000000000000', person_id, 'owner', 0 FROM role_grants
         WHERE role = 'manager'",
    );
    let out = super::accounts::block(person_id);
    front.desk.act(Some(&front.mia), &out).unwrap();
    assert!(front.desk.me(&session).is_err());
    is(front.unlock_as(out.person_id), ProblemCode::WrongCode);
}

impl Front {
    fn unlock_as(&self, person_id: Id<Person>) -> Outcome {
        let pin = PIN.into();
        self.desk.act(None, &UnlockDesk { person_id, pin })
    }
}

#[test]
fn a_manager_at_the_desk_does_no_more_with_a_pin_than_the_front_desk() {
    let front = Front::ready();
    let pin = SetDeskPin { pin: PIN.into() };
    front.show_app_of(&front.mia, &front.mia_app);
    front.desk.act(Some(&front.mia), &pin).unwrap();
    let session = cookie(front.unlock_as(front.who(&front.mia)));
    let me = front.desk.me(&session).unwrap();
    let can = |permission| {
        me.permissions
            .iter()
            .any(|one| one.permission == permission)
    };
    assert!(can(Permission::BookingsEdit) && !can(Permission::MoneyRefund));
    // So nobody makes another computer, or ends this one, with a PIN alone.
    let register = RegisterDeskComputer {
        studio_id: here(),
        ..RegisterDeskComputer::example()
    };
    let asks = ProblemCode::NeedsStrongSignIn;
    is(front.desk.act(Some(&session), &register), asks);
}

#[test]
fn a_client_gets_no_pin_and_nobody_an_easy_one() {
    let front = Front::open();
    let client = front.desk.sign_in("cleo@example.com");
    let set = |who: &str, pin: &str| {
        let command = SetDeskPin { pin: pin.into() };
        front.desk.act(Some(who), &command)
    };
    is(set(&client, PIN), ProblemCode::NotAllowed);
    for wrong in ["123456", "777777", "12345", "abcdef"] {
        is(set(&front.bea, wrong), ProblemCode::WrongFields);
    }
    set(&front.bea, PIN).unwrap();
    let kept: Result<Vec<String>, DbFault> = front.desk.studio.store.0.look(|tx| {
        let sql = "SELECT pin_hash AS it FROM desk_pins
                   UNION ALL SELECT answer_json FROM command_receipts
                   UNION ALL SELECT event_json FROM events";
        tx.rows(sql, &[], |row| row.text("it"))
    });
    let kept = kept.unwrap().concat();
    assert!(kept.contains("argon2id") && !kept.contains(PIN));
    front.desk.deliver();
    let mails = front.desk.mail.sent.borrow();
    let told = "You have a new PIN for the front desk at Harbour Yoga";
    assert!(mails.iter().any(|mail| mail.subject == told));
}

#[test]
fn a_pin_that_is_changed_or_gone_ends_what_began_with_it() {
    let front = Front::ready();
    let someone = front.come_in();
    front.set_pin("204917").unwrap();
    assert!(front.desk.me(&someone).is_err());
    let someone = cookie(front.unlock("204917"));
    front.desk.act(Some(&front.bea), &RemoveDeskPin {}).unwrap();
    assert!(front.desk.me(&someone).is_err());
    is(front.unlock("204917"), ProblemCode::WrongCode);
}

#[test]
fn whoever_changes_the_pin_at_the_desk_stays_there() {
    let front = Front::ready();
    let session = front.come_in();
    front.show_app(&session);
    let pin = "204917".into();
    front.desk.act(Some(&session), &SetDeskPin { pin }).unwrap();
    assert_eq!(front.who(&session), front.bea_id);
}

#[test]
fn guessing_at_codes_with_a_pin_keeps_nobody_out_elsewhere() {
    let front = Front::ready();
    let session = front.come_in();
    for _ in 0..3 {
        let step: SecondStep = read(front.desk.act(Some(&session), &StartConfirm {}));
        let proof = SecondProof::Authenticator {
            code: "000000".into(),
        };
        is(
            front.desk.show(Some(&session), &step, proof),
            ProblemCode::WrongCode,
        );
    }
    is(
        front.desk.act(Some(&session), &StartConfirm {}),
        ProblemCode::TooManyRequests,
    );
    front.desk.act(Some(&front.bea), &StartConfirm {}).unwrap();
}

#[test]
fn a_second_step_begun_by_one_strengthens_no_other() {
    let front = Front::ready();
    let first = front.come_in();
    front.desk.pass(1);
    let step: SecondStep = read(front.desk.act(Some(&first), &StartConfirm {}));
    let second = front.come_in();
    let code = totp::shown(&front.bea_app.0, front.desk.clock.now()).unwrap();
    let proof = SecondProof::Authenticator { code: code.into() };
    is(
        front.desk.show(Some(&second), &step, proof),
        ProblemCode::CodeOver,
    );
    assert!(!front.desk.me(&second).unwrap().desk.unwrap().full);
}

#[test]
fn names_at_the_desk_can_be_told_apart() {
    let name = |given: &str, family: &str| {
        let name = PersonName {
            given: given.to_owned(),
            family: family.to_owned(),
        };
        (Id::example(1), name)
    };
    let all = [
        name("Ana", "Diaz"),
        name("Ana", "Dolan"),
        name("Bo", "Lee"),
        name("Cy", "Ames"),
        name("Cy", "Bell"),
        name("", "Ford"),
    ];
    let shown: Vec<_> = all.iter().map(|(_, one)| told_apart(one, &all)).collect();
    let wanted = ["Ana Diaz", "Ana Dolan", "Bo", "Cy A.", "Cy B.", "Ford"];
    assert_eq!(shown, wanted);
}

#[test]
fn a_phone_is_no_computer_of_the_desk() {
    let front = Front::open();
    let register = RegisterDeskComputer {
        studio_id: here(),
        ..RegisterDeskComputer::example()
    };
    front.show_app_of(&front.mia, &front.mia_app);
    let done = front.desk.act(Some(&front.mia), &register);
    is(done, ProblemCode::NotFound);
}
