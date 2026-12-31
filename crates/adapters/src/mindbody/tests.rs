use std::rc::Rc;

use futures_executor::block_on;
use openmind_core::import::fetch::Told;
use openmind_core::import::notice::{Notice, NoticeKind};
use openmind_core::signed::sign_text_in_base64;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer};

use super::*;

const TODAY: Date = Date::constant(2027, 1, 5);
const DAYS: Days = Days {
    from: Date::constant(2026, 12, 29),
    to: Date::constant(2027, 1, 12),
};

fn scene(replies: impl IntoIterator<Item = Reply>) -> (Rc<ScriptedHttp>, Mindbody) {
    let clock = Rc::new(SetClock::at("2027-01-05T15:00:00Z".parse().unwrap()));
    let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), replies));
    let outside = Outside {
        http: Rc::<ScriptedHttp>::clone(&http),
        clock: Rc::<SetClock>::clone(&clock),
        pause: clock,
        entropy: Rc::new(SameByte(0)),
        watch: Rc::new(Reports::default()),
    };
    (http, Mindbody::new(outside))
}

fn hear(want: &Want, body: &str) -> Result<Page, ServiceFault> {
    let (_, mindbody) = scene([answer(200, body)]);
    let (key, access) = (Secret::new("k".to_owned()), Secret::new("t".to_owned()));
    let door = OldDoor {
        app_key: &key,
        site: "-99",
        access: &access,
    };
    block_on(mindbody.ask(door, want, TODAY))
}

fn told(row: &openmind_ports::old_system::ToldRow, field: Field) -> &str {
    row.told.get(&field).map_or("", String::as_str)
}

fn class(day: Date) -> BookedClass {
    let told = [
        (Field::Service, "Flow".to_owned()),
        (Field::Day, format!("{day}T18:00:00")),
    ];
    BookedClass {
        id: "7".to_owned(),
        day,
        told: Told::from(told),
    }
}

#[test]
fn a_question_names_the_studio_and_opens_with_the_token() {
    let body = r#"{"PaginationResponse":{"TotalResults":0},"Clients":[]}"#;
    let (http, mindbody) = scene([answer(200, body)]);
    let (key, access) = (Secret::new("k".to_owned()), Secret::new("t".to_owned()));
    let door = OldDoor {
        app_key: &key,
        site: "-99",
        access: &access,
    };
    let page = block_on(mindbody.ask(door, &Want::People { from: 200 }, TODAY));
    assert_eq!(page.unwrap(), Page::default());
    let (request, _) = http.sent().remove(0);
    let address = "https://api.mindbodyonline.com/public/v6/client/clients\
        ?request.includeInactive=true&request.limit=200&request.offset=200";
    assert_eq!(request.url.as_str(), address);
    let headers: Vec<_> = request
        .headers
        .iter()
        .map(|(name, text)| (*name, text.reveal()))
        .collect();
    assert!(headers.contains(&("siteid", "-99")) && headers.contains(&("authorization", "t")));
}

/// What moves up while we read is met again, and a list that says there is more without giving any
/// must not be read for ever.
#[test]
fn pages_overlap_and_come_to_an_end() {
    let page = |rows, total| next(CLIENTS, 100, Counted { rows, total });
    assert_eq!(page(50, 300).unwrap(), Some(145));
    assert_eq!(page(50, 150).unwrap(), None);
    assert_eq!(page(0, 100).unwrap(), None);
    for rows in [0, 5] {
        let fault = page(rows, 300).unwrap_err();
        assert_eq!(fault.kind, FaultKind::ChangedFormat);
    }
}

#[test]
fn an_answer_without_what_it_must_have_is_not_an_empty_one() {
    let sessions = Want::Sessions {
        days: DAYS,
        from: 0,
    };
    let passes = Want::Passes {
        person: "1".to_owned(),
        from: 0,
    };
    for (want, body) in [
        (&Want::People { from: 0 }, r#"{"Clients":[]}"#),
        (
            &Want::People { from: 0 },
            r#"{"PaginationResponse":{"TotalResults":1},"Clients":[{"FirstName":"Eve"}]}"#,
        ),
        (
            &sessions,
            r#"{"PaginationResponse":{"TotalResults":1},"Classes":[{"Id":1,"StartDateTime":"soon","ClassDescription":{"Name":"Flow"}}]}"#,
        ),
        (
            &Want::Bookings(class(TODAY)),
            r#"{"Class":{"Id":8,"Visits":[]}}"#,
        ),
        // Of someone else: the question was not understood.
        (
            &passes,
            r#"{"PaginationResponse":{"TotalResults":1},"ClientServices":[{"Id":1,"ClientID":"2","Name":"Ten"}]}"#,
        ),
    ] {
        let fault = hear(want, body).unwrap_err();
        assert_eq!(fault.kind, FaultKind::ChangedFormat, "{body}");
    }
}

#[test]
fn the_state_of_a_booking_and_when_it_counts_as_past() {
    let body = r#"{"Class":{"Id":7,"Visits":[
        {"Id":1,"ClientId":"100","ServiceId":55,"SignedIn":true,"LateCancelled":false,"Missed":false},
        {"Id":2,"ClientId":"101","ServiceId":0,"SignedIn":false,"LateCancelled":true},
        {"Id":3,"ClientId":102,"SignedIn":false,"Missed":true},
        {"Id":4,"ClientId":"103","SignedIn":false},
        {"Id":5,"ClientId":null}]}}"#;
    let read = |day: &str| {
        let want = Want::Bookings(class(day.parse().unwrap()));
        let rows = hear(&want, body).unwrap().rows;
        let of = |part| {
            let rows = rows.iter().filter(move |row| row.part == part);
            let said = rows.map(|row| (told(row, Field::PersonId), told(row, Field::BookingState)));
            said.map(|(who, state)| format!("{who} {state}"))
                .collect::<Vec<_>>()
        };
        (of(ImportPart::Bookings), of(ImportPart::PastVisits))
    };
    let (booked, past) = read("2027-01-06");
    assert_eq!(
        booked,
        [
            "100 attended",
            "101 late_cancelled",
            "102 no_show",
            "103 booked"
        ]
    );
    assert_eq!(past, [""; 0]);
    // Someone may still put down whether the last one came.
    let (_, past) = read("2027-01-04");
    assert_eq!(past, ["100 attended", "101 late_cancelled", "102 no_show"]);
    let (_, past) = read("2027-01-02");
    assert_eq!(past.last().unwrap(), "103 ");
}

#[test]
fn only_classes_with_someone_in_them_are_asked_about() {
    let one = |id: u32, day: &str, booked: &str, is_canceled: bool| {
        format!(
            r#"{{"Id":{id},"StartDateTime":"{day}T18:00:00","EndDateTime":"{day}T19:00:00",
              "IsCanceled":{is_canceled},"MaxCapacity":12,"TotalBooked":{booked},
              "ClassDescription":{{"Name":"Flow"}},"Staff":{{"Name":" ","FirstName":"Ana","LastName":"Diaz"}}}}"#
        )
    };
    let classes = [
        one(1, "2027-01-06", "2", false),
        one(2, "2027-01-06", "0", false),
        one(3, "2027-01-06", "null", false),
        one(4, "2027-01-04", "0", false),
        one(5, "2027-01-06", "3", true),
    ];
    let body = format!(
        r#"{{"PaginationResponse":{{"TotalResults":5}},"Classes":[{}]}}"#,
        classes.join(",")
    );
    let page = hear(
        &Want::Sessions {
            days: DAYS,
            from: 0,
        },
        &body,
    )
    .unwrap();
    let booked: Vec<_> = page.booked.iter().map(|class| class.id.as_str()).collect();
    assert_eq!(booked, ["1", "3", "4"]);
    assert_eq!(told(&page.rows[0], Field::Staff), "Ana Diaz");
    assert_eq!(told(&page.rows[4], Field::BookingState), "cancelled");
}

#[test]
fn a_quick_question_names_the_classes_that_were_asked_for() {
    let body = r#"{"PaginationResponse":{"TotalResults":2},"Classes":[
        {"Id":7,"StartDateTime":"2027-01-06T18:00:00","ClassDescription":{"Name":"Flow"}},
        {"Id":"8","StartDateTime":"2027-01-13T18:00:00","ClassDescription":{"Name":"Flow"}}]}"#;
    let (http, mindbody) = scene([answer(200, body)]);
    let (key, access) = (Secret::new("k".to_owned()), Secret::new("t".to_owned()));
    let door = OldDoor {
        app_key: &key,
        site: "-99",
        access: &access,
    };
    let want = Want::Classes {
        ids: vec!["7".to_owned(), "8".to_owned()],
        days: DAYS,
        from: 0,
    };
    let page = block_on(mindbody.ask(door, &want, TODAY)).unwrap();
    assert_eq!(
        page.booked
            .iter()
            .map(|class| class.id.as_str())
            .collect::<Vec<_>>(),
        ["7", "8"]
    );
    assert_eq!(page.rows.len(), 2);
    let (request, _) = http.sent().remove(0);
    let address = "https://api.mindbodyonline.com/public/v6/class/classes\
        ?request.classIds=7&request.classIds=8\
        &request.startDateTime=2026-12-29T00%3A00%3A00\
        &request.endDateTime=2027-01-12T23%3A59%3A59\
        &request.limit=50&request.offset=0";
    assert_eq!(request.url.as_str(), address);
}

#[test]
fn a_class_in_the_answer_that_was_not_asked_for_is_not_understood() {
    let body = r#"{"PaginationResponse":{"TotalResults":1},"Classes":[
        {"Id":9,"StartDateTime":"2027-01-06T18:00:00","ClassDescription":{"Name":"Flow"}}]}"#;
    let want = Want::Classes {
        ids: vec!["7".to_owned()],
        days: DAYS,
        from: 0,
    };
    let fault = hear(&want, body).unwrap_err();
    assert_eq!(fault.kind, FaultKind::ChangedFormat);
}

#[test]
fn a_private_session_gets_its_names() {
    let appointments = r#"{"PaginationResponse":{"TotalResults":3},"Appointments":[
        {"Id":9,"ClientId":"100","Status":"Booked","StartDateTime":"2027-01-06T10:00:00",
         "EndDateTime":"2027-01-06T11:00:00","SessionTypeId":3,"StaffId":4,"ClientServiceId":55},
        {"Id":10,"ClientId":"100","Status":"Requested","StartDateTime":"2027-01-07T10:00:00","SessionTypeId":8,"StaffId":4},
        {"Id":11,"ClientId":"100","Status":"Booked","StartDateTime":"2027-01-08T10:00:00","IsWaitlist":true}]}"#;
    let staff =
        r#"{"PaginationResponse":{"TotalResults":1},"StaffMembers":[{"Id":4,"Name":"Ana Diaz"}]}"#;
    let kinds =
        r#"{"PaginationResponse":{"TotalResults":1},"SessionTypes":[{"Id":3,"Name":"Private"}]}"#;
    let (_, mindbody) = scene([appointments, staff, kinds].map(|body| answer(200, body)));
    let (key, access) = (Secret::new("k".to_owned()), Secret::new("t".to_owned()));
    let door = OldDoor {
        app_key: &key,
        site: "-99",
        access: &access,
    };
    let want = Want::Appointments {
        days: DAYS,
        from: 0,
    };
    let rows = block_on(mindbody.ask(door, &want, TODAY)).unwrap().rows;
    assert_eq!(rows.len(), 2);
    let fields = [
        Field::Service,
        Field::Staff,
        Field::PassId,
        Field::BookingState,
    ];
    assert_eq!(
        fields.map(|field| told(&rows[0], field)),
        ["Private", "Ana Diaz", "55", "booked"]
    );
    // What we do not know, a person sees as it is.
    assert_eq!(
        fields.map(|field| told(&rows[1], field)),
        ["8", "Ana Diaz", "", "Requested"]
    );
}

#[test]
fn a_sale_has_a_row_for_each_thing_and_exact_amounts() {
    let body = r#"{"PaginationResponse":{"TotalResults":2},"Sales":[
        {"Id":70,"ClientId":"100","SaleDateTime":"2027-01-04T12:00:00",
         "PurchasedItems":[{"Description":"Ten classes","TotalAmount":200.0},{"Description":"Mat","TotalAmount":27.199999999999996},
           {"Description":"Back","TotalAmount":-19.990000000000002},{"Description":"Tea","TotalAmount":0.9999999999999},
           {"Description":"Odd","TotalAmount":1.005}],
         "Payments":[{"Type":"Visa","Amount":210.0},{"Type":"Cash"}]},
        {"Id":71,"ClientId":null,"SaleDateTime":"2027-01-04T12:00:00","PurchasedItems":[{"TotalAmount":5}]}]}"#;
    let rows = hear(
        &Want::Sales {
            days: DAYS,
            from: 0,
        },
        body,
    )
    .unwrap()
    .rows;
    let said = |row| (told(row, Field::SaleId), told(row, Field::Total));
    let said: Vec<_> = rows.iter().map(said).collect();
    let wanted = [
        ("70", "200.0"),
        ("70#2", "27.20"),
        ("70#3", "-19.99"),
        ("70#4", "1.00"),
        ("70#5", "1.005"),
    ];
    assert_eq!(said, wanted);
    assert_eq!(told(&rows[0], Field::PaidWith), "Visa, Cash");
}

#[test]
fn a_wrong_password_is_sent_once() {
    let account = OldAccount {
        app_key: Secret::new("k".to_owned()),
        site: "-99".to_owned(),
        user: "u".to_owned(),
        password: Secret::new("p".to_owned()),
    };
    for (reply, kind) in [
        (answer(401, "{}"), FaultKind::SignIn),
        (answer(400, "{}"), FaultKind::SignIn),
        (answer(503, "{}"), FaultKind::Down),
        (
            answer(200, r#"{"AccessToken":""}"#),
            FaultKind::ChangedFormat,
        ),
    ] {
        let (http, mindbody) = scene([reply]);
        let fault = block_on(mindbody.sign_in(&account)).unwrap_err();
        assert_eq!((fault.kind, http.sent().len()), (kind, 1));
    }
}

const NEWS_KEY: &str = "the body signing key";

fn signed_news(body: &str) -> (Secret, String) {
    let key = Secret::new(NEWS_KEY.to_owned());
    let given = sign_text_in_base64(&key, body.as_bytes()).unwrap();
    (key, format!("sha256={given}"))
}

fn hear_news(body: &str) -> Result<OldNews, NotGenuine> {
    let (key, signature) = signed_news(body);
    super::news::read_news(&key, &signature, body.as_bytes())
}

fn notice_of(body: &str) -> Notice {
    match hear_news(body).unwrap() {
        OldNews::Notice(told) => told.notice,
        other @ (OldNews::Other | OldNews::Unknown { .. }) => panic!("{other:?}"),
    }
}

const CREATED: &str = r#"{"messageId":"m1","eventId":"classRosterBooking.created",
        "eventSchemaVersion":1,"eventInstanceOriginationDateTime":"2018-04-18T10:02:55Z",
        "eventData":{"siteId":-99,"classId":7,"classRosterBookingId":55,"clientId":"100",
        "clientUniqueId":9001,"clientFirstName":"Eve","clientEmail":"eve@example.com",
        "maxCapacity":12,"totalBooked":5}}"#;

#[test]
fn a_created_notice_is_a_booking() {
    let news = hear_news(CREATED).unwrap();
    let OldNews::Notice(told) = news else {
        panic!("{news:?}");
    };
    assert_eq!((&*told.message, &*told.site), ("m1", "-99"));
    let notice = told.notice;
    assert_eq!(notice.kind, NoticeKind::Booked);
    assert_eq!(
        (
            notice.class.as_deref(),
            notice.person.as_deref(),
            notice.booking.as_deref()
        ),
        (Some("7"), Some("100"), Some("55"))
    );
    assert_eq!(notice.at.to_string(), "2018-04-18T10:02:55Z");
    assert_eq!(
        (notice.late, notice.places, notice.taken),
        (None, Some(12), Some(5))
    );
}

#[test]
fn a_cancelled_notice_and_the_two_statuses_are_cancels() {
    let cancelled = r#"{"messageId":"m2","eventId":"classRosterBooking.cancelled",
            "eventInstanceOriginationDateTime":"2018-04-18T10:02:55Z",
            "eventData":{"siteId":-99,"classId":7,"classRosterBookingId":55,"clientId":"100","clientUniqueId":9001}}"#;
    let notice = notice_of(cancelled);
    assert_eq!(
        (notice.kind, notice.late, notice.booking.as_deref()),
        (NoticeKind::Cancelled, None, Some("55"))
    );
    for (status, late) in [("LateCancelled", true), ("EarlyCancelled", false)] {
        let body = format!(
            r#"{{"messageId":"m3","eventId":"classRosterBookingStatus.updated",
                "eventInstanceOriginationDateTime":"2018-04-18T10:02:55Z",
                "eventData":{{"signedInStatus":"{status}","siteId":-99,"classId":7,
                "classRosterBookingId":55,"clientId":"100","clientUniqueId":9001}}}}"#
        );
        let notice = notice_of(&body);
        assert_eq!(
            (notice.kind, notice.late),
            (NoticeKind::Cancelled, Some(late)),
            "{status}"
        );
    }
}

#[test]
fn other_statuses_and_other_events_say_nothing_we_want() {
    for body in [
        r#"{"messageId":"m1","eventId":"classRosterBookingStatus.updated",
                "eventInstanceOriginationDateTime":"2018-04-18T10:02:55Z",
                "eventData":{"signedInStatus":"SignedIn","siteId":-99,"classId":7,"clientId":"100"}}"#,
        r#"{"messageId":"m1","eventId":"classRosterBooking.updated",
                "eventInstanceOriginationDateTime":"2018-04-18T10:02:55Z",
                "eventData":{"siteId":-99,"classId":7,"clientId":"100"}}"#,
        "not json",
        r#"{"messageId":"m1"}"#,
    ] {
        assert_eq!(hear_news(body).unwrap(), OldNews::Other, "{body}");
    }
}

#[test]
fn a_wrong_signature_or_a_changed_body_is_not_genuine() {
    let (key, signature) = signed_news(CREATED);
    assert_eq!(
        super::news::read_news(&key, "sha256=AAAA", CREATED.as_bytes()),
        Err(NotGenuine)
    );
    assert_eq!(
        super::news::read_news(&key, &signature, b"a changed body"),
        Err(NotGenuine)
    );
    let without = signature.trim_start_matches("sha256=");
    assert_eq!(
        super::news::read_news(&key, without, CREATED.as_bytes()),
        Err(NotGenuine)
    );
    let empty = Secret::new(String::new());
    assert_eq!(
        super::news::read_news(&empty, &signature, CREATED.as_bytes()),
        Err(NotGenuine)
    );
}

#[test]
fn what_is_needed_must_be_there_in_a_known_kind() {
    let missing_site = r#"{"messageId":"m1","eventId":"classRosterBooking.created",
            "eventInstanceOriginationDateTime":"2018-04-18T10:02:55Z","eventData":{"classId":7,"clientId":"100"}}"#;
    let empty_message = r#"{"messageId":"","eventId":"classRosterBooking.created",
            "eventInstanceOriginationDateTime":"2018-04-18T10:02:55Z",
            "eventData":{"siteId":-99,"classId":7,"clientId":"100"}}"#;
    let long_message = format!(
        r#"{{"messageId":"{}","eventId":"classRosterBooking.created",
            "eventInstanceOriginationDateTime":"2018-04-18T10:02:55Z",
            "eventData":{{"siteId":-99,"classId":7,"clientId":"100"}}}}"#,
        "x".repeat(101)
    );
    for body in [missing_site, empty_message, &long_message] {
        assert_eq!(hear_news(body).unwrap(), OldNews::Other, "{body}");
    }
    let no_zone = r#"{"messageId":"m1","eventId":"classRosterBooking.created",
            "eventInstanceOriginationDateTime":"2018-04-18T10:02:55",
            "eventData":{"siteId":-99,"classId":7,"clientId":"100"}}"#;
    let no_client = r#"{"messageId":"m1","eventId":"classRosterBooking.created",
            "eventInstanceOriginationDateTime":"2018-04-18T10:02:55Z",
            "eventData":{"siteId":-99,"classId":7}}"#;
    for body in [no_zone, no_client] {
        assert!(
            matches!(hear_news(body).unwrap(), OldNews::Unknown { .. }),
            "{body}"
        );
    }
}

#[test]
fn an_unknown_shape_keeps_field_names_and_no_values() {
    let body = r#"{"messageId":"m1","eventId":"classRosterBooking.created","eventSchemaVersion":1,
            "eventInstanceOriginationDateTime":"2018-04-18T10:02:55",
            "eventData":{"siteId":-99,"classId":7,"clientFirstName":"Eve",
            "clientEmail":"eve@example.com","clientId":"100","bad-key":"nope"}}"#;
    let news = hear_news(body).unwrap();
    let OldNews::Unknown {
        message,
        site,
        fields,
    } = &news
    else {
        panic!("{news:?}");
    };
    assert_eq!((&**message, &**site), ("m1", "-99"));
    assert_eq!(
        fields,
        &[
            "eventData",
            "eventData.classId",
            "eventData.clientEmail",
            "eventData.clientFirstName",
            "eventData.clientId",
            "eventData.siteId",
            "eventId",
            "eventInstanceOriginationDateTime",
            "eventSchemaVersion",
            "messageId",
        ]
    );
    let shown = format!("{news:?}");
    assert!(!shown.contains("Eve") && !shown.contains("eve@example.com"));
    assert!(!shown.contains("100") && !shown.contains("bad-key"));
}

#[test]
fn debug_of_a_notice_prints_no_client_id() {
    let news = hear_news(CREATED).unwrap();
    let shown = format!("{news:?}");
    assert!(shown.contains("Booked"));
    assert!(!shown.contains("100") && !shown.contains("Eve"));
    assert!(!shown.contains("eve@example.com"));
    let (_, mindbody) = scene(Vec::<Reply>::new());
    assert_eq!(mindbody.signature_header(), "X-Mindbody-Signature");
}
