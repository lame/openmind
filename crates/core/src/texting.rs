//! Text messages, sent through the studio's own account at Twilio. An email always goes as well, so a
//! text that waits, or does not go at all, takes no news from anyone.

use std::fmt;
use std::str::FromStr;

use jiff::Timestamp;
use jiff::civil::{Date, Time, time};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{Id, Merchant};
use crate::keys::{Purpose, RootKey, same};
use crate::looks::OtherForm;
use crate::secret::Secret;
use crate::zone::Zone;

const QUIET_FROM: Time = time(21, 0, 0, 0);
const QUIET_UNTIL: Time = time(8, 0, 0, 0);
/// Whoever comes to a class before then, that morning, is up early or wants to know before they go to bed.
const EARLY: Time = time(10, 0, 0, 0);

/// What a text is about, as far as it decides when it may go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Matter {
    /// `None` for what is about no class.
    pub starts_at: Option<Timestamp>,
    pub is_called_off: bool,
}

impl Matter {
    /// Whether the morning of that day is too late for it.
    fn is_urgent(self, day: Date, zone: &Zone) -> bool {
        self.starts_at.is_some_and(|at| {
            let starts = (zone.day(at), zone.time(at));
            starts < (day, EARLY) || (self.is_called_off && starts.0 == day)
        })
    }
}

/// When a text may go out: now, or at the end of the night. Always by the clock of the studio.
pub fn text_at(now: Timestamp, matter: Matter, zone: &Zone) -> Timestamp {
    let clock = zone.time(now);
    if (QUIET_UNTIL..QUIET_FROM).contains(&clock) {
        return now;
    }
    let today = zone.day(now);
    let morning = if clock < QUIET_UNTIL {
        Some(today)
    } else {
        today.tomorrow().ok()
    };
    let morning = morning.filter(|day| !matter.is_urgent(*day, zone));
    let morning = morning.and_then(|day| zone.end_at(day, QUIET_UNTIL));
    morning.unwrap_or(now).max(now)
}

/// What fits in one part of a text, alone and with others, in the alphabet of phones.
const PLAIN: (usize, usize) = (160, 153);
/// The same once a single letter is not in it.
const ANY: (usize, usize) = (70, 67);

const ALPHABET: &str = "@£$¥èéùìòÇ\nØø\rÅåΔ_ΦΓΛΩΠΨΣΘΞÆæßÉ !\"#¤%&'()*+,-./0123456789:;<=>?¡ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÑÜ§¿abcdefghijklmnopqrstuvwxyzäöñüà";
/// Each of these takes the room of two.
const TWICE: &str = "^{}\\[~]|€\u{c}";

/// How many parts the network makes of it. Each part costs as much as a text.
pub fn parts(text: &str) -> u32 {
    let mut letters = 0_usize;
    let mut is_plain = true;
    for letter in text.chars() {
        let room = if TWICE.contains(letter) { 2 } else { 1 };
        is_plain = is_plain && (room == 2 || ALPHABET.contains(letter));
        letters = letters.saturating_add(room);
    }
    let (room, (alone, joined)) = if is_plain {
        (letters, PLAIN)
    } else {
        (text.encode_utf16().count(), ANY)
    };
    let parts = if room <= alone {
        1
    } else {
        room.div_ceil(joined)
    };
    u32::try_from(parts).unwrap_or(u32::MAX)
}

/// How far the studio is with registering at the phone companies of the United States. They stop texts
/// from local numbers of whoever did not. Free-phone and short numbers are registered elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Registration {
    None,
    Waiting,
    Approved,
    Refused,
    /// It could not be read.
    Unknown,
}

impl Registration {
    /// From the word that Twilio uses. One we do not know is no yes.
    pub fn read(word: Option<&str>) -> Self {
        match word {
            None => Self::None,
            Some("VERIFIED") => Self::Approved,
            Some("FAILED") => Self::Refused,
            Some(_) => Self::Waiting,
        }
    }
}

/// What the studio's account at Twilio is opened with.
#[derive(Clone, PartialEq, Eq)]
pub struct TextKeys {
    /// `AC…`: the account.
    pub account: String,
    /// `SK…`: the name of a key that can be taken back on its own.
    pub key: String,
    pub secret: Secret,
    /// `MG…`: the service there that holds the numbers texts come from.
    pub service: String,
}

impl fmt::Debug for TextKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TextKeys(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrongTextKeys {
    Account,
    Key,
    Secret,
    Service,
}

/// How many parts a month there are at first. The studio pays for each, so it starts low.
pub const USUAL_PARTS: u32 = 1_000;
pub const MOST_PARTS: u32 = 50_000;

/// What a text says, as it is counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextKind {
    /// The first one, with the way to end them.
    Welcome,
    PlaceOffered,
    CalledOff,
    Moved,
    Reminder,
    /// Whether they can give a class for someone else.
    SubstituteAsked,
}

/// What became of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextState {
    Sending,
    Sent,
    /// It cost nothing.
    Refused,
    /// The answer was lost. It is not sent again, because twice is worse than never: there is an
    /// email too.
    Unknown,
}

macro_rules! sids {
    ($($(#[$about:meta])* $name:ident: $letters:literal;)*) => {
        $($(#[$about])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $name(String);

        impl FromStr for $name {
            type Err = OtherForm;

            fn from_str(text: &str) -> Result<Self, OtherForm> {
                sid(text, $letters).map(Self).ok_or(OtherForm)
            }
        })*
    };
}

sids! {
    /// An account at Twilio.
    AccountSid: "AC";
    /// The name of a key of such an account.
    KeySid: "SK";
    /// A service there that holds numbers.
    ServiceSid: "MG";
}

/// Two letters, then 32 digits in base 16.
fn sid(text: &str, kind: &str) -> Option<String> {
    let rest = text.strip_prefix(kind)?;
    let fits = rest.len() == 32 && rest.bytes().all(|byte| byte.is_ascii_hexdigit());
    fits.then(|| text.to_owned())
}

impl TextKeys {
    pub fn read(
        account: &str,
        (key, secret): (&str, &Secret),
        service: &str,
    ) -> Result<Self, WrongTextKeys> {
        let secret = secret.reveal().trim();
        let is_plain = secret.bytes().all(|byte| byte.is_ascii_alphanumeric());
        let account = sid(account.trim(), "AC").ok_or(WrongTextKeys::Account)?;
        let key = sid(key.trim(), "SK").ok_or(WrongTextKeys::Key)?;
        if !is_plain || !(16..=128).contains(&secret.len()) {
            return Err(WrongTextKeys::Secret);
        }
        Ok(Self {
            account,
            key,
            secret: Secret::new(secret.to_owned()),
            service: sid(service.trim(), "MG").ok_or(WrongTextKeys::Service)?,
        })
    }
}

fn mark(root: &RootKey, merchant: &Id<Merchant>) -> String {
    root.mark_text(Purpose::IncomingTexts, merchant.as_str())
}

/// The last part of the address where Twilio brings what people answer. Nobody else can guess it, and
/// it says whose texts they are.
pub fn answers_at(root: &RootKey, merchant: &Id<Merchant>) -> String {
    format!("{}.{}", merchant.as_str(), mark(root, merchant))
}

pub fn read_answers_at(root: &RootKey, name: &str) -> Option<Id<Merchant>> {
    let (merchant, given) = name.split_once('.')?;
    let merchant: Id<Merchant> = merchant.parse().ok()?;
    same(mark(root, &merchant).as_bytes(), given.as_bytes()).then_some(merchant)
}

/// The words that Twilio and the phone companies take for a no, and those a person here may write.
const STOP: [&str; 12] = [
    "STOP",
    "STOPALL",
    "STOP ALL",
    "UNSUBSCRIBE",
    "CANCEL",
    "END",
    "QUIT",
    "REVOKE",
    "OPTOUT",
    "ALTO",
    "PARAR",
    "BAJA",
];

/// Whether they want no more. It has to be the whole answer, because "cancel my class" is about the
/// class.
pub fn says_stop(answer: &str) -> bool {
    let plain = answer.trim_matches(|letter: char| !letter.is_alphanumeric());
    STOP.contains(&plain.to_uppercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::Id;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn goes(now: &str, starts: &str, is_called_off: bool) -> String {
        let zone: Zone = "America/New_York".parse().unwrap();
        let matter = Matter {
            starts_at: Some(at(starts)),
            is_called_off,
        };
        text_at(at(now), matter, &zone).to_string()
    }

    #[test]
    fn nobody_gets_a_text_at_night() {
        let evening_class = "2027-01-09T23:00:00Z";
        // 8:59 PM, 9 PM, 11 PM, 7:59 AM and 8 AM in New York.
        for (now, then) in [
            ("2027-01-08T01:59:00Z", "2027-01-08T01:59:00Z"),
            ("2027-01-08T02:00:00Z", "2027-01-08T13:00:00Z"),
            ("2027-01-08T04:00:00Z", "2027-01-08T13:00:00Z"),
            ("2027-01-08T12:59:00Z", "2027-01-08T13:00:00Z"),
            ("2027-01-08T13:00:00Z", "2027-01-08T13:00:00Z"),
        ] {
            assert_eq!(goes(now, evening_class, false), then, "{now}");
        }
    }

    #[test]
    fn an_early_class_and_one_that_is_cancelled_do_not_wait() {
        let night = "2027-01-08T04:00:00Z";
        // 9:59 AM and 10 AM.
        assert_eq!(goes(night, "2027-01-08T14:59:00Z", false), night);
        assert_ne!(goes(night, "2027-01-08T15:00:00Z", false), night);
        assert_eq!(goes(night, "2027-01-08T23:00:00Z", true), night);
        // One that is still tonight.
        let evening = "2027-01-08T02:30:00Z";
        assert_eq!(goes(evening, "2027-01-08T03:30:00Z", false), evening);
    }

    #[test]
    fn what_is_days_away_can_wait_for_the_morning() {
        let night = "2027-01-08T07:00:00Z";
        let morning = "2027-01-08T13:00:00Z";
        for (starts, is_called_off) in [
            ("2027-01-18T14:45:00Z", false),
            ("2027-01-09T14:45:00Z", false),
            ("2027-01-09T14:45:00Z", true),
        ] {
            assert_eq!(goes(night, starts, is_called_off), morning, "{starts}");
        }
    }

    #[test]
    fn the_night_in_which_the_clocks_change_ends_at_eight_too() {
        let then = goes("2027-03-14T03:00:00Z", "2027-03-14T22:00:00Z", false);
        assert_eq!(then, "2027-03-14T12:00:00Z");
    }

    #[test]
    fn a_text_is_counted_as_the_network_does() {
        let plain = |count| "a".repeat(count);
        for (text, count) in [
            (String::new(), 1),
            (plain(160), 1),
            (plain(161), 2),
            (plain(306), 2),
            (plain(307), 3),
            // Of these each takes the room of two.
            ("€".repeat(80), 1),
            ("€".repeat(81), 2),
            // An accent that is not in the alphabet of phones makes them all wider.
            (format!("{}í", plain(69)), 1),
            (format!("{}í", plain(70)), 2),
            ("ñé¿¡".repeat(40), 1),
        ] {
            assert_eq!(parts(&text), count, "{text}");
        }
    }

    #[test]
    fn only_a_whole_answer_stops_them() {
        for yes in [
            "stop",
            " STOP. ",
            "Stop all",
            "unsubscribe",
            "Baja!",
            "«ALTO»",
        ] {
            assert!(says_stop(yes), "{yes}");
        }
        for no in [
            "",
            "cancel my class",
            "don't stop",
            "end of the street",
            "yes",
        ] {
            assert!(!says_stop(no), "{no}");
        }
    }

    #[test]
    fn keys_are_told_apart_by_their_first_letters() {
        let of = |kind: &str| format!("{kind}{}", "0a".repeat(16));
        let secret = Secret::new("s3cret".repeat(4));
        let (account, key, service) = (of("AC"), of("SK"), of("MG"));
        let read = |account: &str, key: &str, service: &str| {
            TextKeys::read(account, (key, &secret), service).map(|keys| keys.account)
        };
        assert_eq!(
            read(&format!(" {account} "), &key, &service),
            Ok(account.clone())
        );
        assert_eq!(read(&key, &key, &service), Err(WrongTextKeys::Account));
        assert_eq!(read(&account, &account, &service), Err(WrongTextKeys::Key));
        assert_eq!(read(&account, &key, "MG12"), Err(WrongTextKeys::Service));
        let short = Secret::new("a b".to_owned());
        let wrong = TextKeys::read(&account, (&key, &short), &service);
        assert_eq!(wrong.err(), Some(WrongTextKeys::Secret));
    }

    #[test]
    fn the_address_for_answers_cannot_be_guessed_from_another() {
        let root = RootKey::read("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA").unwrap();
        let one: Id<Merchant> = Id::example(1);
        let other: Id<Merchant> = Id::example(2);
        let name = answers_at(&root, &one);
        assert_eq!(read_answers_at(&root, &name), Some(one));
        let (_, mark) = name.split_once('.').unwrap();
        let guess = format!("{}.{mark}", other.as_str());
        assert_eq!(read_answers_at(&root, &guess), None);
    }

    #[test]
    fn a_word_we_do_not_know_is_no_approval() {
        for (word, is) in [
            (None, Registration::None),
            (Some("VERIFIED"), Registration::Approved),
            (Some("FAILED"), Registration::Refused),
            (Some("PENDING"), Registration::Waiting),
            (Some("IN_PROGRESS"), Registration::Waiting),
            (Some("SOMETHING_NEW"), Registration::Waiting),
        ] {
            assert_eq!(Registration::read(word), is);
        }
    }
}
