//! Pay: what was agreed, what follows from the work, releasing it, and what the books say.

mod restored;

use jiff::civil::Date;
use openmind_contract::pay::{
    AddPayExtra, AgreePay, AgreedPay, EndPayTerms, GetMyPay, GetPayStatement, HoldPay, ListPay,
    ListPayTerms, MarkPayPaid, MyPay, PayDetail, PayExtraAdded, PayPaid, PaySum, PayToRelease,
    PeriodPay, ReleasePay, RemovePayExtra, StudioPayTerms,
};
use openmind_core::id::{Person, Studio as StudioKind};
use openmind_core::money::Cents;
use openmind_core::pay::{PaidHow, PayBasis, PayGap, PayState, PayTerms, WhoCounts};
use openmind_core::split::Bps;

use super::office::{ANA, BO, CY, Office, wrong};
use super::products::{cents, shop};
use super::second_factor::read;
use super::*;

const HERE: u8 = 1;
/// The week before the one of the test, which is a pay period.
const MONDAY: Date = Date::constant(2026, 12, 28);
const TUESDAY: Date = Date::constant(2026, 12, 29);
const SUNDAY: Date = Date::constant(2027, 1, 3);

pub(super) fn flat(base: i64) -> PayTerms {
    PayTerms::PerSession {
        base: cents(base),
        bonus: None,
        who: WhoCounts::Came,
    }
}

fn each(amount: i64, who: WhoCounts) -> PayTerms {
    PayTerms::PerPerson {
        each: cents(amount),
        least: Cents::ZERO,
        most: None,
        who,
    }
}

/// With Bo from Monday on.
pub(super) fn agreed(terms: PayTerms) -> AgreePay {
    AgreePay {
        person_id: id(BO),
        terms,
        from: MONDAY,
        ..AgreePay::example()
    }
}

impl Office {
    /// Bo gives classes and Cy keeps the books. The studio pays every week.
    pub(super) fn pays() -> Self {
        let office = shop();
        assert!(office.give(ANA, BO, Role::Instructor, Some(HERE)).is_ok());
        assert!(office.give(ANA, CY, Role::Bookkeeper, Some(HERE)).is_ok());
        office.studio.script(
            r#"INSERT INTO pay_periods VALUES ('stu_00000000010000000000000000', '2026-12-28', 1);
               UPDATE services SET copy_json = '{"en":{"name":"Flow"}}';
               INSERT INTO products VALUES ('prd_00000000010000000000000000',
                 'mer_00000000010000000000000000', 'pack', '{}', '{}', 'none', NULL, NULL, 1, 1, NULL);"#,
        );
        office
    }

    /// A class of Bo, with one booking in each of these states. Its number is its id.
    pub(super) fn gave(&self, number: u8, day: &str, bookings: &[&str]) {
        self.studio.script(format!(
            "INSERT INTO sessions (session_id, studio_id, service_id, starts_at, ends_at, local_on,
               local_time, capacity, state, place, version)
             VALUES ('ses_00000000{number:02}0000000000000000', 'stu_00000000010000000000000000',
               'svc_00000000010000000000000000', unixepoch('{day} 15:00') * 1000,
               unixepoch('{day} 16:00') * 1000, '{day}', '10:00', 10, 'open', 'studio', 1);
             INSERT INTO session_staff (session_id, person_id, duty)
             VALUES ('ses_00000000{number:02}0000000000000000', 'per_00000000020000000000000000', 'lead');"
        ).leak());
        for (nth, state) in bookings.iter().enumerate() {
            self.studio.script(format!(
                "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
                 VALUES ('per_00000005{number:02}0000000000000{nth:03}', 'Client', '', 'active', 0, 0);
                 INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode, state,
                   source, created_at, version)
                 VALUES ('bok_00000000{number:02}0000000000000{nth:03}',
                   'ses_00000000{number:02}0000000000000000',
                   'per_00000005{number:02}0000000000000{nth:03}', 'in_person', '{state}', 'staff', 0, 1);"
            ).leak());
        }
    }

    /// The booking was paid for with one of the visits of a pass.
    fn used(&self, class: u8, nth: u8, value: i64, granted: &str) {
        self.studio.script(
            format!(
            "INSERT INTO entitlements (entitlement_id, person_id, product_id, merchant_id, source,
               uses_granted, value_cents, state, created_at)
             VALUES ('pas_00000000{class:02}0000000000000{nth:03}',
               'per_00000005{class:02}0000000000000{nth:03}', 'prd_00000000010000000000000000',
               'mer_00000000010000000000000000', 'courtesy', {granted}, {value}, 'active', 0);
             INSERT INTO entitlement_uses (use_id, entitlement_id, booking_id, uses, reason,
               value_cents, at)
             VALUES ('use_00000000{class:02}0000000000000{nth:03}',
               'pas_00000000{class:02}0000000000000{nth:03}',
               'bok_00000000{class:02}0000000000000{nth:03}', 1, 'booking', {value}, 0);"
        )
            .leak(),
        );
    }

    /// Bo wrote two hours down on a day.
    fn wrote(&self, day: &str, monday: &str, state: &str) {
        self.studio.script(format!(
            "INSERT INTO time_weeks (studio_id, person_id, monday, state, version)
             VALUES ('stu_00000000010000000000000000', 'per_00000000020000000000000000', '{monday}',
               '{state}', 1);
             INSERT INTO time_lines (time_line_id, studio_id, person_id, day, minutes, note,
               written_by, written_at)
             VALUES ('tim_' || replace('{day}', '-', '') || '000000000000000000',
               'stu_00000000010000000000000000', 'per_00000000020000000000000000', '{day}', 120, 'Mats',
               'per_00000000020000000000000000', 0);"
        ).leak());
    }

    fn week(&self, by: u8, day: &str) -> Outcome {
        let studio = id::<StudioKind>(HERE);
        self.asked::<ListPay>(by, &format!("studio_id={studio}{day}"))
    }

    fn owed(&self) -> PeriodPay {
        read(self.week(ANA, ""))
    }

    /// What Bo is owed for the week of a day.
    fn bos(&self, day: Date) -> PayDetail {
        let (studio, person) = (id::<StudioKind>(HERE), id::<Person>(BO));
        let address = format!("studio_id={studio}&person_id={person}&day={day}");
        read(self.asked::<GetPayStatement>(ANA, &address))
    }

    fn releases(&self, by: u8, day: Date, total: i64) -> Outcome {
        let release = ReleasePay {
            studio_id: id(HERE),
            day,
            people: vec![PayToRelease {
                person_id: id(BO),
                total: cents(total),
                to_pay: self.bos(day).sum.to_pay,
            }],
        };
        self.act(by, &release)
    }

    fn marks(&self, sum: &PaySum, paid: Option<(Date, PaidHow)>) -> Outcome {
        let mark = MarkPayPaid {
            studio_id: id(HERE),
            statement_ids: sum.statement_id.iter().cloned().collect(),
            paid: paid.map(|(on, how)| PayPaid { on, how }),
        };
        self.act(CY, &mark)
    }

    fn adds_extra(&self, day: Date, amount: i64) -> Outcome {
        let extra = AddPayExtra {
            person_id: id(BO),
            day,
            amount: cents(amount),
            ..AddPayExtra::example()
        };
        self.act(CY, &extra)
    }

    /// What pay cost, what is still owed, and what left the bank and the drawer.
    fn pay_in_books(&self) -> [i64; 4] {
        let accounts = [
            "instructor_cost",
            "instructor_payable",
            "bank",
            "cash_on_hand",
        ];
        accounts.map(|account| self.studio.holds(account))
    }

    fn a_week_later(&mut self) {
        let week = jiff::SignedDuration::from_hours(24 * 7);
        self.now = self.now.checked_add(week).unwrap();
    }
}

#[track_caller]
fn done(outcome: Outcome) {
    assert_eq!(code(outcome), None);
}

#[track_caller]
fn refused(outcome: Outcome, because: ProblemCode) {
    assert_eq!(code(outcome), Some(because));
}

/// The amounts of the lines.
fn amounts(shown: &PayDetail) -> Vec<i64> {
    shown.lines.iter().map(|line| line.amount.get()).collect()
}

#[test]
fn a_statement_says_what_each_class_and_hour_is_worth() {
    let office = Office::pays();
    office.gave(
        1,
        "2026-12-29",
        &["attended", "booked", "no_show", "late_cancelled"],
    );
    office.gave(2, "2026-12-30", &["cancelled"]);
    office.wrote("2026-12-31", "2026-12-28", "approved");
    for terms in [
        each(700, WhoCounts::Came),
        PayTerms::Hourly { rate: cents(2_250) },
    ] {
        done(office.act(ANA, &agreed(terms)));
    }
    let shown = office.bos(TUESDAY);
    assert_eq!((shown.from, shown.until), (MONDAY, SUNDAY));
    assert_eq!(shown.currency, "USD");
    let mut lines: Vec<_> = shown
        .lines
        .iter()
        .map(|line| (line.label.as_str(), line.day, line.amount.get()))
        .collect();
    lines.sort();
    // An empty class is a line too, so nobody wonders where it is.
    let wednesday = Date::constant(2026, 12, 30);
    assert_eq!(
        lines,
        [
            ("", MONDAY, 4_500),
            ("Flow", TUESDAY, 1_400),
            ("Flow", wednesday, 0)
        ]
    );
    assert_eq!(shown.sum.state, PayState::Ready);
    assert_eq!(shown.sum.person, "Bo Eng");
    let had_a_place = agreed(each(700, WhoCounts::HadAPlace));
    done(office.act(ANA, &had_a_place));
    assert_eq!(office.bos(TUESDAY).sum.total.get(), 4_500 + 2_800);
}

#[test]
fn a_share_is_one_of_what_the_visits_were_worth() {
    let office = Office::pays();
    office.gave(1, "2026-12-29", &["attended", "attended", "no_show"]);
    office.used(1, 0, 2_000, "1");
    office.used(1, 1, 0, "NULL");
    office.used(1, 2, 1_500, "1");
    office.studio.is_spoiled.set(true);
    let share = PayTerms::Share {
        share: Bps::new(5_000).unwrap(),
        fees: Bps::default(),
        costs: cents(500),
        member_visit: cents(1_000),
        least: Cents::ZERO,
    };
    done(office.act(ANA, &agreed(share)));
    let shown = office.bos(TUESDAY);
    assert_eq!(amounts(&shown), [2_000]);
    let PayBasis::Session { income, people, .. } = &shown.lines[0].basis else {
        panic!("{:?}", shown.lines);
    };
    let income = income.unwrap();
    assert_eq!((income.brought_in.get(), income.member_visits), (3_500, 1));
    assert_eq!(*people, 2);
}

#[test]
fn a_visit_split_off_a_membership_is_still_a_members_visit() {
    let office = Office::pays();
    office.gave(
        1,
        "2026-12-29",
        &["attended", "attended", "attended", "attended"],
    );
    for nth in 0..4 {
        office.used(1, nth, 1_000, "1");
    }
    office.studio.script(
        r#"INSERT INTO products VALUES
          ('prd_00000000020000000000000000', 'mer_00000000010000000000000000', 'membership', '{}',
           '{"type":"membership","every":{"type":"months","count":1},"uses":{"type":"unlimited"},"commitment":null,"freeze":{"type":"never"},"sign_up_fee":0,"rollover":null}',
           'none', NULL, NULL, 1, 1, NULL),
          ('prd_00000000030000000000000000', 'mer_00000000010000000000000000', 'membership', '{}',
           '{"type":"membership","every":{"type":"months","count":1},"uses":{"type":"count","count":4},"commitment":null,"freeze":{"type":"never"},"sign_up_fee":0,"rollover":null}',
           'none', NULL, NULL, 1, 1, NULL);
         UPDATE entitlements SET source = 'import',
           source_id = 'split/unlimited/' || (SELECT booking_id FROM entitlement_uses
             WHERE entitlement_id = entitlements.entitlement_id),
           uses_granted = 1, product_id = 'prd_00000000020000000000000000'
         WHERE entitlement_id = 'pas_00000000010000000000000000';
         UPDATE entitlements SET source = 'import',
           source_id = 'split/' || (SELECT booking_id FROM entitlement_uses
             WHERE entitlement_id = entitlements.entitlement_id),
           uses_granted = 1, product_id = 'prd_00000000020000000000000000'
         WHERE entitlement_id = 'pas_00000000010000000000000001';
         UPDATE entitlements SET product_id = 'prd_00000000030000000000000000'
         WHERE entitlement_id = 'pas_00000000010000000000000001';
         UPDATE entitlements SET source = 'import',
           source_id = 'split/' || (SELECT booking_id FROM entitlement_uses
             WHERE entitlement_id = entitlements.entitlement_id),
           uses_granted = 1
         WHERE entitlement_id = 'pas_00000000010000000000000002';
         UPDATE entitlements SET source = 'membership',
           source_id = 'mem_00000000010000000000000000/1', uses_granted = 1
         WHERE entitlement_id = 'pas_00000000010000000000000003';"#,
    );
    office.studio.is_spoiled.set(true);
    let share = PayTerms::Share {
        share: Bps::new(5_000).unwrap(),
        fees: Bps::default(),
        costs: Cents::ZERO,
        member_visit: Cents::ZERO,
        least: Cents::ZERO,
    };
    done(office.act(ANA, &agreed(share)));
    let shown = office.bos(TUESDAY);
    let PayBasis::Session { income, people, .. } = &shown.lines[0].basis else {
        panic!("{:?}", shown.lines);
    };
    let income = income.unwrap();
    assert_eq!((income.member_visits, *people), (3, 4));
}

/// What is paid after a deposit gives no pass, and is still what the session brought in.
#[test]
fn the_rest_after_a_deposit_counts_once_it_is_paid() {
    let office = Office::pays();
    office.gave(1, "2026-12-29", &["attended"]);
    office.used(1, 0, 3_000, "1");
    office.studio.is_spoiled.set(true);
    office.studio.script(
        "INSERT INTO orders (order_id, number, merchant_id, studio_id, channel, state, currency,
           subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents, created_at, version)
         VALUES ('ord_00000000090000000000000000', 900, 'mer_00000000010000000000000000',
           'stu_00000000010000000000000000', 'desk', 'open', 'USD', 6000, 0, 400, 0, 6400, 0, 1);
         INSERT INTO order_lines (order_line_id, order_id, product_id, quantity, unit_cents,
           discount_cents, tax_cents, total_cents, fulfil_json)
         VALUES ('lin_00000000090000000000000000', 'ord_00000000090000000000000000',
           'prd_00000000010000000000000000', 1, 6000, 0, 400, 6400, '{}');
         INSERT INTO booking_orders
         VALUES ('bok_00000000010000000000000000', 'ord_00000000090000000000000000', 'rest');",
    );
    let half = PayTerms::Share {
        share: Bps::new(5_000).unwrap(),
        fees: Bps::default(),
        costs: Cents::ZERO,
        member_visit: Cents::ZERO,
        least: Cents::ZERO,
    };
    done(office.act(ANA, &agreed(half)));
    assert_eq!(amounts(&office.bos(TUESDAY)), [1_500]);
    let turns = |state: &str| {
        let paid = format!("UPDATE orders SET state = '{state}', paid_at = 1 WHERE number = 900");
        office.studio.script(paid.leak());
        amounts(&office.bos(TUESDAY))
    };
    assert_eq!(turns("paid"), [4_500]);
    assert_eq!(turns("void"), [1_500]);
}

#[test]
fn a_private_session_called_off_too_late_is_paid_only_where_that_was_agreed() {
    let office = Office::pays();
    office.gave(1, "2026-12-29", &["late_cancelled"]);
    office.gave(2, "2026-12-30", &["cancelled"]);
    office.gave(3, "2026-12-31", &["late_cancelled"]);
    office.studio.script(
        "INSERT INTO appointment_options
         SELECT 'opt_00000000010000000000000000', 'svc_00000000020000000000000000', product_id, '{}', 60,
           1, 'studio', 0, 0, 'at_once', 'at_booking', NULL, 'never', 1, 1, NULL FROM products;
         UPDATE sessions SET state = 'cancelled';
         UPDATE sessions SET appointment_option_id = 'opt_00000000010000000000000000'
         WHERE local_on < '2026-12-31';",
    );
    done(office.act(ANA, &agreed(flat(5_000))));
    assert_eq!(office.owed().items, []);
    let also_then = PayTerms::PerSession {
        base: cents(5_000),
        bonus: None,
        who: WhoCounts::HadAPlace,
    };
    done(office.act(ANA, &agreed(also_then)));
    // The studio called the third one off itself.
    assert_eq!(amounts(&office.bos(TUESDAY)), [5_000]);
}

#[test]
fn a_salary_needs_no_classes_and_no_hours() {
    let office = Office::pays();
    office.gave(1, "2026-12-29", &["attended"]);
    office.wrote("2026-12-31", "2026-12-28", "open");
    let salary = PayTerms::Salary {
        yearly: cents(5_200_000),
    };
    done(office.act(ANA, &agreed(salary)));
    let owed = office.owed();
    assert_eq!(owed.items.len(), 1);
    assert_eq!(owed.items[0].total.get(), 100_000);
    assert_eq!(owed.items[0].state, PayState::Ready);
}

#[test]
fn what_is_missing_is_said_and_nothing_is_released_before() {
    let office = Office::pays();
    office.gave(1, "2026-12-29", &["attended"]);
    office.wrote("2026-12-31", "2026-12-28", "sent");
    let gaps = |office: &Office| office.owed().items[0].gaps.clone();
    assert!(matches!(
        gaps(&office)[..],
        [
            PayGap::NoTermsForSession { .. },
            PayGap::NoTermsForHours { .. }
        ]
    ));
    refused(
        office.releases(ANA, TUESDAY, 0),
        ProblemCode::ChangedMeanwhile,
    );
    for terms in [flat(5_000), PayTerms::Hourly { rate: cents(2_000) }] {
        done(office.act(ANA, &agreed(terms)));
    }
    assert_eq!(gaps(&office), [PayGap::HoursNotApproved { monday: MONDAY }]);
    refused(
        office.releases(ANA, TUESDAY, 5_000),
        ProblemCode::WrongMoment,
    );
    // The week of today is not over.
    office.gave(2, "2027-01-04", &["attended"]);
    let now = office.bos(Date::constant(2027, 1, 5));
    assert_eq!(now.sum.gaps, [PayGap::NotOver]);
    refused(
        office.releases(ANA, Date::constant(2027, 1, 5), 5_000),
        ProblemCode::WrongMoment,
    );
}

#[test]
fn who_came_is_final_a_day_later() {
    let mut office = Office::pays();
    office.gave(1, "2027-01-03", &["booked", "attended"]);
    done(office.act(ANA, &agreed(each(700, WhoCounts::Came))));
    office.now = "2027-01-04T15:59:00Z".parse().unwrap();
    assert!(matches!(
        office.bos(SUNDAY).sum.gaps[..],
        [PayGap::NotFinal { .. }]
    ));
    office.now = "2027-01-04T16:00:00Z".parse().unwrap();
    assert_eq!(office.bos(SUNDAY).sum.total.get(), 1_400);
}

/// Bo gave one class, which is released.
fn released() -> (Office, PaySum) {
    let office = Office::pays();
    office.gave(1, "2026-12-29", &["attended"]);
    done(office.act(ANA, &agreed(flat(5_000))));
    done(office.releases(CY, TUESDAY, 5_000));
    let sum = office.owed().items.remove(0);
    (office, sum)
}

#[test]
fn releasing_goes_to_the_books_of_the_last_day() {
    let (office, sum) = released();
    assert_eq!(sum.state, PayState::Released);
    assert_eq!(office.pay_in_books(), [5_000, -5_000, 0, 0]);
    let day = "SELECT count(*) AS n FROM journal_entries WHERE on_day = '2027-01-03'";
    assert_eq!(office.studio.count(day), 1);
    refused(
        office.releases(CY, TUESDAY, 5_000),
        ProblemCode::WrongMoment,
    );
}

#[test]
fn nobody_releases_what_they_did_not_see() {
    let office = Office::pays();
    office.gave(1, "2026-12-29", &["attended"]);
    done(office.act(ANA, &agreed(flat(5_000))));
    let late = office.releases(CY, TUESDAY, 4_999);
    refused(late, ProblemCode::ChangedMeanwhile);
}

#[test]
fn whoever_was_paid_is_marked_once_and_it_can_be_taken_back() {
    let (office, sum) = released();
    let ahead = Some((Date::constant(2027, 1, 6), PaidHow::Bank));
    assert_eq!(wrong(office.marks(&sum, ahead))[0].0, "paid");
    let by_bank = Some((Date::constant(2027, 1, 4), PaidHow::Payroll));
    done(office.marks(&sum, by_bank));
    assert_eq!(office.pay_in_books(), [5_000, 0, -5_000, 0]);
    refused(office.marks(&sum, by_bank), ProblemCode::WrongMoment);
    // It was in cash.
    done(office.marks(&sum, None));
    assert_eq!(office.pay_in_books(), [5_000, -5_000, 0, 0]);
    let in_cash = Some((Date::constant(2027, 1, 5), PaidHow::Cash));
    done(office.marks(&sum, in_cash));
    assert_eq!(office.pay_in_books(), [5_000, 0, 0, -5_000]);
    assert_eq!(office.owed().items[0].state, PayState::Paid);
    office.books_agree();
}

const NEXT: Date = Date::constant(2027, 1, 4);

/// After Bo got a statement for three visits, one of them turned out a no-show, and Cy gave the
/// second class. Bo gave another one in the week after, which is over too.
fn changed_later() -> (Office, PayDetail) {
    let mut office = Office::pays();
    office.gave(1, "2026-12-29", &["attended", "attended"]);
    office.gave(2, "2026-12-30", &["attended"]);
    done(office.act(ANA, &agreed(each(1_000, WhoCounts::Came))));
    done(office.releases(ANA, TUESDAY, 3_000));
    let kept = office.bos(TUESDAY);
    office.studio.script(
        "UPDATE bookings SET state = 'no_show'
         WHERE booking_id = 'bok_00000000010000000000000001';
         UPDATE session_staff SET person_id = 'per_00000000030000000000000000'
         WHERE session_id = 'ses_00000000020000000000000000';",
    );
    office.gave(3, "2027-01-04", &["attended"]);
    office.a_week_later();
    (office, kept)
}

#[test]
fn what_changes_later_comes_on_the_next_statement() {
    let (office, kept) = changed_later();
    assert_eq!(office.bos(TUESDAY), kept, "it never changes");
    let shown = office.bos(NEXT);
    assert_eq!(amounts(&shown), [-1_000, -1_000, 1_000]);
    assert_eq!(shown.lines[1].basis, PayBasis::Gone);
    let sum = &shown.sum;
    assert_eq!((sum.total.get(), sum.to_pay.get()), (-1_000, 0));
}

#[test]
fn who_was_left_out_of_a_period_is_named() {
    let (office, _) = changed_later();
    let owed = office.owed();
    let left = owed.left_behind.iter();
    let left: Vec<_> = left.map(|one| (one.person.as_str(), one.from)).collect();
    assert_eq!(left, [("Cy Fox", MONDAY)]);
}

#[test]
fn what_was_paid_too_much_is_taken_off_until_nothing_is_left() {
    let (mut office, _) = changed_later();
    done(office.releases(ANA, NEXT, -1_000));
    let sum = office.bos(NEXT).sum;
    assert_eq!(sum.state, PayState::Nothing);
    let paid = office.marks(&sum, Some((NEXT, PaidHow::Bank)));
    refused(paid, ProblemCode::WrongMoment);
    let after = Date::constant(2027, 1, 12);
    done(office.adds_extra(after, 2_500));
    office.a_week_later();
    let sum = office.bos(after).sum;
    let numbers = [sum.total, sum.carried, sum.to_pay].map(Cents::get);
    assert_eq!(numbers, [2_500, -1_000, 1_500]);
    done(office.releases(ANA, after, 2_500));
    office.books_agree();
    assert_eq!(office.pay_in_books()[..2], [4_500, -4_500]);
}

#[test]
fn an_extra_is_added_and_taken_away() {
    let office = Office::pays();
    let extra: PayExtraAdded = read(office.adds_extra(TUESDAY, -1_850));
    assert_eq!(office.owed().items[0].total.get(), -1_850);
    let remove = RemovePayExtra {
        studio_id: id(HERE),
        pay_extra_id: extra.pay_extra_id,
    };
    done(office.act(CY, &remove));
    assert_eq!(code(office.act(CY, &remove)), Some(ProblemCode::NotFound));
    assert_eq!(office.owed().items, []);
}

#[test]
fn an_extra_that_cannot_be_is_refused() {
    let office = Office::pays();
    let fields = |outcome| wrong(outcome)[0].0.clone();
    assert_eq!(fields(office.adds_extra(TUESDAY, 0)), "amount");
    assert_eq!(fields(office.adds_extra(TUESDAY, 1_000_000_001)), "amount");
    let long_ago = Date::constant(2025, 12, 29);
    assert_eq!(fields(office.adds_extra(long_ago, 100)), "day");
}

#[test]
fn an_extra_that_was_released_goes_back_on_the_next_statement() {
    let mut office = Office::pays();
    let extra: PayExtraAdded = read(office.adds_extra(TUESDAY, 1_850));
    done(office.releases(ANA, TUESDAY, 1_850));
    let remove = RemovePayExtra {
        studio_id: id(HERE),
        pay_extra_id: extra.pay_extra_id,
    };
    done(office.act(CY, &remove));
    office.a_week_later();
    assert_eq!(office.owed().items[0].total.get(), -1_850);
}

#[test]
fn a_statement_that_is_held_waits() {
    let office = Office::pays();
    office.gave(1, "2026-12-29", &["attended"]);
    done(office.act(ANA, &agreed(flat(5_000))));
    let hold = |because: Option<&str>| HoldPay {
        person_id: id(BO),
        day: TUESDAY,
        because: because.map(str::to_owned),
        ..HoldPay::example()
    };
    assert_eq!(wrong(office.act(CY, &hold(Some(" "))))[0].0, "because");
    done(office.act(CY, &hold(Some("Ask Bo"))));
    let sum = office.owed().items.remove(0);
    assert_eq!(sum.state, PayState::Held);
    assert_eq!(sum.held_because.as_deref(), Some("Ask Bo"));
    refused(
        office.releases(ANA, TUESDAY, 5_000),
        ProblemCode::WrongMoment,
    );
    done(office.act(CY, &hold(None)));
    done(office.releases(ANA, TUESDAY, 5_000));
    refused(
        office.act(CY, &hold(Some("Too late"))),
        ProblemCode::WrongMoment,
    );
}

/// What was agreed with Bo.
fn shown(office: &Office) -> Vec<AgreedPay> {
    let address = format!("studio_id={}", id::<StudioKind>(HERE));
    let all: StudioPayTerms = read(office.asked::<ListPayTerms>(CY, &address));
    let bo = all.items.into_iter().find(|one| one.person_id == id(BO));
    bo.unwrap().agreed
}

#[test]
fn terms_are_replaced_ended_and_shown() {
    let office = Office::pays();
    done(office.act(ANA, &agreed(flat(4_000))));
    done(office.act(ANA, &agreed(flat(5_000))));
    let for_one = AgreePay {
        service_id: Some(id(1)),
        ..agreed(flat(6_000))
    };
    done(office.act(ANA, &for_one));
    let all = shown(&office);
    assert_eq!(all.len(), 2, "the first one was a slip");
    let services: Vec<_> = all.iter().map(|one| one.service.as_deref()).collect();
    assert!(services.contains(&Some("Flow")) && services.contains(&None));
    let end = EndPayTerms {
        studio_id: id(HERE),
        agreement_id: all[0].agreement_id.clone(),
        until: Date::constant(2026, 12, 26),
    };
    assert_eq!(wrong(office.act(ANA, &end))[0].0, "until");
    let taken_back = EndPayTerms {
        until: Date::constant(2026, 12, 27),
        ..end
    };
    done(office.act(ANA, &taken_back));
    assert_eq!(shown(&office).len(), 1);
}

#[test]
fn terms_that_cannot_be_are_refused() {
    let office = Office::pays();
    let field = |terms: AgreePay| wrong(office.act(ANA, &terms))[0].0.clone();
    assert_eq!(field(agreed(flat(-1))), "terms");
    let long_ago = AgreePay {
        from: Date::constant(2026, 1, 1),
        ..agreed(flat(1))
    };
    assert_eq!(field(long_ago), "from");
    let salary_for_one = AgreePay {
        service_id: Some(id(1)),
        ..agreed(PayTerms::NotPaidHere)
    };
    assert_eq!(field(salary_for_one), "service_id");
    let of_nobody = AgreePay {
        person_id: id(4),
        ..agreed(flat(1))
    };
    refused(office.act(ANA, &of_nobody), ProblemCode::NotFound);
}

#[test]
fn everyone_reads_their_own_statements() {
    let office = Office::pays();
    office.gave(1, "2026-12-29", &["attended"]);
    done(office.act(ANA, &agreed(flat(5_000))));
    let own = |person| read::<MyPay>(office.look::<GetMyPay>(person)).items;
    assert_eq!(own(BO), [], "not before it is released");
    done(office.releases(ANA, TUESDAY, 5_000));
    let mine = own(BO).remove(0);
    assert_eq!((mine.studio.as_str(), mine.to_pay.get()), ("X", 5_000));
    assert_eq!(mine.lines.len(), 1);
    assert_eq!(own(CY), []);
}

#[test]
fn nobody_sets_their_own_pay_but_an_owner() {
    let office = Office::pays();
    refused(office.week(BO, ""), ProblemCode::NotAllowed);
    assert!(office.week(CY, "&day=2026-12-29").is_ok());
    let for_cy = AgreePay {
        person_id: id(CY),
        ..agreed(flat(9_000))
    };
    refused(office.act(CY, &for_cy), ProblemCode::NotAllowed);
    let for_ana = AgreePay {
        person_id: id(ANA),
        ..agreed(flat(9_000))
    };
    done(office.act(ANA, &for_ana));
}

#[test]
fn before_the_studio_is_live_nothing_is_released() {
    let office = Office::pays();
    office
        .studio
        .script("UPDATE merchants SET state = 'setup', live_from_at = NULL");
    done(office.adds_extra(TUESDAY, 100));
    refused(office.releases(ANA, TUESDAY, 100), ProblemCode::NotLive);
    office.studio.script("DELETE FROM pay_periods");
    assert_eq!(code(office.week(ANA, "")), Some(ProblemCode::NotFound));
}

#[test]
fn what_the_old_system_still_runs_is_not_paid_here() {
    let office = Office::pays();
    done(office.act(ANA, &agreed(flat(5_000))));
    for (number, day) in [(1, "2026-12-29"), (2, "2026-12-30"), (3, "2026-12-31")] {
        office.gave(number, day, &["attended"]);
    }
    office.studio.script(
        "INSERT INTO appointment_options
            SELECT 'opt_00000000010000000000000000', 'svc_00000000020000000000000000', product_id,
              '{}', 60, 1, 'studio', 0, 0, 'at_once', 'at_booking', NULL, 'never', 1, 1, NULL
            FROM products;
          UPDATE sessions SET appointment_option_id = 'opt_00000000010000000000000000'
            WHERE session_id = 'ses_00000000030000000000000000';
          INSERT INTO merchant_lines (merchant_id, line, live_from_at)
            SELECT merchant_id, 'private_sessions', unixepoch('2026-12-28') * 1000 FROM merchants
            UNION ALL SELECT merchant_id, 'classes', NULL FROM merchants;",
    );
    let total = || office.bos(TUESDAY).sum.total.get();
    assert_eq!(total(), 5_000, "only the private session");
    office.studio.script(
        "UPDATE merchant_lines SET live_from_at = unixepoch('2026-12-30') * 1000
         WHERE line = 'classes'",
    );
    assert_eq!(total(), 10_000, "and the class since they run here");
    done(office.releases(ANA, TUESDAY, 10_000));
}

#[test]
fn many_statements_come_page_by_page() {
    let mut office = Office::pays();
    let mut day = MONDAY;
    for _ in 0..14 {
        done(office.adds_extra(day, 100));
        done(office.releases(ANA, day, 100));
        day = day.checked_add(jiff::Span::new().days(7)).unwrap();
        office.a_week_later();
    }
    let first: MyPay = read(office.look::<GetMyPay>(BO));
    assert_eq!(first.items.len(), 12);
    let before = format!("before={}", first.older.unwrap());
    let rest: MyPay = read(office.asked::<GetMyPay>(BO, &before));
    assert_eq!((rest.items.len(), rest.older), (2, None));
    assert_eq!(rest.items[1].from, MONDAY);
}

/// Cy keeps the books and was given something himself. Ana released it.
fn cys_own() -> (Office, PaySum) {
    let office = Office::pays();
    let extra = AddPayExtra {
        person_id: id(CY),
        day: TUESDAY,
        amount: cents(5_000),
        ..AddPayExtra::example()
    };
    done(office.act(ANA, &extra));
    let release = ReleasePay {
        studio_id: id(HERE),
        day: TUESDAY,
        people: vec![PayToRelease {
            person_id: id(CY),
            total: cents(5_000),
            to_pay: cents(5_000),
        }],
    };
    refused(office.act(CY, &release), ProblemCode::NotAllowed);
    done(office.act(ANA, &release));
    let sum = office.owed().items.remove(0);
    (office, sum)
}

#[test]
fn nobody_marks_their_own_statement() {
    let (office, sum) = cys_own();
    let paid = Some(PayPaid {
        on: NEXT,
        how: PaidHow::Bank,
    });
    let mark = |paid| MarkPayPaid {
        studio_id: id(HERE),
        statement_ids: sum.statement_id.iter().cloned().collect(),
        paid,
    };
    refused(office.act(CY, &mark(paid.clone())), ProblemCode::NotAllowed);
    done(office.act(ANA, &mark(paid)));
    refused(office.act(CY, &mark(None)), ProblemCode::NotAllowed);
}

#[test]
fn the_last_day_of_the_calendar_has_an_end_too() {
    let office = Office::pays();
    let salary = PayTerms::Salary {
        yearly: cents(5_200_000),
    };
    done(office.act(ANA, &agreed(salary)));
    let owed: PeriodPay = read(office.week(ANA, "&day=9999-12-31"));
    assert_eq!(owed.items[0].gaps, [PayGap::NotOver]);
}

#[test]
fn whoever_left_still_gets_paid() {
    let office = Office::pays();
    office.gave(1, "2026-12-29", &["attended"]);
    office.studio.script(
        "UPDATE role_grants SET revoked_at = 1 WHERE person_id = 'per_00000000020000000000000000'",
    );
    assert!(shown(&office).is_empty(), "and is still listed");
    done(office.act(ANA, &agreed(flat(5_000))));
    done(office.releases(ANA, TUESDAY, 5_000));
}

#[test]
fn what_is_missing_in_a_released_week_is_named_and_holds_nothing_up() {
    let mut office = Office::pays();
    office.gave(1, "2026-12-29", &["attended"]);
    let hourly = PayTerms::Hourly { rate: cents(2_000) };
    for terms in [flat(5_000), hourly] {
        done(office.act(ANA, &agreed(terms)));
    }
    done(office.releases(ANA, TUESDAY, 5_000));
    office.wrote("2026-12-31", "2026-12-28", "sent");
    office.a_week_later();
    let monday = Date::constant(2026, 12, 28);
    let late = [PayGap::HoursNotApproved { monday }];
    let sum = office.owed().items.remove(0);
    assert_eq!((sum.state, &sum.late[..]), (PayState::Open, &late[..]));
    office.gave(2, "2027-01-05", &["attended"]);
    let sum = office.owed().items.remove(0);
    assert_eq!((sum.state, &sum.late[..]), (PayState::Ready, &late[..]));
    assert_eq!(sum.gaps, []);
}

#[test]
fn a_statement_stays_in_sight_when_the_pay_period_changes() {
    let (office, sum) = released();
    office.studio.script("UPDATE pay_periods SET weeks = 2");
    let owed: PeriodPay = read(office.week(ANA, "&day=2027-02-10"));
    assert_eq!(owed.others.len(), 1, "it is not paid");
    done(office.marks(&sum, Some((NEXT, PaidHow::Bank))));
    let owed: PeriodPay = read(office.week(ANA, "&day=2027-02-10"));
    assert_eq!(owed.others, []);
    let owed: PeriodPay = read(office.week(ANA, "&day=2026-12-29"));
    assert_eq!((owed.items.len(), owed.others.len()), (0, 1));
    let address = format!(
        "studio_id={}&person_id={}&day=2026-12-29&statement_id={}",
        id::<StudioKind>(HERE),
        id::<Person>(BO),
        sum.statement_id.unwrap()
    );
    let detail: PayDetail = read(office.asked::<GetPayStatement>(ANA, &address));
    assert_eq!((detail.lines.len(), detail.sum.state), (1, PayState::Paid));
}

#[test]
fn a_period_that_everyone_was_left_out_of_is_named() {
    let mut office = Office::pays();
    office.gave(1, "2026-12-29", &["attended"]);
    done(office.act(ANA, &agreed(flat(5_000))));
    office.gave(2, "2027-01-05", &["attended"]);
    office.a_week_later();
    done(office.releases(ANA, NEXT, 5_000));
    let left: Vec<_> = office
        .owed()
        .left_behind
        .iter()
        .map(|one| one.from)
        .collect();
    assert_eq!(left, [Date::constant(2026, 12, 28)]);
}

#[test]
fn someone_without_work_has_an_empty_statement_and_a_stranger_has_none() {
    let office = Office::pays();
    let empty = office.bos(TUESDAY);
    assert_eq!((empty.sum.state, empty.lines.len()), (PayState::Nothing, 0));
    assert_eq!(office.owed().items, []);
    let stranger = format!(
        "studio_id={}&person_id={}&day=2026-12-29",
        id::<StudioKind>(HERE),
        id::<Person>(77)
    );
    refused(
        office.asked::<GetPayStatement>(ANA, &stranger),
        ProblemCode::NotFound,
    );
}

/// What was paid too much before is taken off, and that can change after someone looked.
#[test]
fn a_statement_that_pays_less_than_it_did_is_not_released() {
    let (mut office, _) = changed_later();
    let far = Date::constant(2027, 1, 12);
    done(office.adds_extra(far, 2_500));
    office.a_week_later();
    let seen = office.bos(far).sum;
    done(office.releases(ANA, NEXT, -1_000));
    let release = ReleasePay {
        studio_id: id(HERE),
        day: far,
        people: vec![PayToRelease {
            person_id: id(BO),
            total: seen.total,
            to_pay: seen.to_pay,
        }],
    };
    refused(office.act(ANA, &release), ProblemCode::ChangedMeanwhile);
}
