//! Webinars and meetings in a live room on our own page: when its doors open, who comes in as what,
//! and what counts as having been there.

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{Id, LiveEvent, LiveGuest, Person};
use crate::keys::{Purpose, RootKey, same};

const fn minutes(count: i64) -> SignedDuration {
    SignedDuration::from_mins(count)
}

const fn days(count: i64) -> SignedDuration {
    SignedDuration::from_hours(count.saturating_mul(24))
}

/// Guests can come in so long before the start, or as soon as the host is there.
const OPENS_BEFORE: SignedDuration = minutes(10);
/// Whoever is still there so long after the planned end is sent home.
const CLOSES_AFTER: SignedDuration = minutes(30);
/// A link says goodbye, and gives what was promised, for so long.
const LINKS_LAST: SignedDuration = days(30);
/// Then who the guests were is forgotten. The numbers stay.
const GUESTS_KEPT: SignedDuration = days(90);
/// The page of the host says so often that they are there. Later than this, they left.
const HOST_IS_HERE_FOR: SignedDuration = SignedDuration::from_secs(90);

pub const MOST_SEATS: u32 = 500;
pub const LONGEST: u32 = 240;
/// A meeting that starts at once can go on for so long.
pub const NOW_LASTS: u32 = 180;
/// So many come in through the one link of a meeting in an hour, and no more.
pub const MOST_ENTRIES: u32 = 100;
/// So many emails the host of one meeting can send from inside the room.
pub const MOST_INVITES: u32 = 50;
/// Someone who signs up again gets the link again, but not at once.
pub const LINK_AGAIN_AFTER: SignedDuration = minutes(10);
/// And no more than so often, because anyone can type the address of someone else.
pub const MOST_LINKS: u32 = 5;
const LONGEST_GUEST_NAME: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LiveKind {
    /// Each guest signs up, and has a link of their own.
    Webinar,
    /// One link for everyone, who then say their name.
    Meeting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveTimes {
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
    /// It began when it was made, so nobody waits at its door.
    pub is_at_once: bool,
}

/// How far it is, by the clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Early,
    Open,
    Over,
    /// Its links no longer say anything.
    Gone,
}

fn later(at: Timestamp, by: SignedDuration) -> Timestamp {
    at.saturating_add(by).unwrap_or(Timestamp::MAX)
}

fn sooner(at: Timestamp, by: SignedDuration) -> Timestamp {
    at.saturating_sub(by).unwrap_or(Timestamp::MIN)
}

impl LiveTimes {
    pub fn opens_at(&self) -> Timestamp {
        if self.is_at_once {
            self.starts_at
        } else {
            sooner(self.starts_at, OPENS_BEFORE)
        }
    }

    pub fn closes_at(&self) -> Timestamp {
        later(self.ends_at, CLOSES_AFTER)
    }

    pub fn links_until(&self) -> Timestamp {
        later(self.ends_at, LINKS_LAST)
    }

    pub fn guests_until(&self) -> Timestamp {
        later(self.ends_at, GUESTS_KEPT)
    }

    pub fn phase(&self, now: Timestamp) -> Phase {
        if now < self.opens_at() {
            Phase::Early
        } else if now < self.closes_at() {
            Phase::Open
        } else if now < self.links_until() {
            Phase::Over
        } else {
            Phase::Gone
        }
    }
}

/// How it stands: what staff did to it, and what the room said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveState {
    pub times: LiveTimes,
    /// When staff called it off, or ended it for everyone.
    pub stopped_at: Option<Timestamp>,
    pub host_seen_at: Option<Timestamp>,
    /// When a guest was let in last.
    pub guest_seen_at: Option<Timestamp>,
}

/// What a link of theirs is good for now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// They wait.
    Early,
    Open,
    Over,
    Gone,
    CalledOff,
}

impl LiveState {
    fn host_is_here(&self, now: Timestamp) -> bool {
        self.host_seen_at
            .is_some_and(|at| later(at, HOST_IS_HERE_FOR) > now)
    }

    /// Whether it was stopped before it began. A host who only tried the room out did not begin, but
    /// one who let guests in early, and ended it early, did.
    pub fn was_called_off(&self) -> bool {
        let Some(at) = self.stopped_at else {
            return false;
        };
        let longest = minutes(i64::from(LONGEST));
        let ran = |seen| later(seen, longest) > at;
        at < self.times.starts_at && !self.guest_seen_at.is_some_and(ran)
    }

    pub fn door(&self, role: LiveRole, now: Timestamp) -> Door {
        let phase = self.times.phase(now);
        if phase == Phase::Gone {
            return Door::Gone;
        }
        if self.stopped_at.is_some() {
            return if self.was_called_off() {
                Door::CalledOff
            } else {
                Door::Over
            };
        }
        match phase {
            // Whoever runs it looks at the room before the guests do.
            Phase::Early if role != LiveRole::Guest || self.host_is_here(now) => Door::Open,
            Phase::Early => Door::Early,
            Phase::Open => Door::Open,
            Phase::Over | Phase::Gone => Door::Over,
        }
    }

    /// Whether someone can still sign up.
    pub fn takes_guests(&self, now: Timestamp) -> bool {
        self.stopped_at.is_none() && now < self.times.ends_at
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LiveRole {
    /// On camera, and lets others speak.
    Host,
    /// Looks after the chat and the guests, without a camera.
    Helper,
    Guest,
}

/// Whose link it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkOf {
    Host(Id<Person>),
    Helper(Id<Person>),
    /// Of one guest of a webinar.
    Guest(Id<LiveGuest>),
    /// For everyone who has it.
    Invited,
}

/// What the address of the live page carries after its `#`, which no browser sends to a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveLink {
    pub event: Id<LiveEvent>,
    pub of: LinkOf,
}

impl LiveLink {
    pub fn role(&self) -> LiveRole {
        match self.of {
            LinkOf::Host(_) => LiveRole::Host,
            LinkOf::Helper(_) => LiveRole::Helper,
            LinkOf::Guest(_) | LinkOf::Invited => LiveRole::Guest,
        }
    }

    fn text(&self) -> String {
        let event = &self.event;
        match &self.of {
            LinkOf::Host(person) => format!("{event}.host.{person}"),
            LinkOf::Helper(person) => format!("{event}.helper.{person}"),
            LinkOf::Guest(guest) => format!("{event}.guest.{guest}"),
            LinkOf::Invited => format!("{event}.guest.all"),
        }
    }

    pub fn token(&self, root: &RootKey) -> String {
        let text = self.text();
        format!("{text}.{}", root.mark_text(Purpose::LiveLink, &text))
    }

    /// `None` for one that we did not make.
    pub fn read(root: &RootKey, token: &str) -> Option<Self> {
        let (text, mark) = token.rsplit_once('.')?;
        let known = root.mark_text(Purpose::LiveLink, text);
        if !same(known.as_bytes(), mark.as_bytes()) {
            return None;
        }
        let mut parts = text.splitn(3, '.');
        let event = parts.next()?.parse().ok()?;
        let of = match (parts.next()?, parts.next()?) {
            ("host", person) => LinkOf::Host(person.parse().ok()?),
            ("helper", person) => LinkOf::Helper(person.parse().ok()?),
            ("guest", "all") => LinkOf::Invited,
            ("guest", guest) => LinkOf::Guest(guest.parse().ok()?),
            _ => return None,
        };
        Some(Self { event, of })
    }
}

/// One time in the room. Two devices are two stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stay {
    pub from: Timestamp,
    /// `None` for someone who is still there.
    pub until: Option<Timestamp>,
}

/// Whole minutes that someone was there, from the planned start until the room closed or now. Several
/// stays add up, and what two devices saw at once counts once.
pub fn minutes_there(stays: &[Stay], times: &LiveTimes, now: Timestamp) -> u32 {
    let last = times.closes_at().min(now);
    let mut stays: Vec<_> = stays
        .iter()
        .map(|stay| (stay.from, stay.until.unwrap_or(last).min(last)))
        .collect();
    stays.sort_unstable();
    let mut counted = times.starts_at;
    let mut there = SignedDuration::ZERO;
    for (from, until) in stays {
        let from = from.max(counted);
        if until > from {
            there = there.saturating_add(until.duration_since(from));
            counted = until;
        }
    }
    u32::try_from(there.as_mins()).unwrap_or(0)
}

/// Emails about a webinar. Each goes to one guest once, but for the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveLetter {
    /// The link, and a file for their calendar.
    Link,
    DayBefore,
    HourBefore,
    /// It has another time now.
    Moved,
    CalledOff,
    /// What they were promised is theirs.
    Gift,
    /// They get none this time, whatever the reason.
    NoGift,
    ThankYou,
    MissedYou,
}

/// When each reminder goes to someone who signed up then. For whoever signed up shortly before, the
/// first email is reminder enough. `midnight` is when the day of the webinar begins.
pub fn reminders(
    signed_up_at: Timestamp,
    starts_at: Timestamp,
    midnight: Option<Timestamp>,
) -> Vec<(LiveLetter, Timestamp)> {
    let day = sooner(starts_at, days(1));
    let hour = sooner(starts_at, minutes(75));
    // It says "tomorrow", which is not true any more on the day itself.
    let still_tomorrow = midnight.is_none_or(|midnight| day < midnight);
    let mut wanted = Vec::new();
    if still_tomorrow && signed_up_at < sooner(starts_at, SignedDuration::from_hours(30)) {
        wanted.push((LiveLetter::DayBefore, day));
    }
    if signed_up_at < sooner(starts_at, SignedDuration::from_hours(3)) {
        wanted.push((LiveLetter::HourBefore, hour));
    }
    wanted
}

/// How a guest's wish for what was promised stands.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ClaimState {
    /// It waits until it is known how long they were there.
    Asked,
    Given,
    /// The guest hears only that there is none, and never why.
    TooShort,
    NotNew,
    HadOne,
}

impl ClaimState {
    pub fn is_settled(self) -> bool {
        self != Self::Asked
    }
}

/// What we know of someone who wants what was promised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Claimant {
    pub minutes: u32,
    /// Whether `minutes` can still grow.
    pub is_final: bool,
    /// Bought or booked something here before.
    pub is_client: bool,
    /// Got something from an earlier webinar.
    pub had_one: bool,
}

/// A yes can come early. A no waits until the record of the room is final.
pub fn settle_claim(who: Claimant, stays_for: u32, only_new: bool) -> ClaimState {
    if who.had_one {
        ClaimState::HadOne
    } else if only_new && who.is_client {
        ClaimState::NotNew
    } else if who.minutes >= stays_for {
        ClaimState::Given
    } else if who.is_final {
        ClaimState::TooShort
    } else {
        ClaimState::Asked
    }
}

/// What many languages write with a letter, and Rust does not count among the letters.
fn is_a_mark(letter: char) -> bool {
    let is_among = matches!(letter,
        // For any letter, and what joins two.
        '\u{300}'..='\u{36f}' | '\u{200c}'..='\u{200d}'
        // Hebrew, Arabic, those of India, Thai and Lao, Burmese, Khmer.
        | '\u{591}'..='\u{5c7}' | '\u{610}'..='\u{65f}' | '\u{900}'..='\u{dff}'
        | '\u{e31}'..='\u{ece}' | '\u{1000}'..='\u{109f}' | '\u{1780}'..='\u{17d3}');
    let is_a_stop = matches!(
        letter,
        '\u{964}' | '\u{965}' | '\u{970}' | '\u{104a}' | '\u{104b}'
    );
    is_among && !is_a_stop && !letter.is_numeric()
}

/// Whether this is a name and nothing else. It stands in an email that anyone can have us send to
/// anyone, so there is no room in it for a sentence or an address.
pub fn is_a_name(text: &str) -> bool {
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        let fits = match letter {
            // "J. P.", but never "example.com".
            '.' => letters.peek().is_none_or(|next| *next == ' '),
            ' ' | '-' | '\'' | '\u{2019}' => true,
            // With the marks that some languages write after a letter.
            other => other.is_alphabetic() || is_a_mark(other),
        };
        if !fits {
            return false;
        }
    }
    text.chars().count() <= LONGEST_GUEST_NAME
}

/// A short name of a studio, such as "Om", is in the names of many people.
fn is_in(studio: &str, name: &str) -> bool {
    if studio.chars().count() < 4 {
        studio == name && !studio.is_empty()
    } else {
        name.contains(studio)
    }
}

/// A name that reads as if the studio itself had it. Only our own people are called so in a room.
pub fn sounds_like_the_studio(name: &str, studios: &[&str]) -> bool {
    let plain = |text: &str| -> String {
        let letters = text.chars().filter(|letter| letter.is_alphanumeric());
        letters.flat_map(char::to_lowercase).collect()
    };
    let name_plain = plain(name);
    let is_a_role = name
        .split(|letter: char| !letter.is_alphanumeric())
        .map(str::to_lowercase)
        .any(|word| ["admin", "host", "moderator", "studio", "estudio"].contains(&&*word));
    is_a_role
        || studios
            .iter()
            .map(|studio| plain(studio))
            .any(|studio| is_in(&studio, &name_plain))
}

#[cfg(test)]
mod tests {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    use super::*;

    fn at(text: &str) -> Timestamp {
        format!("2027-01-28T{text}:00Z").parse().unwrap()
    }

    fn times() -> LiveTimes {
        LiveTimes {
            starts_at: at("19:00"),
            ends_at: at("20:00"),
            is_at_once: false,
        }
    }

    fn state() -> LiveState {
        LiveState {
            times: times(),
            stopped_at: None,
            host_seen_at: None,
            guest_seen_at: None,
        }
    }

    #[test]
    fn the_door_follows_the_clock_and_the_host() {
        let guest = |now: &str| state().door(LiveRole::Guest, at(now));
        assert_eq!(guest("18:49"), Door::Early);
        assert_eq!(guest("18:50"), Door::Open);
        assert_eq!(guest("20:29"), Door::Open);
        assert_eq!(guest("20:30"), Door::Over);
        assert_eq!(state().door(LiveRole::Host, at("10:00")), Door::Open);
        assert_eq!(state().door(LiveRole::Helper, at("10:00")), Door::Open);
        let after = |days: i64| later(at("20:00"), SignedDuration::from_hours(24 * days));
        assert_eq!(state().door(LiveRole::Host, after(29)), Door::Over);
        assert_eq!(state().door(LiveRole::Guest, after(30)), Door::Gone);
        assert_eq!(times().guests_until(), after(90));
    }

    #[test]
    fn a_host_who_is_early_lets_the_guests_in_until_they_leave() {
        let early = LiveState {
            host_seen_at: Some(at("18:20")),
            ..state()
        };
        assert_eq!(early.door(LiveRole::Guest, at("18:21")), Door::Open);
        assert_eq!(early.door(LiveRole::Guest, at("18:22")), Door::Early);
    }

    #[test]
    fn stopping_it_calls_it_off_or_ends_it() {
        let stopped = |now: &str, guest: Option<&str>| {
            let state = LiveState {
                stopped_at: Some(at(now)),
                host_seen_at: Some(at("09:00")),
                guest_seen_at: guest.map(at),
                ..state()
            };
            assert!(!state.takes_guests(at(now)));
            state.door(LiveRole::Host, at(now))
        };
        assert_eq!(stopped("12:00", None), Door::CalledOff);
        assert_eq!(stopped("18:55", Some("18:50")), Door::Over);
        assert_eq!(stopped("19:30", None), Door::Over);
        // A friend helped to try it out in the morning, and that was all.
        assert_eq!(stopped("14:00", Some("09:00")), Door::CalledOff);
        assert_eq!(stopped("12:00", Some("11:59")), Door::Over);
        assert!(state().takes_guests(at("19:59")));
        assert!(!state().takes_guests(at("20:00")));
    }

    #[test]
    fn a_name_has_no_room_for_anything_else() {
        for name in [
            "",
            "Mia",
            "J. P. O'Hara-Núñez",
            "Nin\u{303}a",
            "D\u{2019}Arcy",
            "कृष्ण",
            "สมใจ ใหม่",
        ] {
            assert!(is_a_name(name), "{name}");
        }
        let long = "a".repeat(41);
        for text in [
            "evil.example",
            "evil\u{3002}example",
            "Pay https://x",
            "Mia 2",
            "a, b",
            "a\nb",
            &long,
        ] {
            assert!(!is_a_name(text), "{text}");
        }
    }

    #[test]
    fn a_meeting_that_starts_now_has_no_wait() {
        let now = LiveTimes {
            is_at_once: true,
            ..times()
        };
        assert_eq!(now.phase(at("19:00")), Phase::Open);
        assert_eq!(now.phase(at("18:59")), Phase::Early);
    }

    #[test]
    fn a_link_is_read_only_as_it_was_made() {
        let root = |byte: u8| RootKey::read(&URL_SAFE_NO_PAD.encode([byte; 32])).unwrap();
        for of in [
            LinkOf::Host(Id::example(1)),
            LinkOf::Helper(Id::example(1)),
            LinkOf::Guest(Id::example(2)),
            LinkOf::Invited,
        ] {
            let link = LiveLink {
                event: Id::example(3),
                of,
            };
            let token = link.token(&root(1));
            assert_eq!(LiveLink::read(&root(1), &token), Some(link));
            assert_eq!(LiveLink::read(&root(2), &token), None);
            let other = token.replace(".guest.", ".host.");
            if other != token {
                assert_eq!(LiveLink::read(&root(1), &other), None);
            }
        }
        for wrong in ["", ".", "liv_1.guest.all.x"] {
            assert_eq!(LiveLink::read(&root(1), wrong), None, "{wrong}");
        }
    }

    #[test]
    fn stays_add_up_from_the_start_and_two_devices_count_once() {
        let stay = |from: &str, until: Option<&str>| Stay {
            from: at(from),
            until: until.map(at),
        };
        let there = |stays: &[Stay], now: &str| minutes_there(stays, &times(), at(now));
        let twice = [
            stay("19:20", Some("19:40")),
            stay("18:50", Some("19:10")),
            stay("19:25", Some("19:50")),
        ];
        assert_eq!(there(&twice, "21:00"), 40);
        assert_eq!(there(&[stay("19:30", None)], "19:45"), 15);
        // A tab that stays open counts until the room closes.
        assert_eq!(there(&[stay("19:30", None)], "23:00"), 60);
        assert_eq!(there(&[stay("18:50", Some("18:55"))], "21:00"), 0);
        assert_eq!(there(&[], "21:00"), 0);
    }

    #[test]
    fn whoever_signs_up_late_gets_fewer_reminders() {
        let start = at("19:00");
        let midnight = Some(at("05:00"));
        let hours = |count| sooner(start, SignedDuration::from_hours(count));
        let kinds = |signed_up| -> Vec<LiveLetter> {
            let all = reminders(signed_up, start, midnight).into_iter();
            all.map(|(letter, _)| letter).collect()
        };
        assert_eq!(
            kinds(hours(31)),
            [LiveLetter::DayBefore, LiveLetter::HourBefore]
        );
        assert_eq!(kinds(hours(29)), [LiveLetter::HourBefore]);
        assert_eq!(kinds(hours(2)), []);
    }

    #[test]
    fn a_no_waits_for_the_whole_record_and_a_yes_does_not() {
        let who = Claimant {
            minutes: 10,
            is_final: false,
            is_client: false,
            had_one: false,
        };
        assert_eq!(settle_claim(who, 30, true), ClaimState::Asked);
        let done = Claimant {
            is_final: true,
            ..who
        };
        assert_eq!(settle_claim(done, 30, true), ClaimState::TooShort);
        let stayed = Claimant { minutes: 30, ..who };
        assert_eq!(settle_claim(stayed, 30, true), ClaimState::Given);
        let client = Claimant {
            is_client: true,
            ..stayed
        };
        assert_eq!(settle_claim(client, 30, true), ClaimState::NotNew);
        assert_eq!(settle_claim(client, 30, false), ClaimState::Given);
        let again = Claimant {
            had_one: true,
            ..stayed
        };
        assert_eq!(settle_claim(again, 30, false), ClaimState::HadOne);
    }

    #[test]
    fn a_guest_cannot_speak_for_the_studio() {
        let sounds = |name| sounds_like_the_studio(name, &["Harbour Yoga", ""]);
        assert!(sounds("HARBOUR  yoga team"));
        assert!(sounds("Admin"));
        assert!(!sounds("Ana Diaz"));
        assert!(!sounds("Hosta"));
        let short = |name| sounds_like_the_studio(name, &["Om"]);
        assert!(short("OM") && !short("Tommy"));
    }
}
