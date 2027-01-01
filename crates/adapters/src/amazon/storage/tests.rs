use std::rc::Rc;

use futures_executor::block_on;
use openmind_ports::http::NoAnswer;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer};

use super::*;

const NAME: &str = "gen_1/changes/000000000000";
const NOW: &str = "2027-01-05T15:00:00Z";

fn secret(text: &str) -> Secret {
    Secret::new(text.to_owned())
}

fn account(place: (&str, &str), endpoint: Option<&str>) -> Option<StorageAccount> {
    let keys = (secret("AKIAMADEUP"), secret("made/up+secret"));
    StorageAccount::read(keys, place, endpoint)
}

fn storage(replies: impl IntoIterator<Item = Reply>) -> (AmazonS3, Rc<ScriptedHttp>) {
    let clock = Rc::new(SetClock::at(NOW.parse().unwrap()));
    let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), replies));
    let outside = Outside {
        http: Rc::<ScriptedHttp>::clone(&http),
        clock: Rc::<SetClock>::clone(&clock),
        pause: clock,
        entropy: Rc::new(SameByte(0)),
        watch: Rc::new(Reports::default()),
    };
    let account = account(("us-east-1", "made-up-ledger"), None).unwrap();
    (AmazonS3::new(outside, account), http)
}

fn add(replies: impl IntoIterator<Item = Reply>) -> (Result<Added, ServiceFault>, Vec<Request>) {
    let (storage, http) = storage(replies);
    let until = "2027-04-05T15:00:00Z".parse().unwrap();
    let added = block_on(storage.add(NAME, b"sealed", until));
    let sent = http.sent().into_iter().map(|(request, _)| request);
    (added, sent.collect())
}

fn header(request: &Request, name: &str) -> String {
    let mut found = request.headers.iter().filter(|(other, _)| *other == name);
    found.next().unwrap().1.reveal().to_owned()
}

/// Both signatures were made by `botocore`, Amazon's own library, for the same request and time.
#[test]
fn a_file_goes_there_once_with_its_lock_and_signed_as_amazon_does_it() {
    let (added, sent) = add([answer(200, "")]);
    assert_eq!(added, Ok(Added::Now));
    let [request] = &sent[..] else {
        panic!("{sent:?}")
    };
    let address = "https://made-up-ledger.s3.us-east-1.amazonaws.com/gen_1/changes/000000000000";
    assert_eq!(request.url.as_str(), address);
    for (name, wanted) in [
        ("if-none-match", "*"),
        ("x-amz-object-lock-mode", "COMPLIANCE"),
        (
            "x-amz-object-lock-retain-until-date",
            "2027-04-05T15:00:00Z",
        ),
        ("x-amz-date", "20270105T150000Z"),
        (
            "authorization",
            "AWS4-HMAC-SHA256 Credential=AKIAMADEUP/20270105/us-east-1/s3/aws4_request, \
             SignedHeaders=content-type;host;if-none-match;x-amz-checksum-sha256;\
             x-amz-content-sha256;x-amz-date;x-amz-object-lock-mode;\
             x-amz-object-lock-retain-until-date;x-amz-sdk-checksum-algorithm, \
             Signature=063973633bfeac330fc790ae8bae2d2c003d398e97cd12ecb912c6c17d52cddc",
        ),
    ] {
        assert_eq!(header(request, name), wanted);
    }
}

#[test]
fn the_names_after_one_are_read_from_a_list() {
    let page = "<?xml version=\"1.0\"?><ListBucketResult><Name>made-up-ledger</Name>\
        <Contents><Key>gen_1/changes/000000000001</Key><Size>5</Size></Contents>\
        <Contents><Key>gen_1/changes/000000000002</Key><Size>5</Size></Contents></ListBucketResult>";
    let (there, http) = storage([answer(200, page), answer(200, "<html>Hello</html>")]);
    let list = || block_on(there.names_after("gen_1/changes/", Some(NAME)));
    let wanted = ["gen_1/changes/000000000001", "gen_1/changes/000000000002"];
    assert_eq!(list().unwrap(), wanted);
    let (request, _) = http.sent().remove(0);
    assert_eq!(
        header(&request, "authorization"),
        "AWS4-HMAC-SHA256 Credential=AKIAMADEUP/20270105/us-east-1/s3/aws4_request, \
             SignedHeaders=host;x-amz-content-sha256;x-amz-date, \
             Signature=accc23fb35f979f9c351e34f3fd28d49e556779fc9aa7a6b1ef90af8ebb71f66"
    );
    // What is no list is never taken for an empty one.
    assert_eq!(list().unwrap_err().kind, FaultKind::ChangedFormat);
}

#[test]
fn a_name_that_is_taken_is_compared() {
    let taken = || answer(412, "<Error><Code>PreconditionFailed</Code></Error>");
    assert_eq!(add([taken(), answer(200, "sealed")]).0, Ok(Added::Before));
    assert_eq!(add([taken(), answer(200, "other")]).0, Ok(Added::Taken));
    assert_eq!(add([taken(), answer(404, "")]).0, Ok(Added::Taken));
    // The answer of the first got lost, and it had arrived.
    let (added, sent) = add([Err(NoAnswer::TimedOut), taken(), answer(200, "sealed")]);
    assert_eq!((added, sent.len()), (Ok(Added::Before), 3));
    assert_eq!(sent[0], sent[1]);
}

#[test]
fn a_refusal_says_why_and_is_not_tried_again() {
    let body = "<Error><Code>AccessDenied</Code><Message>No, Ana</Message></Error>";
    let (added, sent) = add([answer(403, body), answer(200, "")]);
    let fault = added.unwrap_err();
    assert_eq!((fault.kind, sent.len()), (FaultKind::SignIn, 1));
    assert_eq!(fault.code.unwrap().as_str(), "AccessDenied");
    // Two at once: Amazon says to send it again.
    assert_eq!(add([answer(409, ""), answer(200, "")]).0, Ok(Added::Now));
}

#[test]
fn what_is_not_there_is_no_fault() {
    let (there, _) = storage([answer(404, ""), answer(200, "sealed"), answer(403, "")]);
    let get = || block_on(there.get(NAME));
    assert_eq!(get(), Ok(None));
    assert_eq!(get(), Ok(Some(b"sealed".to_vec())));
    assert_eq!(get().unwrap_err().kind, FaultKind::SignIn);
}

#[test]
fn an_address_is_made_only_of_what_can_be_right() {
    let at = |region, bucket, endpoint| {
        let account = account((region, bucket), endpoint)?;
        Some(account.address.as_str().to_owned())
    };
    let other = Some("https://s3.example.com");
    assert_eq!(
        at("eu-central-1", "a-1", None).unwrap(),
        "https://a-1.s3.eu-central-1.amazonaws.com"
    );
    assert_eq!(
        at("somewhere-1", "a-1", other).unwrap(),
        "https://s3.example.com/a-1"
    );
    for (region, bucket, endpoint) in [
        ("somewhere-1", "a-1", None),
        ("us-east-1", "a", None),
        ("us-east-1", "a.b.c", None),
        ("us-east-1", "-abc", None),
        ("us-east-1", "evil.example/", None),
        ("", "a-1", other),
        ("us-east-1", "a-1", Some("http://s3.example.com")),
    ] {
        assert_eq!(at(region, bucket, endpoint), None, "{region} {bucket}");
    }
}
