use std::rc::Rc;

use futures_executor::block_on;
use openmind_core::consent::{Agreed, Consent, ConsentState, Evidence};
use openmind_core::id::Id;
use openmind_ports::http::NoAnswer;
use openmind_ports::service::IdempotencyKey;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer, answer_with};

use super::*;

const TAKEN: &str = r#"{ "MessageId": "made-up" }"#;

fn world(replies: impl IntoIterator<Item = Reply>) -> (Outside, Rc<ScriptedHttp>) {
    let clock = Rc::new(SetClock::at("2027-01-05T15:00:00Z".parse().unwrap()));
    let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), replies));
    let outside = Outside {
        http: Rc::<ScriptedHttp>::clone(&http),
        clock: Rc::<SetClock>::clone(&clock),
        pause: clock,
        entropy: Rc::new(SameByte(0)),
        watch: Rc::new(Reports::default()),
    };
    (outside, http)
}

fn send(replies: impl IntoIterator<Item = Reply>) -> (Written<()>, Rc<ScriptedHttp>) {
    send_with(replies, None)
}

fn send_with(
    replies: impl IntoIterator<Item = Reply>,
    html: Option<&str>,
) -> (Written<()>, Rc<ScriptedHttp>) {
    let (outside, http) = world(replies);
    let account = AmazonAccount {
        key_id: Secret::new("AKIAMADEUP".to_owned()),
        key: Secret::new("made/up+secret".to_owned()),
        region: "us-east-1".to_owned(),
        from: "Studio <news@studio.example>".to_owned(),
    };
    let yes = Consent {
        state: ConsentState::Granted,
        evidence: Evidence::Settings,
        at: "2027-01-01T00:00:00Z".parse().unwrap(),
    };
    let message = MarketingMessage {
        agreed: Agreed::read(Id::example(1), Some(&yes)).unwrap(),
        to: "ana@example.com".parse().unwrap(),
        subject: "News".to_owned(),
        text: "Hi Ana".to_owned(),
        html: html.map(str::to_owned),
        stop_at: "https://studio.example/u/x".to_owned(),
        once: IdempotencyKey("cmp_1/per_1".to_owned()),
    };
    let written = block_on(AmazonSes::new(outside, account).send(&message));
    (written, http)
}

/// The signature was made by `botocore`, Amazon's own library, for the same email and time.
#[test]
fn it_carries_the_words_and_a_way_out_and_is_signed_as_amazon_does_it() {
    let (written, http) = send([answer(200, TAKEN)]);
    assert_eq!(written, Written::Done(()));
    let (request, _) = http.sent().remove(0);
    let address = "https://email.us-east-1.amazonaws.com/v2/email/outbound-emails";
    assert_eq!(request.url.as_str(), address);
    let header = |name: &str| {
        let mut found = request.headers.iter().filter(|(other, _)| *other == name);
        found.next().map(|(_, text)| text.reveal().to_owned())
    };
    assert_eq!(header("x-amz-date").unwrap(), "20270105T150000Z");
    let signed = "AWS4-HMAC-SHA256 Credential=AKIAMADEUP/20270105/us-east-1/ses/aws4_request, \
                  SignedHeaders=content-type;host;x-amz-date, \
                  Signature=951311d761387f3c489bf1c46b75729a8a476d2d215d2c198bbbe739ea08f378";
    assert_eq!(header("authorization").unwrap(), signed);
    let words = |data: &str| serde_json::json!({ "Data": data, "Charset": "UTF-8" });
    let wanted = serde_json::json!({
        "FromEmailAddress": "Studio <news@studio.example>",
        "Destination": { "ToAddresses": ["ana@example.com"] },
        "Content": { "Simple": {
            "Subject": words("News"),
            "Body": { "Text": words("Hi Ana") },
            "Headers": [
                { "Name": "List-Unsubscribe", "Value": "<https://studio.example/u/x>" },
                { "Name": "List-Unsubscribe-Post", "Value": "List-Unsubscribe=One-Click" },
            ],
        } },
    });
    let body = request.body.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body.bytes).unwrap();
    assert_eq!(body, wanted);
}

#[test]
fn it_carries_the_page_with_pictures_beside_the_words() {
    let (written, http) = send_with([answer(200, TAKEN)], Some("<p>Hi Ana</p>"));
    assert_eq!(written, Written::Done(()));
    let (request, _) = http.sent().remove(0);
    let body = request.body.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body.bytes).unwrap();
    let words = |data: &str| serde_json::json!({ "Data": data, "Charset": "UTF-8" });
    assert_eq!(body["Content"]["Simple"]["Body"]["Text"], words("Hi Ana"));
    assert_eq!(
        body["Content"]["Simple"]["Body"]["Html"],
        words("<p>Hi Ana</p>")
    );
}

#[test]
fn a_lost_answer_is_not_asked_for_again_but_a_busy_service_is() {
    for lost in [Err(NoAnswer::ConnectionLost), answer(503, "")] {
        let (written, http) = send([lost, answer(200, TAKEN)]);
        assert!(matches!(written, Written::Maybe(_)));
        assert_eq!(http.sent().len(), 1);
    }
    let (written, http) = send([answer(429, ""), answer(200, TAKEN)]);
    assert_eq!((written, http.sent().len()), (Written::Done(()), 2));
}

#[test]
fn it_tells_what_is_wrong_with_one_email_from_what_stops_them_all() {
    let not_verified = r#"{"message":"Email address is not verified. It failed the check."}"#;
    for (status, name, body, wanted) in [
        (400, "MessageRejected", "{}", FaultKind::Refused),
        (400, "BadRequestException", "{}", FaultKind::Refused),
        (400, "MessageRejected", not_verified, FaultKind::SignIn),
        (400, "SendingPausedException", "{}", FaultKind::SignIn),
        (404, "NotFoundException:http://x/", "{}", FaultKind::SignIn),
        (403, "SignatureDoesNotMatch", "{}", FaultKind::SignIn),
        (400, "LimitExceededException", "{}", FaultKind::RateLimited),
        (429, "TooManyRequestsException", "", FaultKind::RateLimited),
    ] {
        let headers = [("x-amzn-errortype", name)];
        let replies = [(); 3].map(|()| answer_with(status, &headers, body));
        let Written::Not(fault) = send(replies).0 else {
            panic!("{name}");
        };
        assert_eq!(fault.kind, wanted, "{name}");
        let code = fault.code.unwrap();
        assert!(!code.as_str().contains(':'), "{name}");
    }
}

#[test]
fn a_name_with_other_letters_is_encoded_in_pieces() {
    for plain in ["news@studio.example", "Studio <news@studio.example>"] {
        assert_eq!(sender(plain), plain);
    }
    for (name, wanted) in [
        ("Harbour Yoga, Inc.", r#""Harbour Yoga, Inc.""#),
        (r#""Harbour Yoga, Inc.""#, r#""Harbour Yoga, Inc.""#),
        (r#"The "Harbour""#, r#""The \"Harbour""#),
    ] {
        let sent = sender(&format!("{name} <news@studio.example>"));
        assert_eq!(sent, format!("{wanted} <news@studio.example>"));
    }
    let short = sender("Estudio Niña <news@studio.example>");
    assert_eq!(
        short,
        "=?UTF-8?B?RXN0dWRpbyBOacOxYQ==?= <news@studio.example>"
    );
    let name = "Niñas y señoras ".repeat(6);
    let long = sender(&format!("\"{name}\" <news@studio.example>"));
    let (words, _) = long.split_once(" <").unwrap();
    let mut read = String::new();
    for word in words.split(' ') {
        assert!(word.len() <= 75, "{word}");
        let piece = word.strip_prefix("=?UTF-8?B?").unwrap();
        let piece = STANDARD.decode(piece.strip_suffix("?=").unwrap()).unwrap();
        read.push_str(&String::from_utf8(piece).unwrap());
    }
    assert_eq!(read, name);
}

mod news {
    use jiff::Timestamp;
    use openmind_ports::messages::{MailNews, Reached};
    use serde_json::json;

    use super::*;
    use crate::amazon::news::{Heard, confirm, read};

    const KEY: &str = "a-made-up-key-of-32-letters-long";
    const ARN: &str = "arn:aws:sns:us-east-1:000000000000:returned-mail";

    fn now() -> Timestamp {
        "2027-01-05T15:00:00Z".parse().unwrap()
    }

    fn hears(body: &serde_json::Value) -> Heard {
        let key = Secret::new(KEY.to_owned());
        read(&key, KEY, body.to_string().as_bytes(), now()).unwrap()
    }

    fn wrapped(kind: &str, message: &str) -> serde_json::Value {
        json!({ "Type": kind, "TopicArn": ARN, "Message": message, "Token": "made up" })
    }

    fn of(at: &str) -> Reached {
        Reached {
            to: vec!["ana@example.com".parse().unwrap()],
            at: at.parse().unwrap(),
        }
    }

    #[test]
    fn only_who_knows_the_address_is_heard() {
        let key = Secret::new(KEY.to_owned());
        for given in ["", "a-made-up", &KEY.to_uppercase(), &format!("{KEY}/")] {
            assert!(read(&key, given, b"{}", now()).is_err(), "{given}");
        }
        assert_eq!(hears(&json!([])), Heard::News(MailNews::Other));
    }

    #[test]
    fn a_mailbox_that_is_gone_and_a_call_for_spam_are_told_apart() {
        let whom = json!([{ "emailAddress": "Ana@example.com" }, { "emailAddress": "?" }]);
        let at = "2027-01-05T14:00:00.000Z";
        let bounce = |kind: &str| {
            let bounce = json!({ "bounceType": kind, "bounceSubType": "General",
                "bouncedRecipients": whom, "timestamp": at });
            json!({ "eventType": "Bounce", "bounce": bounce, "mail": {} })
        };
        let complaint = |sub: Option<&str>| {
            let complaint = json!({ "complainedRecipients": whom, "complaintSubType": sub,
                "timestamp": at });
            json!({ "notificationType": "Complaint", "complaint": complaint, "mail": {} })
        };
        let about = |about: &str| {
            let mut event = complaint(None);
            event["complaint"]["complaintFeedbackType"] = about.into();
            event
        };
        let not_tried = complaint(Some("OnAccountSuppressionList"));
        for (event, wanted) in [
            (bounce("Permanent"), MailNews::CameBack(of(at))),
            (bounce("Transient"), MailNews::Other),
            (bounce("Undetermined"), MailNews::Other),
            (complaint(None), MailNews::CalledSpam(of(at))),
            (about("abuse"), MailNews::CalledSpam(of(at))),
            (about("not-spam"), MailNews::Other),
            (about("auth-failure"), MailNews::Other),
            (not_tried, MailNews::CameBack(of(at))),
            (json!({ "eventType": "Bounce" }), MailNews::Other),
            (json!({ "eventType": "Delivery" }), MailNews::Other),
        ] {
            let wanted = Heard::News(wanted);
            assert_eq!(hears(&event), wanted, "{event}");
            let event = wrapped("Notification", &event.to_string());
            assert_eq!(hears(&event), wanted, "{event}");
        }
    }

    #[test]
    fn a_topic_is_told_that_it_may_call_at_an_address_of_our_own_making() {
        let mut asks = wrapped("SubscriptionConfirmation", "You have chosen to subscribe");
        asks["SubscribeURL"] = "https://thief.example".into();
        let Heard::MayICall(topic) = hears(&asks) else {
            panic!("it asks");
        };
        let (outside, http) = world([answer(200, "<ConfirmSubscriptionResponse/>")]);
        assert_eq!(block_on(confirm(outside, &topic)), Ok(()));
        let (request, _) = http.sent().remove(0);
        let wanted = "https://sns.us-east-1.amazonaws.com/?Action=ConfirmSubscription\
                      &TopicArn=arn%3Aaws%3Asns%3Aus-east-1%3A000000000000%3Areturned-mail\
                      &Token=made%20up";
        assert_eq!(request.url.as_str(), wanted);
        for arn in [
            "arn:aws:sns:thief.example/:0:a",
            "arn:aws:s3:us-east-1:0:a",
            "",
        ] {
            asks["TopicArn"] = arn.into();
            assert_eq!(hears(&asks), Heard::CannotAnswer, "{arn}");
        }
    }
}
