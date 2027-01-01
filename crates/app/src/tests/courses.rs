//! Courses that people join as a whole, over the real SQL.

mod restored;

use openmind_contract::bookings::{
    BookForClient, BookingMade, BookingOptions, CheckIn, MarkNoShow, Outlook, Payment, WhenFull,
};
use openmind_contract::courses::{
    AddCourseSession, CancelCourseRun, ChangeCourseRun, CoursePeople, CoursePerson,
    CourseRunCreated, CourseRunInfo, CourseRuns, CourseSessionAdded, Courses, CreateCourseRun,
    LeaveCourse, ListCoursePeople, ListCourseRuns, ListCourses, OpenCourseRun, PublicCourse,
};
use openmind_contract::passes::EndPass;
use openmind_contract::problem::Param;
use openmind_contract::products::CreateProduct;
use openmind_contract::sales::{
    DeskPayment, DeskTender, GetOrder, OrderInfo, PaySale, RefundOrder, SaleLine, StartSale,
};
use openmind_contract::schedule::{
    CancelSession, GetSchedule, OpenSession, PublicSession, Schedule,
};
use openmind_core::booking::BookingState;
use openmind_core::booking::policy::{BookingPolicy, WaitlistRule};
use openmind_core::course::RunState;
use openmind_core::id::{CourseRun, Product, Session};
use openmind_core::order::{AfterRefund, BackTo};
use openmind_core::product::ProductTerms;
use openmind_core::schedule::SessionState;
use openmind_ports::repos::Store;

use super::booking::{Desk, EVE, FLO, GUS};
use super::office::{ANA, BO, CY, wrong};
use super::products::{cents, on_sale};
use super::schedule::{change, pairs};
use super::second_factor::read;
use super::*;

/// Four Tuesdays in the evening for two people, sold for $120.
pub struct Course {
    pub desk: Desk,
    run: Id<CourseRun>,
    pub product: Id<Product>,
}

fn planned(desk: &Desk) -> CreateCourseRun {
    let mut plan = desk.classes.plan("18:00");
    plan.capacity = 3.into();
    CreateCourseRun {
        service_id: id(8),
        days: ["2027-01-26", "2027-01-12", "2027-02-02", "2027-01-19"]
            .map(Into::into)
            .to_vec(),
        plan,
        places: 2.into(),
        ..CreateCourseRun::example()
    }
}

impl Course {
    pub fn with(change: impl FnOnce(&mut CreateCourseRun)) -> Self {
        let desk = Desk::open();
        desk.classes.office.studio.script(
            r#"INSERT INTO services VALUES ('svc_00000000080000000000000000', 'course', 'begin',
               '{"en":{"name":"Beginners"}}', 60, 10, 'in_person', NULL, NULL, 1);"#,
        );
        let mut wanted = planned(&desk);
        change(&mut wanted);
        let made: CourseRunCreated = read(desk.act(ANA, &wanted));
        let run = made.course_run_id;
        let product = desk.classes.office.sells(&CreateProduct {
            terms: ProductTerms::Course { run: run.clone() },
            coverage: Vec::new(),
            ..on_sale(12_000)
        });
        Self { desk, run, product }
    }

    pub fn open() -> Self {
        Self::with(|_| {})
    }

    fn starts(&self, person: u8) -> Outcome {
        self.desk.act(
            ANA,
            &StartSale {
                buyer_id: Some(id(person)),
                lines: vec![SaleLine {
                    product_id: self.product.clone(),
                    quantity: 1,
                    for_person_id: None,
                    amount: None,
                }],
                ..StartSale::example()
            },
        )
    }

    fn pays(&self, order: &OrderInfo) -> Outcome {
        let payments = vec![DeskPayment {
            with: DeskTender::Cash,
            amount: order.total,
        }];
        let order_id = order.order_id.clone();
        self.desk.act(ANA, &PaySale { order_id, payments })
    }

    pub fn joins(&self, person: u8) -> OrderInfo {
        read(self.pays(&read(self.starts(person))))
    }

    fn leaves(&self, person: u8) -> Outcome {
        let command = LeaveCourse {
            course_run_id: self.run.clone(),
            person_id: id(person),
            ..LeaveCourse::example()
        };
        self.desk.act(ANA, &command)
    }

    fn adds(&self, day: &str) -> Outcome {
        let command = AddCourseSession {
            course_run_id: self.run.clone(),
            day: day.to_owned().into(),
            plan: planned(&self.desk).plan,
            ..AddCourseSession::example()
        };
        self.desk.act(ANA, &command)
    }

    pub fn cancels(&self) -> Outcome {
        let command = CancelCourseRun {
            course_run_id: self.run.clone(),
            reason: "Ana is ill".into(),
            ..CancelCourseRun::example()
        };
        self.desk.act(ANA, &command)
    }

    fn told(&self) -> CourseRunInfo {
        let asked = format!("studio_id={}", id::<openmind_core::id::Studio>(1));
        let office = &self.desk.classes.office;
        let mut runs: CourseRuns = read(office.ask::<ListCourseRuns>(ANA, pairs(&asked)));
        runs.items.remove(0)
    }

    fn public(&self) -> Option<PublicCourse> {
        let asked = format!("studio_id={}", id::<openmind_core::id::Studio>(1));
        let office = &self.desk.classes.office;
        let courses: Courses = read(office.ask::<ListCourses>(BO, pairs(&asked)));
        courses.items.into_iter().next()
    }

    fn people(&self) -> Vec<CoursePerson> {
        let studio: Id<openmind_core::id::Studio> = id(1);
        let asked = format!("studio_id={studio}&course_run_id={}", self.run);
        let office = &self.desk.classes.office;
        let people: CoursePeople = read(office.ask::<ListCoursePeople>(ANA, pairs(&asked)));
        people.items
    }

    fn session(&self, place: usize) -> Id<Session> {
        self.told().sessions[place].session_id.clone()
    }

    /// How many sessions of anything they have a place in.
    pub fn has(&self, person: u8) -> usize {
        let coming = self.desk.bookings(person).coming.into_iter();
        coming
            .filter(|one| one.state == BookingState::Booked)
            .count()
    }

    fn day(&self, day: &str) -> Vec<PublicSession> {
        let studio: Id<openmind_core::id::Studio> = id(1);
        let asked = format!("studio_id={studio}&from={day}&to={day}");
        let office = &self.desk.classes.office;
        read::<Schedule>(office.ask::<GetSchedule>(BO, pairs(&asked))).items
    }

    /// Income so far, as a debit.
    fn income(&self) -> i64 {
        self.desk.classes.office.studio.count(
            "SELECT coalesce(-sum(amount_cents), 0) AS n FROM journal_lines
             WHERE account = 'revenue_courses'",
        )
    }
}

#[test]
fn whoever_joins_has_a_place_in_every_session() {
    let course = Course::open();
    let shown = course.public().unwrap();
    assert_eq!((shown.places_left, shown.sessions.len()), (2, 4));
    assert_eq!(shown.join_until, shown.sessions[0].when.starts_at);
    course.joins(BO);
    assert_eq!(course.has(BO), 4);
    assert_eq!(course.desk.left(BO), Some(0));
    assert_eq!(course.public().unwrap().places_left, 1);
    // Thirty days after the last session.
    let until = course.desk.passes(BO)[0].until.unwrap();
    assert_eq!(until.to_string(), "2027-03-04");
    let people = course.people();
    assert_eq!((people.len(), people[0].left), (1, false));
    assert!(people[0].order_id.is_some() && people[0].pass_id.is_some());
}

#[test]
fn nobody_joins_twice_or_when_it_is_full() {
    let course = Course::open();
    let bo: OrderInfo = read(course.starts(BO));
    let cy: OrderInfo = read(course.starts(CY));
    let eve: OrderInfo = read(course.starts(EVE));
    assert!(course.pays(&bo).is_ok());
    assert_eq!(code(course.starts(BO)), Some(ProblemCode::AlreadyJoined));
    assert!(course.pays(&cy).is_ok());
    // Eve began to pay when there was still a place, and nothing of it is kept.
    assert_eq!(code(course.pays(&eve)), Some(ProblemCode::SessionFull));
    assert_eq!((course.has(EVE), course.desk.passes(EVE).len()), (0, 0));
    assert_eq!(code(course.starts(FLO)), Some(ProblemCode::SessionFull));
}

#[test]
fn it_is_one_place_for_each_person() {
    let course = Course::open();
    let line = |quantity| SaleLine {
        product_id: course.product.clone(),
        quantity,
        for_person_id: None,
        amount: None,
    };
    let sale = |lines| StartSale {
        buyer_id: Some(id(BO)),
        lines,
        ..StartSale::example()
    };
    let two = course.desk.act(ANA, &sale(vec![line(2)]));
    assert_eq!(wrong(two)[0].0, "lines.quantity");
    let twice = course.desk.act(ANA, &sale(vec![line(1), line(1)]));
    assert_eq!(wrong(twice)[0].0, "lines.for_person_id");
}

#[test]
fn whoever_joins_late_pays_for_the_sessions_that_are_left() {
    let mut course = Course::with(|run| {
        run.join_until = Some("2027-01-20T00:00:00Z".parse().unwrap());
    });
    course.desk.at("2027-01-13T15:00:00Z");
    course.joins(BO);
    assert_eq!(course.has(BO), 3);
    course.desk.at("2027-01-20T00:00:00Z");
    assert_eq!(code(course.starts(CY)), Some(ProblemCode::BookingClosed));
    assert_eq!(course.public().unwrap().places_left, 0);
}

#[test]
fn a_clash_names_the_day() {
    let course = Course::open();
    course.desk.give_pass(BO, 10);
    // In another room at the same time.
    course.desk.classes.office.studio.script(
        "INSERT INTO sessions (session_id, service_id, studio_id, starts_at, ends_at, local_on,
           local_time, capacity, online_capacity, state, changed_fields, place, version)
         SELECT 'ses_00000000090000000000000000', (SELECT service_id FROM services WHERE kind = 'class'), studio_id,
           starts_at, ends_at, local_on, local_time, 5, 0, 'open', 0, 'studio', 1
         FROM sessions WHERE local_on = '2027-01-19';",
    );
    assert!(course.desk.book(BO, &id(9)).is_ok());
    let problem = course.starts(BO).unwrap_err().problem;
    assert_eq!(problem.code, ProblemCode::BookedElsewhere);
    let day = Param::Text("2027-01-19".to_owned());
    assert_eq!(problem.params.get("day"), Some(&day));
}

#[test]
fn a_client_books_a_single_session_only_if_the_studio_lets_them() {
    let course = Course::open();
    course.desk.give_pass(FLO, 10);
    let first = course.session(0);
    let refused = course.desk.book(FLO, &first);
    assert_eq!(code(refused), Some(ProblemCode::CourseOnly));
    let options: BookingOptions = course.desk.options(FLO, &first);
    assert_eq!(options.outlook, Outlook::NotPossible);
    assert_eq!(options.problem, Some(ProblemCode::CourseOnly));
    assert_eq!(options.pass_id, None);
    // The desk can make an exception.
    let by_desk = BookForClient {
        session_id: first.clone(),
        person_id: id(FLO),
        ..BookForClient::example()
    };
    assert!(course.desk.act(ANA, &by_desk).is_ok());
    assert_eq!(course.desk.options(FLO, &first).outlook, Outlook::Booked);

    let open = Course::with(|run| run.single_visits = true);
    open.desk.give_pass(FLO, 10);
    assert!(open.desk.book(FLO, &open.session(0)).is_ok());
    assert_eq!(open.desk.left(FLO), Some(9));
}

#[test]
fn single_visits_take_places_from_the_course() {
    let course = Course::with(|run| {
        run.single_visits = true;
        run.places = 3.into();
    });
    for person in [EVE, FLO] {
        course.desk.give_pass(person, 10);
        assert!(course.desk.book(person, &course.session(1)).is_ok());
    }
    assert_eq!(course.public().unwrap().places_left, 1);
    course.joins(BO);
    assert_eq!(code(course.starts(CY)), Some(ProblemCode::SessionFull));
}

#[test]
fn who_had_a_single_session_already_keeps_it() {
    let course = Course::with(|run| run.single_visits = true);
    course.desk.give_pass(FLO, 10);
    assert!(course.desk.book(FLO, &course.session(1)).is_ok());
    course.joins(FLO);
    assert_eq!(course.has(FLO), 4);
    let left: Vec<_> = course.desk.passes(FLO).iter().map(|one| one.left).collect();
    assert_eq!(left, [Some(9), Some(0)]);
}

#[test]
fn whoever_gives_up_one_session_can_take_it_back() {
    let course = Course::open();
    course.joins(BO);
    let booking = course.desk.bookings(BO).coming[0].booking_id.clone();
    assert!(course.desk.cancel(BO, &booking).visit_returned);
    assert_eq!((course.has(BO), course.desk.left(BO)), (3, Some(1)));
    assert!(course.desk.book(BO, &course.session(0)).is_ok());
    assert_eq!((course.has(BO), course.desk.left(BO)), (4, Some(0)));
}

/// The whole price in cash, and the pass ends with it.
fn all_back(order: &OrderInfo) -> RefundOrder {
    RefundOrder {
        order_id: order.order_id.clone(),
        order_line_id: Some(order.lines[0].order_line_id.clone()),
        payment_id: order.payments[0].payment_id.clone(),
        amount: cents(12_000),
        back_to: BackTo::Original,
        after: AfterRefund::Ends,
        reason: "Moved away".into(),
    }
}

#[test]
fn leaving_frees_the_places_and_the_money_can_go_back() {
    let course = Course::open();
    let refund = all_back(&course.joins(BO));
    let early = course.desk.act(ANA, &refund);
    assert_eq!(code(early), Some(ProblemCode::InUse));
    assert!(course.leaves(BO).is_ok());
    assert_eq!((course.has(BO), course.desk.left(BO)), (0, Some(4)));
    assert_eq!(code(course.leaves(BO)), Some(ProblemCode::NotFound));
    assert!(course.desk.act(ANA, &refund).is_ok());
    assert_eq!((course.desk.passes(BO).len(), course.income()), (0, 0));
}

#[test]
fn whoever_left_comes_back_only_by_joining_again() {
    let course = Course::open();
    course.joins(BO);
    assert!(course.leaves(BO).is_ok());
    // They still have the pass, and it alone does not let them in.
    let again = course.desk.book(BO, &course.session(0));
    assert_eq!(code(again), Some(ProblemCode::CourseOnly));
    assert!(course.people()[0].left);
    assert_eq!(course.public().unwrap().places_left, 2);
    course.joins(BO);
    assert_eq!((course.has(BO), course.people().len()), (4, 2));
}

#[test]
fn a_pass_that_ends_ends_the_place_in_the_course() {
    let course = Course::open();
    course.joins(BO);
    for visit in course.desk.bookings(BO).coming {
        course.desk.cancel(BO, &visit.booking_id);
    }
    let pass_id = course.desk.passes(BO)[0].pass_id.clone();
    assert!(course.desk.act(ANA, &EndPass { pass_id }).is_ok());
    assert!(course.people()[0].left);
    assert_eq!(course.told().joined, 0);
}

#[test]
fn one_more_session_is_for_everyone_who_joined() {
    let course = Course::open();
    course.joins(BO);
    course.joins(CY);
    // Cy gave one up, so that visit pays for the new one.
    let given_up = course.desk.bookings(CY).coming[0].booking_id.clone();
    course.desk.cancel(CY, &given_up);
    let added: CourseSessionAdded = read(course.adds("2027-03-20"));
    assert_eq!((added.booked, added.not_booked), (2, Vec::new()));
    assert_eq!((course.has(BO), course.has(CY)), (5, 4));
    for person in [BO, CY] {
        let pass = &course.desk.passes(person)[0];
        assert_eq!(pass.left, Some(0));
        assert_eq!(pass.until.unwrap().to_string(), "2027-04-19");
    }
}

#[test]
fn whose_bank_took_the_money_back_stops_no_new_session_for_the_others() {
    let course = Course::open();
    let order = course.joins(BO);
    course.joins(CY);
    // Bo paid first.
    course.desk.classes.office.studio.script(
        "INSERT INTO balance_lines (merchant_id, provider_ref, at, kind, currency, amount_cents,
           processing_fee_cents, platform_fee_cents, books_cents, elsewhere_cents, payment_id)
         SELECT merchant_id, 'txn_1', 0, 'dispute', 'USD', -100, 0, 0, 0, 0, payment_id
         FROM payments ORDER BY rowid LIMIT 1;",
    );
    let added: CourseSessionAdded = read(course.adds("2027-03-20"));
    assert_eq!((added.booked, added.not_booked), (1, vec![id(BO)]));
    // What is booked stays, and staff see how much that is.
    let asked = format!("order_id={}", order.order_id);
    let office = &course.desk.classes.office;
    let sold: OrderInfo = read(office.ask::<GetOrder>(ANA, pairs(&asked)));
    assert_eq!((course.has(BO), sold.still_booked), (4, 4));
}

#[test]
fn a_session_that_was_cancelled_is_made_up_for() {
    let course = Course::open();
    course.joins(BO);
    let cancel = CancelSession {
        session_id: course.session(3),
        ..CancelSession::example()
    };
    assert!(course.desk.act(ANA, &cancel).is_ok());
    assert_eq!((course.has(BO), course.desk.left(BO)), (3, Some(1)));
    let added: CourseSessionAdded = read(course.adds("2027-02-09"));
    assert_eq!(added.booked, 1);
    assert_eq!((course.has(BO), course.desk.left(BO)), (4, Some(0)));
}

#[test]
fn whoever_cannot_come_to_the_new_session_is_named() {
    let course = Course::open();
    course.joins(BO);
    course.joins(CY);
    course.desk.give_pass(BO, 10);
    course.desk.classes.office.studio.script(
        "INSERT INTO sessions (session_id, service_id, studio_id, starts_at, ends_at, local_on,
           local_time, capacity, online_capacity, state, changed_fields, place, version)
         SELECT 'ses_00000000090000000000000000', (SELECT service_id FROM services WHERE kind = 'class'), studio_id,
           starts_at + 604800000, ends_at + 604800000, '2027-02-09', local_time, 5, 0, 'open', 0,
           'studio', 1
         FROM sessions WHERE local_on = '2027-02-02';
         UPDATE entitlements SET expires_on = '2027-02-28' WHERE uses_granted = 10;",
    );
    assert!(course.desk.book(BO, &id(9)).is_ok());
    let added: CourseSessionAdded = read(course.adds("2027-02-09"));
    assert_eq!((added.booked, added.not_booked), (1, vec![id(BO)]));
    // No visit was given for nothing.
    let of_course = course.desk.passes(BO).into_iter();
    let left: Vec<_> = of_course.map(|one| one.left).collect();
    assert_eq!(left, [Some(9), Some(0)]);
}

#[test]
fn a_draft_is_for_staff_until_it_is_opened() {
    let course = Course::with(|run| run.draft = true);
    assert_eq!(course.public(), None);
    assert_eq!(course.day("2027-01-12"), []);
    assert_eq!(code(course.starts(BO)), Some(ProblemCode::NotOpen));
    let one = OpenSession {
        session_id: course.session(0),
        ..OpenSession::example()
    };
    assert_eq!(code(course.desk.act(ANA, &one)), Some(ProblemCode::NotOpen));
    let open = OpenCourseRun {
        course_run_id: course.run.clone(),
        ..OpenCourseRun::example()
    };
    assert!(course.desk.act(ANA, &open).is_ok());
    let shown = course.day("2027-01-12");
    assert_eq!(shown[0].course_run_id.as_ref(), Some(&course.run));
    course.joins(BO);
}

#[test]
fn a_draft_that_is_given_up_was_never_there() {
    let course = Course::with(|run| run.draft = true);
    let one = CancelSession {
        session_id: course.session(0),
        ..CancelSession::example()
    };
    assert!(course.desk.act(ANA, &one).is_ok());
    assert_eq!(course.told().sessions.len(), 3);
    assert!(course.cancels().is_ok());
    let told = course.told();
    assert_eq!((told.state, told.sessions.len()), (RunState::Cancelled, 0));
    assert_eq!(course.day("2027-01-19"), []);
}

#[test]
fn a_cancelled_course_gives_everything_back() {
    let mut course = Course::open();
    course.joins(BO);
    course.desk.at("2027-01-13T15:00:00Z");
    assert!(course.cancels().is_ok());
    let told = course.told();
    assert_eq!((told.state, told.joined), (RunState::Cancelled, 0));
    let states: Vec<_> = told.sessions.iter().map(|one| one.state).collect();
    let cancelled = SessionState::Cancelled;
    assert_eq!(
        states,
        [SessionState::Open, cancelled, cancelled, cancelled]
    );
    assert_eq!((course.has(BO), course.desk.left(BO)), (0, Some(3)));
    assert_eq!(course.public(), None);
    assert_eq!(code(course.cancels()), Some(ProblemCode::NotOpen));
    assert_eq!(code(course.adds("2027-02-09")), Some(ProblemCode::NotOpen));
}

#[test]
fn a_course_ends_with_its_last_session() {
    let mut course = Course::open();
    course.joins(BO);
    course.desk.at("2027-02-02T23:30:00Z");
    course.desk.classes.work();
    assert_eq!(course.told().state, RunState::Open);
    course.desk.at("2027-02-05T00:30:00Z");
    course.desk.classes.work();
    assert_eq!(course.told().state, RunState::Finished);
    // All of what was paid is earned, by the course.
    assert_eq!(course.income(), 12_000);
}

#[test]
fn a_child_joins_with_the_order_of_a_parent() {
    let course = Course::open();
    let sale = StartSale {
        buyer_id: Some(id(EVE)),
        lines: vec![SaleLine {
            product_id: course.product.clone(),
            quantity: 1,
            for_person_id: Some(id(GUS)),
            amount: None,
        }],
        ..StartSale::example()
    };
    let order: OrderInfo = read(course.desk.act(ANA, &sale));
    assert!(course.pays(&order).is_ok());
    assert_eq!(course.people()[0].person_id, id(GUS));
    assert_eq!(course.has(EVE), 0);
}

#[test]
fn wrong_plans_are_refused() {
    let desk = Course::open().desk;
    let good = CreateCourseRun {
        plan: openmind_contract::schedule::Plan {
            time: "20:00".into(),
            ..planned(&desk).plan
        },
        ..planned(&desk)
    };
    let field = |wanted: CreateCourseRun| wrong(desk.act(ANA, &wanted))[0].0.clone();
    let twice = vec!["2027-01-12".into(), "2027-01-12".into()];
    let past = vec!["2027-01-04".into()];
    for days in [Vec::new(), twice, past] {
        let days = CreateCourseRun {
            days,
            ..good.clone()
        };
        assert_eq!(field(days), "days");
    }
    let many = CreateCourseRun {
        places: 4.into(),
        ..good.clone()
    };
    assert_eq!(field(many), "places");
    let class = CreateCourseRun {
        service_id: id(1),
        ..good.clone()
    };
    assert_eq!(field(class), "service_id");
    let late = CreateCourseRun {
        join_until: Some("2027-02-04T00:00:00Z".parse().unwrap()),
        ..good.clone()
    };
    assert_eq!(field(late), "join_until");
    assert!(desk.act(ANA, &good).is_ok());
}

#[test]
fn a_change_never_puts_anyone_out() {
    let course = Course::open();
    course.joins(BO);
    course.joins(CY);
    let told = course.told();
    let change = ChangeCourseRun {
        course_run_id: course.run.clone(),
        places: 3.into(),
        join_until: told.join_until,
        version: told.version,
        ..ChangeCourseRun::example()
    };
    let fewer = ChangeCourseRun {
        places: 1.into(),
        ..change.clone()
    };
    assert_eq!(wrong(course.desk.act(ANA, &fewer))[0].0, "places");
    let more = ChangeCourseRun {
        places: 4.into(),
        ..change.clone()
    };
    assert_eq!(wrong(course.desk.act(ANA, &more))[0].0, "places");
    assert!(course.desk.act(ANA, &change).is_ok());
    let again = course.desk.act(ANA, &change);
    assert_eq!(code(again), Some(ProblemCode::ChangedMeanwhile));
    // Nobody joins any more from now on.
    let stop = ChangeCourseRun {
        join_until: Timestamp::UNIX_EPOCH,
        version: 2,
        ..change
    };
    assert!(course.desk.act(ANA, &stop).is_ok());
    assert_eq!(code(course.starts(EVE)), Some(ProblemCode::BookingClosed));
    assert_eq!(course.has(BO), 4);
}

#[test]
fn a_whole_discount_takes_the_right_to_give_passes() {
    let course = Course::open();
    let gift = StartSale {
        buyer_id: Some(id(BO)),
        lines: vec![SaleLine {
            product_id: course.product.clone(),
            quantity: 1,
            for_person_id: None,
            amount: None,
        }],
        discount: Some(openmind_contract::sales::SaleDiscount::Percent { bps: 10_000.into() }),
        ..StartSale::example()
    };
    let refused = course.desk.act(CY, &gift);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
}

#[test]
fn whoever_decides_about_a_change_reads_which_course_it_is() {
    let course = Course::open();
    let mut name = None;
    let store = &course.desk.classes.office.studio.store;
    let read = store.look(&mut |repos| {
        name = repos.change_sets().name_of(course.run.as_str())?;
        Ok(())
    });
    assert!(read.is_ok());
    assert_eq!(name.as_deref(), Some("Beginners, 2027-01-12 18:00, X"));
}

pub fn joining(course: &Course, buyer: u8, people: &[u8]) -> StartSale {
    let line = |person: &u8| SaleLine {
        product_id: course.product.clone(),
        quantity: 1,
        for_person_id: Some(id(*person)),
        amount: None,
    };
    StartSale {
        buyer_id: Some(id(buyer)),
        lines: people.iter().map(line).collect(),
        ..StartSale::example()
    }
}

fn by_desk(course: &Course, person: u8, place: usize) -> BookForClient {
    BookForClient {
        session_id: course.session(place),
        person_id: id(person),
        pays_at_desk: true,
        ..BookForClient::example()
    }
}

#[test]
fn a_sale_for_two_wants_two_places() {
    let course = Course::open();
    course.joins(BO);
    let two = course.desk.act(ANA, &joining(&course, EVE, &[EVE, GUS]));
    assert_eq!(code(two), Some(ProblemCode::SessionFull));
    let one = course.desk.act(ANA, &joining(&course, EVE, &[GUS]));
    assert!(one.is_ok());
}

/// Another course with these days, and its product.
pub fn another(course: &Course, days: &[&str]) -> Id<Product> {
    let wanted = CreateCourseRun {
        days: days.iter().map(|day| (*day).into()).collect(),
        plan: openmind_contract::schedule::Plan {
            room_id: None,
            instructor_id: None,
            ..planned(&course.desk).plan
        },
        ..planned(&course.desk)
    };
    let made: CourseRunCreated = read(course.desk.act(ANA, &wanted));
    course.desk.classes.office.sells(&CreateProduct {
        terms: ProductTerms::Course {
            run: made.course_run_id,
        },
        coverage: Vec::new(),
        ..on_sale(5_000)
    })
}

#[test]
fn two_courses_in_one_sale_are_not_at_the_same_time() {
    let course = Course::open();
    let with = |product_id| {
        let mut sale = joining(&course, BO, &[BO]);
        sale.lines.push(SaleLine {
            product_id,
            quantity: 1,
            for_person_id: None,
            amount: None,
        });
        course.desk.act(ANA, &sale)
    };
    let same = with(another(&course, &["2027-01-19"]));
    assert_eq!(code(same), Some(ProblemCode::BookedElsewhere));
    assert!(with(another(&course, &["2027-01-20"])).is_ok());
}

#[test]
fn two_products_do_not_let_one_person_in_twice() {
    let course = Course::open();
    let product_id = course.desk.classes.office.sells(&CreateProduct {
        terms: ProductTerms::Course {
            run: course.run.clone(),
        },
        coverage: Vec::new(),
        ..on_sale(9_000)
    });
    let mut sale = joining(&course, BO, &[BO]);
    sale.lines.push(SaleLine {
        product_id,
        quantity: 1,
        for_person_id: None,
        amount: None,
    });
    let refused = course.desk.act(ANA, &sale);
    assert_eq!(code(refused), Some(ProblemCode::AlreadyJoined));
}

#[test]
fn the_course_pays_for_what_the_desk_booked_before() {
    let course = Course::open();
    assert!(course.desk.act(ANA, &by_desk(&course, FLO, 1)).is_ok());
    course.joins(FLO);
    assert_eq!((course.has(FLO), course.desk.left(FLO)), (4, Some(0)));
    let open = course.desk.bookings(FLO).coming.into_iter();
    let open = open.filter(|one| one.payment == Payment::Open);
    assert_eq!(open.count(), 0);
}

#[test]
fn an_early_check_in_stops_neither_joining_nor_leaving() {
    let mut course = Course::with(|run| run.single_visits = true);
    course.desk.give_pass(FLO, 10);
    let made: BookingMade = read(course.desk.book(FLO, &course.session(0)));
    course.desk.at("2027-01-12T15:00:00Z");
    let check_in = CheckIn {
        studio_id: id(1),
        booking_id: made.booking_id,
    };
    assert!(course.desk.act(ANA, &check_in).is_ok());
    course.joins(FLO);
    let left: Vec<_> = course.desk.passes(FLO).iter().map(|one| one.left).collect();
    assert_eq!(left, [Some(9), Some(0)]);
    assert!(course.leaves(FLO).is_ok());
    assert_eq!(course.has(FLO), 0);
    let left: Vec<_> = course.desk.passes(FLO).iter().map(|one| one.left).collect();
    assert_eq!(left, [Some(10), Some(3)]);
}

#[test]
fn an_offer_from_the_desks_line_can_be_taken() {
    let course = Course::open();
    let asking = BookingPolicy {
        waitlist: WaitlistRule::AskThem,
        ..BookingPolicy::default()
    };
    assert!(course.desk.rules(asking).is_ok());
    for person in [BO, CY] {
        course.joins(person);
    }
    assert!(course.desk.act(ANA, &by_desk(&course, EVE, 0)).is_ok());
    course.desk.give_pass(FLO, 10);
    let line = BookForClient {
        pays_at_desk: false,
        when_full: WhenFull::Wait,
        ..by_desk(&course, FLO, 0)
    };
    assert!(course.desk.act(ANA, &line).is_ok());
    let given_up = course.desk.bookings(BO).coming[0].booking_id.clone();
    course.desk.cancel(BO, &given_up);
    assert_eq!(course.desk.state(FLO), Some(BookingState::Offered));
    assert!(course.desk.book(FLO, &course.session(0)).is_ok());
    assert_eq!(course.has(FLO), 1);
}

#[test]
fn the_last_session_is_made_up_for_after_the_course_ended() {
    let mut course = Course::open();
    course.joins(BO);
    let cancel = CancelSession {
        session_id: course.session(3),
        ..CancelSession::example()
    };
    course.desk.at("2027-02-02T15:00:00Z");
    assert!(course.desk.act(ANA, &cancel).is_ok());
    course.desk.at("2027-02-04T15:00:00Z");
    course.desk.classes.work();
    assert_eq!(course.told().state, RunState::Finished);
    let added: CourseSessionAdded = read(course.adds("2027-02-09"));
    assert_eq!(added.booked, 1);
    assert_eq!(course.told().state, RunState::Open);
    assert_eq!((course.has(BO), course.desk.left(BO)), (1, Some(0)));
}

#[test]
fn a_session_that_moves_takes_the_pass_and_the_last_moment_to_join_along() {
    let mut course = Course::open();
    course.joins(BO);
    let plan = planned(&course.desk).plan;
    let to = |place, day| change(course.session(place), day, plan.clone(), 1);
    assert!(course.desk.act(ANA, &to(3, "2027-03-20")).is_ok());
    let until = course.desk.passes(BO)[0].until.unwrap();
    assert_eq!(until.to_string(), "2027-04-19");
    assert!(course.desk.act(ANA, &to(0, "2027-01-14")).is_ok());
    let told = course.told();
    assert_eq!(told.join_until, told.sessions[0].when.starts_at);
    course.desk.at("2027-01-13T15:00:00Z");
    course.joins(CY);
    assert_eq!(course.has(CY), 4);
}

#[test]
fn nobody_sells_the_course_of_another_owner() {
    let course = Course::open();
    course.desk.classes.office.studio.script(
        "INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'USD',
           'America/New_York', 'none', 'live', 1, 0);",
    );
    let product = CreateProduct {
        merchant_id: Some(id(2)),
        terms: ProductTerms::Course {
            run: course.run.clone(),
        },
        coverage: Vec::new(),
        ..on_sale(5_000)
    };
    let refused = course.desk.act(ANA, &product);
    assert_eq!(wrong(refused)[0].0, "terms");
}

#[test]
fn a_change_to_the_first_session_never_opens_joining_again() {
    let mut course = Course::open();
    course.desk.at("2027-01-12T23:10:00Z");
    let longer = openmind_contract::schedule::Plan {
        minutes: 75.into(),
        ..planned(&course.desk).plan
    };
    let first = change(course.session(0), "2027-01-12", longer, 1);
    assert!(course.desk.act(ANA, &first).is_ok());
    assert_eq!(code(course.starts(BO)), Some(ProblemCode::BookingClosed));
    let mut course = Course::open();
    course.desk.at("2027-01-12T22:40:00Z");
    let earlier = openmind_contract::schedule::Plan {
        time: "17:30".into(),
        ..planned(&course.desk).plan
    };
    let first = change(course.session(0), "2027-01-12", earlier, 1);
    assert!(course.desk.act(ANA, &first).is_ok());
    assert_eq!(code(course.starts(BO)), Some(ProblemCode::BookingClosed));
}

#[test]
fn a_later_session_that_moves_turns_nobody_away() {
    let mut course = Course::with(|run| {
        run.join_until = Some("2027-02-02T23:00:00Z".parse().unwrap());
    });
    let plan = planned(&course.desk).plan;
    let last = change(course.session(3), "2027-02-03", plan, 1);
    assert!(course.desk.act(ANA, &last).is_ok());
    let told = course.told();
    assert_eq!(told.join_until, told.sessions[3].when.starts_at);
    course.desk.at("2027-01-20T15:00:00Z");
    course.joins(BO);
    assert_eq!(course.has(BO), 2);
}

#[test]
fn whoever_has_a_place_needs_no_other_one() {
    let course = Course::open();
    for person in [BO, EVE] {
        assert!(course.desk.act(ANA, &by_desk(&course, person, 1)).is_ok());
    }
    let two = course.desk.act(ANA, &joining(&course, EVE, &[EVE, GUS]));
    assert!(two.is_ok());
    // One place is left, and then one more than there are.
    assert!(course.desk.act(ANA, &by_desk(&course, CY, 1)).is_ok());
    let squeezed = BookForClient {
        when_full: WhenFull::AddPlace,
        ..by_desk(&course, FLO, 1)
    };
    assert!(course.desk.act(ANA, &squeezed).is_ok());
    course.joins(FLO);
    assert_eq!(course.has(FLO), 4);
}

/// Bo was marked as missing on the first day, which then moved.
fn missed(course: &mut Course) {
    let booking_id = course.desk.bookings(BO).coming[0].booking_id.clone();
    course.desk.at("2027-01-12T23:10:00Z");
    let studio_id = id(1);
    let missing = MarkNoShow {
        studio_id,
        booking_id,
    };
    assert!(course.desk.act(ANA, &missing).is_ok());
    let plan = planned(&course.desk).plan;
    let moved = change(course.session(0), "2027-01-14", plan, 1);
    assert!(course.desk.act(ANA, &moved).is_ok());
}

#[test]
fn who_was_missing_before_a_session_moved_can_leave() {
    let mut course = Course::open();
    course.joins(BO);
    missed(&mut course);
    assert!(course.leaves(BO).is_ok());
    assert_eq!((course.has(BO), course.desk.left(BO)), (0, Some(4)));
}

#[test]
fn who_was_missing_before_a_session_moved_can_join() {
    let mut course = Course::open();
    assert!(course.desk.act(ANA, &by_desk(&course, BO, 0)).is_ok());
    missed(&mut course);
    course.joins(BO);
    assert_eq!((course.has(BO), course.desk.left(BO)), (4, Some(0)));
}
