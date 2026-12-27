//! What Resend tells us by itself about the emails it took.
//!
//! It signs with Svix, a service for such news: the header holds signatures in base64 of the id, the
//! time and the body. From the types of Resend's library and the pages of Svix, and not tried
//! against Resend itself yet: docs/design/13-open-points.md.

use jiff::Timestamp;
use openmind_core::contact::Email;
use openmind_core::secret::Secret;
use openmind_core::signed::signed_in_base64;
use openmind_ports::messages::{MailNews, Reached, SignedNews};
use openmind_ports::service::NotGenuine;
use serde::Deserialize;

/// Seconds between their clock and ours. Their own libraries allow as much.
const TOLERANCE: u64 = 300;
/// What the secret begins with. The key is the rest of it.
const SECRET_START: &str = "whsec_";

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    created_at: Option<String>,
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    #[serde(default)]
    to: Vec<String>,
    bounce: Option<Bounce>,
}

#[derive(Deserialize)]
struct Bounce {
    #[serde(rename = "type")]
    kind: String,
}

/// The header is `v1,<signature>`, with more of them, after a space, while a secret is changed.
fn is_genuine(secret: &Secret, news: &SignedNews<'_>, now: Timestamp) -> bool {
    let is_recent = news
        .at
        .parse::<i64>()
        .is_ok_and(|sent| sent.abs_diff(now.as_second()) <= TOLERANCE);
    let Some(key) = secret.reveal().strip_prefix(SECRET_START) else {
        return false;
    };
    let parts = [
        news.id.as_bytes(),
        b".",
        news.at.as_bytes(),
        b".",
        news.body,
    ];
    let signatures = news.signatures.split(' ');
    let signatures = signatures.filter_map(|one| one.strip_prefix("v1,"));
    is_recent && signed_in_base64(key, &parts, signatures)
}

/// News can come hours late, and after an answer that got lost it comes again.
fn happened(said: Option<&str>, now: Timestamp) -> Timestamp {
    let said = said.and_then(|said| said.parse::<Timestamp>().ok());
    said.map_or(now, |said| said.min(now))
}

pub fn read(
    secret: &Secret,
    news: &SignedNews<'_>,
    now: Timestamp,
) -> Result<MailNews, NotGenuine> {
    if !is_genuine(secret, news, now) {
        return Err(NotGenuine);
    }
    // It is theirs, so what we cannot read is a kind of news we do not follow.
    let Ok(Event {
        kind,
        created_at,
        data,
    }) = serde_json::from_slice(news.body)
    else {
        return Ok(MailNews::Other);
    };
    let to: Vec<Email> = data.to.iter().filter_map(|to| to.parse().ok()).collect();
    let to = Reached {
        to,
        at: happened(created_at.as_deref(), now),
    };
    // A full mailbox may have room tomorrow.
    let is_for_good = data.bounce.is_some_and(|bounce| bounce.kind == "Permanent");
    Ok(match kind.as_str() {
        "email.bounced" if is_for_good => MailNews::CameBack(to),
        // They do not even try, because it came back before, or because someone called an email
        // spam. Either way nothing arrives there.
        "email.suppressed" => MailNews::CameBack(to),
        "email.complained" => MailNews::CalledSpam(to),
        _ => MailNews::Other,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key, id and time of the example on Svix's own page. The signature was made with Python,
    /// which also gave theirs for their text.
    const SECRET: &str = "whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw";
    const ID: &str = "msg_p5jXN8AQM9LWM0D4loKWxJek";
    const AT: &str = "1614265330";
    const SIGNATURE: &str = "v1,9sV6Sa+ekXLnhUkrOCE3SJVGOcubdjGsseFXTLj8pSc=";
    const BODY: &[u8] = br#"{"test": 1}"#;

    fn hears(
        secret: &str,
        signatures: &str,
        body: &[u8],
        later: i64,
    ) -> Result<MailNews, NotGenuine> {
        let now = AT.parse::<i64>().unwrap().checked_add(later).unwrap();
        let news = SignedNews {
            id: ID,
            at: AT,
            signatures,
            body,
        };
        let secret = Secret::new(secret.to_owned());
        read(&secret, &news, Timestamp::from_second(now).unwrap())
    }

    #[test]
    fn only_what_they_signed_a_moment_ago_is_heard() {
        assert_eq!(hears(SECRET, SIGNATURE, BODY, 10), Ok(MailNews::Other));
        let two = format!("v1,AAAA v2,{} {SIGNATURE}", "x");
        assert_eq!(hears(SECRET, &two, BODY, 10), Ok(MailNews::Other));
        assert_eq!(hears(SECRET, SIGNATURE, b"{}", 10), Err(NotGenuine));
        assert_eq!(hears(SECRET, SIGNATURE, BODY, 301), Err(NotGenuine));
        assert_eq!(hears(SECRET, SIGNATURE, BODY, -301), Err(NotGenuine));
        assert_eq!(hears(SECRET, "", BODY, 10), Err(NotGenuine));
        for secret in [
            "",
            "whsec_",
            "whsec_AAAA",
            "whsec_?",
            "MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw",
        ] {
            assert_eq!(
                hears(secret, SIGNATURE, BODY, 10),
                Err(NotGenuine),
                "{secret}"
            );
        }
    }

    fn says(body: &str) -> MailNews {
        let key = "MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw";
        let parts = [ID.as_bytes(), b".", AT.as_bytes(), b".", body.as_bytes()];
        let signature = openmind_core::signed::sign_base64(key, &parts).unwrap();
        hears(SECRET, &format!("v1,{signature}"), body.as_bytes(), 0).unwrap()
    }

    #[test]
    fn a_mailbox_that_is_gone_and_a_call_for_spam_are_told_apart() {
        let sent = Timestamp::from_second(AT.parse().unwrap()).unwrap();
        let of = |at: Timestamp| Reached {
            to: vec!["ana@example.com".parse().unwrap()],
            at,
        };
        let bounced = |kind: &str| {
            says(&format!(
                r#"{{"type":"email.bounced","created_at":"2021-02-25T10:00:00.000Z","data":{{"email_id":"1","to":["ana@example.com"],
                  "bounce":{{"message":"no","type":"{kind}","subType":"General"}}}}}}"#
            ))
        };
        assert_eq!(
            bounced("Permanent"),
            MailNews::CameBack(of("2021-02-25T10:00:00Z".parse().unwrap()))
        );
        assert_eq!(bounced("Transient"), MailNews::Other);
        let said = |kind: &str| {
            says(&format!(
                r#"{{"type":"{kind}","data":{{"to":["Ana@example.com","?"]}}}}"#
            ))
        };
        assert_eq!(said("email.complained"), MailNews::CalledSpam(of(sent)));
        assert_eq!(said("email.suppressed"), MailNews::CameBack(of(sent)));
        assert_eq!(said("email.delivered"), MailNews::Other);
        assert_eq!(says("[]"), MailNews::Other);
        // Nothing happened later than now, and a time that we cannot read is now.
        for at in ["2031-01-01T00:00:00Z", "x"] {
            let body = format!(
                r#"{{"type":"email.complained","created_at":"{at}","data":{{"to":["ana@example.com"]}}}}"#
            );
            assert_eq!(says(&body), MailNews::CalledSpam(of(sent)));
        }
    }
}
