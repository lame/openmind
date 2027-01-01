use std::rc::Rc;

use futures_executor::block_on;
use openmind_core::consent::{Agreed, Consent, ConsentState, Evidence};
use openmind_core::id::Id;
use openmind_ports::http::NoAnswer;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer};

use super::*;

fn scene(replies: impl IntoIterator<Item = Reply>) -> (Rc<ScriptedHttp>, Mailchimp) {
    let clock = Rc::new(SetClock::at("2027-01-05T15:00:00Z".parse().unwrap()));
    let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), replies));
    let outside = Outside {
        http: Rc::<ScriptedHttp>::clone(&http),
        clock: Rc::<SetClock>::clone(&clock),
        pause: clock,
        entropy: Rc::new(SameByte(0)),
        watch: Rc::new(Reports::default()),
    };
    (http, Mailchimp::new(outside))
}

fn secret(text: &str) -> Secret {
    Secret::new(text.to_owned())
}

fn code() -> AppCode {
    AppCode {
        registration: Registration {
            id: "1002".to_owned(),
            secret: secret("ours"),
        },
        code: secret("abc"),
        verifier: secret("unused"),
        return_address: "https://studio.example/connections/return".to_owned(),
    }
}

fn eve() -> Member {
    let consent = Consent {
        state: ConsentState::Granted,
        evidence: Evidence::Settings,
        at: Timestamp::UNIX_EPOCH,
    };
    Member {
        agreed: Agreed::read(Id::example(1), Some(&consent)).unwrap(),
        address: "eve+news@example.com".to_owned(),
        given_name: "Eve".to_owned(),
        family_name: "Ash".to_owned(),
        language: "en".to_owned(),
        is_back: false,
    }
}

/// A made-up answer must not send our requests, with the key in them, anywhere else.
#[test]
fn a_data_center_must_look_like_one() {
    for good in ["us1", "us19", "eu123", "usw2"] {
        assert!(is_data_center(good), "{good}");
    }
    for bad in [
        "",
        "us",
        "19",
        "u1",
        "us1234",
        "US19",
        "us19.evil.example",
        "evil/us1",
        "us 1",
        "us1x",
    ] {
        assert!(!is_data_center(bad), "{bad}");
    }
    let (http, mailchimp) = scene([
        answer(200, r#"{"access_token":"t"}"#),
        answer(200, r#"{"dc":"evil.example/us1"}"#),
    ]);
    let went = block_on(mailchimp.exchange(&code()));
    assert_eq!(went.unwrap_err().kind, FaultKind::ChangedFormat);
    assert_eq!(http.sent().len(), 2);
}

#[test]
fn a_visit_tells_where_the_account_lives_and_whose_it_is() {
    let (http, mailchimp) = scene([
        answer(200, r#"{"access_token":"t","expires_in":0,"scope":null}"#),
        answer(
            200,
            r#"{"dc":"us19","accountname":"Harbour Yoga","user_id":7}"#,
        ),
        answer(200, r#"{"account_id":"a1","account_name":"Harbour Yoga"}"#),
    ]);
    let granted = block_on(mailchimp.exchange(&code())).unwrap();
    assert_eq!(
        (granted.account.id.as_str(), granted.account.name.as_str()),
        ("a1", "Harbour Yoga")
    );
    assert_eq!(granted.keys.lasting, None);
    let sent = http.sent();
    let key = |at: usize| sent[at].0.headers[0].1.reveal().to_owned();
    assert_eq!(
        (key(1), key(2)),
        ("OAuth t".to_owned(), "Bearer t".to_owned())
    );
    let address = sent[2].0.url.as_str();
    assert!(
        address.starts_with("https://us19.api.mailchimp.com/3.0?"),
        "{address}"
    );
}

#[test]
fn a_code_that_is_too_old_needs_a_new_visit() {
    let (_, mailchimp) = scene([answer(400, r#"{"error":"invalid_grant"}"#)]);
    let went = block_on(mailchimp.exchange(&code()));
    assert_eq!(went.unwrap_err().kind, FaultKind::SignIn);
}

#[test]
fn nobody_who_left_is_brought_back_unasked() {
    let access = kept("us19", "k");
    let list = OurAudience {
        access: &access,
        id: "l1",
    };
    let (http, mailchimp) = scene([
        answer(
            200,
            r#"{"status":"unsubscribed","last_changed":"2027-01-05T10:00:00+00:00"}"#,
        ),
        answer(200, r#"{"status":"subscribed"}"#),
    ]);
    let went = block_on(Audience::put(&mailchimp, list, &eve()));
    assert_eq!(went, Written::Done(Seated::Left(None)));
    let is_back = true;
    let went = block_on(Audience::put(
        &mailchimp,
        list,
        &Member { is_back, ..eve() },
    ));
    assert_eq!(went, Written::Done(Seated::On));
    let sent = http.sent();
    let body = |at: usize| {
        let body = sent[at].0.body.as_ref().unwrap();
        serde_json::from_slice::<serde_json::Value>(&body.bytes).unwrap()
    };
    assert_eq!(body(0)["status_if_new"], "subscribed");
    assert_eq!(body(0).get("status"), None);
    assert_eq!(body(1)["status"], "subscribed");
    let address = sent[0].0.url.as_str();
    let wanted =
        "/3.0/lists/l1/members/25c282e903cdc7de311523ee88317eea?skip_merge_validation=true";
    assert!(address.ends_with(wanted), "{address}");
}

#[test]
fn it_tells_when_someone_left() {
    let access = kept("us19", "k");
    let list = OurAudience {
        access: &access,
        id: "l1",
    };
    let (_, mailchimp) = scene([
        answer(
            200,
            r#"{"status":"unsubscribed","last_changed":"2027-01-05T10:00:00+00:00"}"#,
        ),
        answer(200, r#"{"status":"archived"}"#),
        answer(404, "{}"),
    ]);
    let left = "2027-01-05T10:00:00Z".parse().ok();
    for wanted in [Some(Seated::Left(left)), Some(Seated::PutAway), None] {
        let found = block_on(mailchimp.find(list, "eve@example.com"));
        assert_eq!(found, Ok(wanted));
    }
}

#[test]
fn a_page_says_who_left_and_when() {
    let access = kept("us19", "k");
    let list = OurAudience {
        access: &access,
        id: "l1",
    };
    let (http, mailchimp) = scene([answer(
        200,
        r#"{"members":[{"email_address":"Eve@Example.com","last_changed":"2027-01-05T10:00:00+00:00","timestamp_opt":""}]}"#,
    )]);
    let query = MemberQuery {
        state: MemberState::Left,
        since: Some("2027-01-05T09:00:00.678Z".parse().unwrap()),
        from: 0,
    };
    let page = block_on(Audience::read(&mailchimp, list, query)).unwrap();
    let eve = Said {
        address: "eve@example.com".to_owned(),
        at: "2027-01-05T10:00:00Z".parse().ok(),
    };
    assert_eq!((page.members, page.next), (vec![eve], None));
    let sent = http.sent();
    let address = sent[0].0.url.as_str();
    assert!(address.contains("status=unsubscribed"));
    assert!(
        address.contains("unsubscribed_since=2027-01-05T09%3A00%3A00Z"),
        "{address}"
    );
}

#[test]
fn who_is_not_there_need_not_be_taken_out() {
    let access = kept("us19", "k");
    let list = OurAudience {
        access: &access,
        id: "l1",
    };
    let (_, mailchimp) = scene([answer(404, "{}"), answer(404, "{}")]);
    let gone = Written::Done(());
    assert_eq!(
        block_on(mailchimp.stop(list, "eve@example.com")),
        Written::Done(None)
    );
    assert_eq!(block_on(mailchimp.remove(list, "eve@example.com")), gone);
}

#[test]
fn an_address_can_be_deleted_for_good() {
    let access = kept("us19", "k");
    let list = OurAudience {
        access: &access,
        id: "l1",
    };
    let (http, mailchimp) = scene([
        answer(204, ""),
        answer(404, "{}"),
        Err(NoAnswer::ConnectionLost),
    ]);
    let address = "eve@example.com";
    assert_eq!(
        block_on(Audience::erase(&mailchimp, list, address)),
        Written::Done(())
    );
    let sent = http.sent();
    let (request, _) = &sent[0];
    assert_eq!(request.method, Method::Post);
    let wanted = format!(
        "/3.0/lists/l1/members/{}/actions/delete-permanent",
        md5(address)
    );
    assert!(
        request.url.as_str().ends_with(&wanted),
        "{}",
        request.url.as_str()
    );
    assert_eq!(
        block_on(Audience::erase(&mailchimp, list, address)),
        Written::Done(())
    );
    let after_loss = block_on(Audience::erase(&mailchimp, list, address));
    assert!(matches!(after_loss, Written::Maybe(fault) if fault.kind == FaultKind::Down));
}
