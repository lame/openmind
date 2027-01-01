use std::rc::Rc;

use futures_executor::block_on;
use openmind_core::ledger::{LedgerRule, RuleHolds};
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

fn signature(request: &Request) -> String {
    let said = header(request, "authorization");
    said.rsplit_once('=').unwrap().1.to_owned()
}

/// The signatures were made by `botocore` too.
#[test]
fn every_writing_of_a_name_is_read_the_oldest_first() {
    let version = |name: u8, version: &str, at: &str| {
        format!(
            "<Version><Key>gen_1/changes/{name}</Key><VersionId>{version}</VersionId>\
             <IsLatest>true</IsLatest><LastModified>2027-01-05T{at}.000Z</LastModified></Version>"
        )
    };
    let mark = "<DeleteMarker><Key>gen_1/changes/1</Key><VersionId>m</VersionId>\
        <LastModified>2027-01-06T00:00:00.000Z</LastModified></DeleteMarker>";
    let both = version(1, "b", "15:00:01") + mark + &version(1, "a", "14:00:00");
    let page = |cut: &str, rest: &str| {
        let cut = format!("<NextKeyMarker>gen_1/changes/{cut}</NextKeyMarker>");
        let next = "<NextVersionIdMarker>n</NextVersionIdMarker><IsTruncated>true</IsTruncated>";
        answer(
            200,
            &format!("<ListVersionsResult>{next}{cut}{rest}</ListVersionsResult>"),
        )
    };
    let (there, http) = storage([
        page("2", &(both + &version(2, "c", "15:00:02"))),
        // The rule has removed what was marked, and only the marks are left.
        page("1", mark),
        page("3", &version(3, "e", "15:00:05")),
        answer(
            200,
            &format!(
                "<ListVersionsResult>{}</ListVersionsResult>",
                version(3, "d", "15:00:04")
            ),
        ),
        answer(200, "<ListVersionsResult></ListVersionsResult>"),
        answer(200, "<html>Hello</html>"),
    ]);
    let list = || block_on(there.writings_after("gen_1/changes/", Some(NAME)));
    let versions = || {
        let found = list().unwrap().into_iter();
        found.map(|one| one.version).collect::<Vec<_>>()
    };
    // The last name may go on in the next page, so it waits for that.
    assert_eq!(versions(), ["a", "b"]);
    assert_eq!(versions(), ["d", "e"]);
    assert_eq!(list(), Ok(vec![]));
    assert_eq!(list().unwrap_err().kind, FaultKind::ChangedFormat);
    let sent = http.sent();
    let wanted = "25b9c853ab69edd80d4050015e881dc3eb0daedd05f0dbad8d37891de310a919";
    assert_eq!(signature(&sent[0].0), wanted);
    assert!(sent[3].0.url.as_str().contains("version-id-marker=n"));
}

#[test]
fn one_writing_is_read_by_its_version() {
    let (there, http) = storage([answer(200, "sealed"), answer(404, "")]);
    let one = Writing {
        name: NAME.to_owned(),
        version: "v1.a_b".to_owned(),
        at: Timestamp::UNIX_EPOCH,
    };
    let read = || block_on(there.read_writing(&one));
    assert_eq!(read(), Ok(Some(b"sealed".to_vec())));
    assert_eq!(read(), Ok(None));
    let wanted = "c8c16dc63fe53fc85c9915e3a8e40f6166b519383f50b4cbd88fefe7e0b3f269";
    assert_eq!(signature(&http.sent()[0].0), wanted);
}

#[test]
fn what_was_replaced_is_only_marked_and_a_longer_lock_is_signed() {
    let some = [NAME.to_owned()];
    let until = "2027-04-05T15:00:00Z".parse().unwrap();
    let done = "<DeleteResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"></DeleteResult>";
    let (there, http) = storage([answer(200, done), answer(200, "")]);
    assert_eq!(block_on(there.replaced(&some)), Ok(()));
    assert_eq!(block_on(there.replaced(&[])), Ok(()));
    assert_eq!(block_on(there.lock(NAME, until)), Ok(()));
    let sent = http.sent();
    let [(mark, _), (lock, _)] = &sent[..] else {
        panic!("{sent:?}")
    };
    assert!(mark.url.as_str().ends_with("amazonaws.com/?delete="));
    let body = |request: &Request| {
        String::from_utf8(request.body.as_ref().unwrap().bytes.clone()).unwrap()
    };
    // With a version in it, a file would go for good.
    assert!(!body(mark).contains("Version"));
    assert!(body(lock).contains("<Mode>COMPLIANCE</Mode><RetainUntilDate>2027-04-05T15:00:00Z<"));
    let wanted = [
        "99386d3ce8b82a399e136c3c60687c7517b2748b2c2793e2398b68cb4815daa8",
        "11b6ca489c55016e88e70767cec9f45645240942ccc5bd239136cc0403d40e78",
    ];
    assert_eq!([signature(mark), signature(lock)], wanted);
}

#[test]
fn a_file_that_could_not_be_marked_is_a_fault_although_it_says_200() {
    let some = [NAME.to_owned()];
    let one =
        "<DeleteResult><Error><Key>gen_1</Key><Code>AccessDenied</Code></Error></DeleteResult>";
    for body in [one, "<html>Hello</html>"] {
        let (there, _) = storage([answer(200, body)]);
        assert!(block_on(there.replaced(&some)).is_err(), "{body}");
    }
}

const WRITINGS: &str = "<ListVersionsResult><Version><Key>tries/1/a</Key><VersionId>v1</VersionId>\
    <LastModified>2027-01-05T15:00:00.000Z</LastModified></Version>\
    <DeleteMarker><Key>tries/1/a</Key><VersionId>m1</VersionId></DeleteMarker></ListVersionsResult>";
const CLEARS: &str = "<LifecycleConfiguration>\
    <Rule><Filter><Prefix></Prefix></Filter><Status>Enabled</Status><NoncurrentVersionExpiration>\
    <NoncurrentDays>90</NoncurrentDays></NoncurrentVersionExpiration></Rule>\
    <Rule><Filter><Prefix/></Filter><Status>Enabled</Status><Expiration>\
    <ExpiredObjectDeleteMarker>true</ExpiredObjectDeleteMarker></Expiration></Rule>\
    </LifecycleConfiguration>";
const BYTES: &str = "Only to see whether the rules of this bucket hold.";

fn no() -> Reply {
    answer(403, "<Error><Code>AccessDenied</Code></Error>")
}

/// What a bucket answers that has every rule, in the order in which we ask.
fn good() -> Vec<Reply> {
    vec![
        answer(200, ""),
        answer(200, BYTES),
        no(),
        no(),
        no(),
        no(),
        answer(200, "<DeleteResult></DeleteResult>"),
        answer(404, ""),
        answer(200, WRITINGS),
        answer(200, BYTES),
        answer(200, WRITINGS),
        no(),
        answer(200, CLEARS),
    ]
}

fn tried(replies: Vec<Reply>) -> (Vec<(LedgerRule, RuleHolds)>, Vec<Request>) {
    let (storage, http) = storage(replies);
    let rules = block_on(storage.tries("1"));
    let sent = http.sent().into_iter().map(|(request, _)| request);
    let rules = rules.into_iter().map(|one| (one.rule, one.holds));
    (rules.collect(), sent.collect())
}

fn others_than_yes(replies: Vec<Reply>) -> Vec<(LedgerRule, RuleHolds)> {
    let (mut rules, _) = tried(replies);
    rules.retain(|(_, holds)| *holds != RuleHolds::Yes);
    rules
}

#[test]
fn each_rule_is_tried_with_what_it_forbids() {
    let (rules, sent) = tried(good());
    assert_eq!(rules.len(), 7);
    assert_eq!(others_than_yes(good()), []);
    let has = |at: usize, name: &str| sent[at].headers.iter().any(|(other, _)| *other == name);
    let lock = "x-amz-object-lock-mode";
    // A name without the promise to write it once, a file without a lock, and a lock for too long.
    assert_eq!((has(2, "if-none-match"), has(2, lock)), (false, true));
    assert_eq!((has(3, "if-none-match"), has(3, lock)), (true, false));
    let until = header(&sent[4], "x-amz-object-lock-retain-until-date");
    assert_eq!(until, "2027-04-15T15:00:00Z");
    assert!(sent[5].url.as_str().ends_with("/tries/1/a?retention="));
    assert!(sent[11].url.as_str().ends_with("/tries/1/a?versionId=m1"));
}

/// A good bucket, but for one answer.
fn with(at: usize, reply: Reply) -> Vec<(LedgerRule, RuleHolds)> {
    let mut replies = good();
    replies[at] = reply;
    others_than_yes(replies)
}

#[test]
fn a_bucket_that_allows_it_or_gives_no_answer_is_told_apart() {
    let (is_no, unknown) = (RuleHolds::No, RuleHolds::Unknown);
    let went = || answer(200, "");
    assert_eq!(with(2, went()), [(LedgerRule::EachNameOnce, is_no)]);
    assert_eq!(with(3, went()), [(LedgerRule::OnlyLocked, is_no)]);
    assert_eq!(with(4, went()), [(LedgerRule::NoLongerLock, is_no)]);
    assert_eq!(with(5, went()), [(LedgerRule::NoLongerLock, is_no)]);
    assert_eq!(
        with(4, answer(400, "")),
        [(LedgerRule::NoLongerLock, unknown)]
    );
    assert_eq!(with(9, answer(200, "")), [(LedgerRule::MarkedStays, is_no)]);
    assert_eq!(
        with(11, answer(204, "")),
        [(LedgerRule::NothingRemoved, is_no)]
    );
    let later = LedgerRule::MarkedGoesLater;
    assert_eq!(with(12, no()), [(later, unknown)]);
    assert_eq!(with(12, answer(404, "")), [(later, is_no)]);
}

#[test]
fn a_rule_that_clears_too_much_or_too_little_is_no_rule() {
    let wrong = [(LedgerRule::MarkedGoesLater, RuleHolds::No)];
    for (one, other) in [
        ("<NoncurrentDays>90", "<NoncurrentDays>365"),
        ("true", "false"),
        ("Enabled", "Disabled"),
        ("<Prefix></Prefix>", "<Prefix>gen_</Prefix>"),
        (
            "<Filter>",
            "<Transition><Days>1</Days></Transition><Filter>",
        ),
        (
            "<ExpiredObjectDeleteMarker>",
            "<Days>30</Days><ExpiredObjectDeleteMarker>",
        ),
    ] {
        let text = CLEARS.replacen(one, other, 1);
        assert_eq!(with(12, answer(200, &text)), wrong, "{other}");
    }
}

/// Everything would be refused then, and that would look like good rules.
#[test]
fn a_key_that_may_do_nothing_proves_no_rule() {
    assert_eq!(
        tried(vec![no()]).0,
        [(LedgerRule::TakesFiles, RuleHolds::Unknown)]
    );
}
