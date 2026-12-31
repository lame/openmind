//! What one instance tells the next about a request that it passed on, and how the two show that
//! they have the same root key.

use std::fmt;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jiff::{SignedDuration, Timestamp};

use crate::keys::{Purpose, RootKey, same};
use crate::sign_in::after;

use super::ticket::is_good_origin;

const START: &str = "openmind-passed-1.";
const QUESTION_START: &str = "openmind-move-other-1.";
const MARK_LASTS: SignedDuration = SignedDuration::from_mins(5);
/// A mark may come from a clock that is a minute ahead of ours.
const MARK_MAY_LEAD: SignedDuration = SignedDuration::from_secs(60);
const QUESTION_BYTES: usize = 32;

/// Not a mark that this root key made for this request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotPassedOn;

impl fmt::Display for NotPassedOn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a mark of a passed request")
    }
}

impl std::error::Error for NotPassedOn {}

/// Who passed a request on, and how many times it has been passed on already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassedOn {
    pub network: String,
    /// 1 to 3.
    pub times: u8,
}

fn message(network: &str, times: u8, method: &str, path: &str, at: Timestamp) -> String {
    format!(
        "openmind-passed-1\n{network}\n{times}\n{method}\n{path}\n{}",
        at.as_millisecond()
    )
}

impl PassedOn {
    /// The header that goes along with the passed request.
    pub fn mark(&self, root: &RootKey, method: &str, path: &str, at: Timestamp) -> String {
        let hidden = message(&self.network, self.times, method, path, at);
        let mark = root.mark(Purpose::PassedOn, &hidden);
        format!(
            "{START}{}.{}.{}.{}",
            URL_SAFE_NO_PAD.encode(self.network.as_bytes()),
            self.times,
            at.as_millisecond(),
            URL_SAFE_NO_PAD.encode(mark)
        )
    }

    /// Reads the header of this method and path, no older than five minutes.
    pub fn read(
        root: &RootKey,
        method: &str,
        path: &str,
        header: &str,
        now: Timestamp,
    ) -> Result<Self, NotPassedOn> {
        let body = header.strip_prefix(START).ok_or(NotPassedOn)?;
        let mut parts = body.split('.');
        let network = parts.next().ok_or(NotPassedOn)?;
        let times = parts.next().ok_or(NotPassedOn)?;
        let at = parts.next().ok_or(NotPassedOn)?;
        let mark = parts.next().ok_or(NotPassedOn)?;
        if parts.next().is_some() {
            return Err(NotPassedOn);
        }
        let network = URL_SAFE_NO_PAD
            .decode(network)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .filter(|text| !text.is_empty())
            .ok_or(NotPassedOn)?;
        let times = times.parse::<u8>().map_err(|_| NotPassedOn)?;
        if !(1..=3).contains(&times) {
            return Err(NotPassedOn);
        }
        let at_ms = at.parse::<i64>().map_err(|_| NotPassedOn)?;
        let at = Timestamp::from_millisecond(at_ms).map_err(|_| NotPassedOn)?;
        if at > after(now, MARK_MAY_LEAD) || now > after(at, MARK_LASTS) {
            return Err(NotPassedOn);
        }
        let hidden = message(&network, times, method, path, at);
        let expected = URL_SAFE_NO_PAD.encode(root.mark(Purpose::PassedOn, &hidden));
        if !same(expected.as_bytes(), mark.as_bytes()) {
            return Err(NotPassedOn);
        }
        Ok(Self { network, times })
    }
}

/// What one side asks the other, to see that both have the same root key: 32 random bytes and the
/// two origins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub bytes: [u8; QUESTION_BYTES],
    pub one: String,
    pub two: String,
}

impl Question {
    pub fn new(bytes: [u8; QUESTION_BYTES], one: String, two: String) -> Self {
        Self { bytes, one, two }
    }

    pub fn text(&self) -> String {
        format!(
            "{QUESTION_START}{}.{}.{}",
            URL_SAFE_NO_PAD.encode(self.bytes),
            self.one,
            self.two
        )
    }

    /// Strict: only the one form that [`Self::text`] writes is read.
    pub fn read(text: &str) -> Result<Self, NotPassedOn> {
        let body = text.strip_prefix(QUESTION_START).ok_or(NotPassedOn)?;
        let (bytes, origins) = body.split_once('.').ok_or(NotPassedOn)?;
        let decoded = URL_SAFE_NO_PAD.decode(bytes).map_err(|_| NotPassedOn)?;
        if URL_SAFE_NO_PAD.encode(&decoded) != bytes {
            return Err(NotPassedOn);
        }
        let bytes =
            <[u8; QUESTION_BYTES]>::try_from(decoded.as_slice()).map_err(|_| NotPassedOn)?;
        let split = origins
            .char_indices()
            .filter(|(_, letter)| *letter == '.')
            .find_map(|(at, _)| {
                let (one, two) = origins.split_at(at);
                let two = two.strip_prefix('.')?;
                (is_good_origin(one) && is_good_origin(two)).then_some((one, two))
            })
            .ok_or(NotPassedOn)?;
        Ok(Self {
            bytes,
            one: split.0.to_owned(),
            two: split.1.to_owned(),
        })
    }
}

fn other_text(question: &Question, by: &str, stands: &str) -> String {
    format!("{}\n{by}\n{stands}", question.text())
}

/// The answer that shows this side has the same root key, says who answers and how it stands.
pub fn prove_other(root: &RootKey, question: &Question, by: &str, stands: &str) -> String {
    let mark = root.mark(Purpose::MoveOther, &other_text(question, by, stands));
    URL_SAFE_NO_PAD.encode(mark)
}

/// Whether the other side's answer fits the question, the address that was asked, what it said
/// it stands as, and the root key.
pub fn check_other(
    root: &RootKey,
    question: &Question,
    by: &str,
    stands: &str,
    proof: &str,
) -> bool {
    let expected = prove_other(root, question, by, stands);
    same(expected.as_bytes(), proof.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(byte: u8) -> RootKey {
        RootKey::read(&URL_SAFE_NO_PAD.encode([byte; 32])).unwrap()
    }

    fn now() -> Timestamp {
        "2027-01-05T14:00:00Z".parse().unwrap()
    }

    fn passed_on() -> PassedOn {
        PassedOn {
            network: "203.0.113.7".to_owned(),
            times: 1,
        }
    }

    #[test]
    fn a_mark_fits_only_its_request_and_its_five_minutes() {
        let key = root(1);
        let at = now();
        let mark = passed_on().mark(&key, "GET", "/api/v1/schedule", at);
        assert_eq!(
            PassedOn::read(&key, "GET", "/api/v1/schedule", &mark, at),
            Ok(passed_on())
        );
        let five = after(at, MARK_LASTS);
        assert_eq!(
            PassedOn::read(&key, "GET", "/api/v1/schedule", &mark, five),
            Ok(passed_on())
        );
        let later = after(at, SignedDuration::from_secs(301));
        assert!(
            PassedOn::read(
                &key,
                "GET",
                "/api/v1/schedule",
                &mark,
                after(at, SignedDuration::from_secs(1))
            )
            .is_ok()
        );
        for (other, method, path, when) in [
            (root(2), "GET", "/api/v1/schedule", at),
            (root(1), "POST", "/api/v1/schedule", at),
            (root(1), "GET", "/api/v1/other", at),
            (root(1), "GET", "/api/v1/schedule", later),
        ] {
            assert_eq!(
                PassedOn::read(&other, method, path, &mark, when),
                Err(NotPassedOn)
            );
        }
        for wrong in ["", "openmind-passed-2.x", &format!("{mark}x"), "a.b.c"] {
            assert_eq!(
                PassedOn::read(&key, "GET", "/api/v1/schedule", wrong, at),
                Err(NotPassedOn)
            );
        }
    }

    #[test]
    fn a_mark_has_one_to_three_hops() {
        let key = root(1);
        let at = now();
        for times in 1..=3 {
            let one = PassedOn {
                network: "198.51.100.2".to_owned(),
                times,
            };
            let mark = one.mark(&key, "POST", "/hooks/stripe", at);
            assert_eq!(
                PassedOn::read(&key, "POST", "/hooks/stripe", &mark, at),
                Ok(one)
            );
        }
        for times in [0, 4] {
            let one = PassedOn {
                network: "198.51.100.2".to_owned(),
                times,
            };
            let mark = one.mark(&key, "POST", "/hooks/stripe", at);
            assert_eq!(
                PassedOn::read(&key, "POST", "/hooks/stripe", &mark, at),
                Err(NotPassedOn)
            );
        }
    }

    #[test]
    fn one_side_proves_the_same_root_key_without_showing_it() {
        let question = Question::new(
            [4; QUESTION_BYTES],
            "https://old.example.com".to_owned(),
            "https://new.example.com".to_owned(),
        );
        let proof = prove_other(&root(1), &question, "https://old.example.com", "shut");
        assert!(check_other(
            &root(1),
            &question,
            "https://old.example.com",
            "shut",
            &proof
        ));
        assert!(!proof.contains(&URL_SAFE_NO_PAD.encode([1; 32])));
        assert!(!check_other(
            &root(2),
            &question,
            "https://old.example.com",
            "shut",
            &proof
        ));
        let other = Question::new(
            [5; QUESTION_BYTES],
            "https://old.example.com".to_owned(),
            "https://new.example.com".to_owned(),
        );
        assert!(!check_other(
            &root(1),
            &other,
            "https://old.example.com",
            "shut",
            &proof
        ));
        assert!(!check_other(
            &root(1),
            &question,
            "https://old.example.com",
            "shut",
            "nope"
        ));
    }

    #[test]
    fn a_proof_is_refused_by_the_side_whose_question_was_sent_back_and_for_another_stand() {
        let key = root(1);
        let question = Question::new(
            [4; QUESTION_BYTES],
            "https://old.example.com".to_owned(),
            "https://new.example.com".to_owned(),
        );
        let own = prove_other(&key, &question, "https://old.example.com", "works");
        assert!(!check_other(
            &key,
            &question,
            "https://new.example.com",
            "works",
            &own
        ));
        let changed = prove_other(&key, &question, "https://new.example.com", "arrived");
        assert!(!check_other(
            &key,
            &question,
            "https://new.example.com",
            "works",
            &changed
        ));
        assert!(!check_other(
            &key,
            &question,
            "https://new.example.com",
            "shut",
            &changed
        ));
    }

    #[test]
    fn a_mark_from_a_clock_sixty_seconds_ahead_is_taken_and_sixty_one_is_not() {
        let key = root(1);
        let at = now();
        let mark = passed_on().mark(&key, "GET", "/api/v1/schedule", at);
        let behind = after(at, SignedDuration::from_secs(-60));
        assert_eq!(
            PassedOn::read(&key, "GET", "/api/v1/schedule", &mark, behind),
            Ok(passed_on())
        );
        let earlier = after(at, SignedDuration::from_secs(-61));
        assert_eq!(
            PassedOn::read(&key, "GET", "/api/v1/schedule", &mark, earlier),
            Err(NotPassedOn)
        );
    }
}
