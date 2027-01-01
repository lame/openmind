//! Webinars and meetings.

use jiff::civil::Date;
use jiff::civil::Time;
use openmind_core::contact::Email;
use openmind_core::locale::Locale;
use openmind_core::looks::WebAddress;
use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_core::id::{Id, LiveEvent, LiveGuest, Person, Product, Studio};
use openmind_core::online::{ClaimState, LiveKind, LiveRole, MOST_SEATS};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::sign_in::Token;
use crate::typed::{Line, Lines, Typed, Within, or_blank};
use crate::videos::NamedPerson;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LiveCopy {
    pub title: Line<1, 120>,
    /// Several lines, or empty.
    #[serde(default)]
    pub description: Lines<0, 2000>,
    /// An `https` address of something to read, which the guests of a webinar get afterwards.
    #[serde(default, deserialize_with = "or_blank")]
    pub handout: Option<Typed<WebAddress>>,
}

/// What a guest of a webinar can get who stays long enough: a pass, once in a lifetime.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LiveGift {
    pub product_id: Id<Product>,
    /// Minutes, counted from the planned start.
    pub stays_for: Within<u32, 1, 240>,
    /// Only for whoever agrees to news by email.
    pub needs_news: bool,
    /// Only for whoever never booked or bought anything here.
    pub only_new: bool,
}

/// Webinars that someone can still sign up for, the next one first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Webinars {
    pub items: Vec<WebinarShown>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WebinarShown {
    pub live_event_id: Id<LiveEvent>,
    pub studio_id: Id<Studio>,
    /// By language. Without the handout, which only guests get.
    pub copy: BTreeMap<String, LiveCopy>,
    /// The one that is spoken.
    pub language: String,
    #[schemars(with = "String")]
    pub starts_at: Timestamp,
    #[schemars(with = "String")]
    pub ends_at: Timestamp,
    pub time_zone: String,
    pub is_full: bool,
    pub gift: Option<LiveGift>,
    /// The name of the pass, by language.
    pub gift_name: BTreeMap<String, String>,
}

/// Signs a guest up. The link comes by email, and never in the answer: anyone can type an address.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SignUpForWebinar {
    pub live_event_id: Id<LiveEvent>,
    pub given_name: Line<1, 80>,
    #[serde(default)]
    pub family_name: Line<0, 80>,
    pub email: Typed<Email>,
    /// For the emails.
    pub language: Typed<Locale>,
    /// The very words they agreed to, if they ticked a box to get news by email. The box starts empty.
    #[serde(default)]
    pub news_words: Option<Line<1, 1000>>,
}

impl std::fmt::Debug for SignUpForWebinar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SignUpForWebinar(..)")
    }
}

/// It never says whether the address was there before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SignedUpForWebinar {
    pub state: SignUpState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SignUpState {
    In,
    Full,
    Over,
}

/// Opens a link of the live page.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EnterLive {
    /// What the address of the page has after its `#`.
    pub link: Token,
    /// Only for the one link of a meeting: how they want to be called.
    #[serde(default)]
    pub name: Option<String>,
}

impl std::fmt::Debug for EnterLive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EnterLive(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LiveEntryState {
    /// Not a link of ours.
    Unknown,
    Gone,
    CalledOff,
    /// They wait. The page asks again.
    Early,
    /// They say how they are called first.
    NeedsName,
    Open,
    /// The room is not ready, or the service does not answer.
    TryAgain,
    /// It takes place at another address.
    Elsewhere,
    Over,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LiveEntry {
    pub state: LiveEntryState,
    pub role: Option<LiveRole>,
    /// How they are called in the room.
    pub name: Option<String>,
    /// The name they typed can't be used.
    pub name_refused: bool,
    pub event: Option<LiveEventInfo>,
    /// Lets this one person into the room. Only when it is open.
    pub pass: Option<Token>,
    pub elsewhere: Option<String>,
    /// For the host of a meeting: the one link for everyone.
    pub invite_link: Option<Token>,
    /// They said that they can't come.
    pub cannot_come: bool,
    /// They were in the room before.
    pub came: bool,
    pub gift: Option<LiveGiftState>,
}

impl std::fmt::Debug for LiveEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LiveEntry({:?})", self.state)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LiveEventInfo {
    pub kind: LiveKind,
    pub copy: BTreeMap<String, LiveCopy>,
    pub language: String,
    pub company: String,
    #[schemars(with = "String")]
    pub starts_at: Timestamp,
    #[schemars(with = "String")]
    pub ends_at: Timestamp,
    #[schemars(with = "String")]
    pub opens_at: Timestamp,
    /// By our clock, for a phone whose own is wrong.
    #[schemars(with = "String")]
    pub now: Timestamp,
    pub time_zone: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LiveGiftState {
    /// The name of the pass, by language.
    pub name: BTreeMap<String, String>,
    pub stays_for: u32,
    pub only_new: bool,
    /// From when on they can ask for it.
    #[schemars(with = "String")]
    pub from: Timestamp,
    /// They have to agree to news by email, and have not yet.
    pub needs_news: bool,
    pub claim: GiftClaim,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GiftClaim {
    NotAsked,
    /// It is known once the room is closed.
    Asked,
    /// The email about it is on its way. It alone says how it ended.
    Told,
}

/// The page of the host says so while they are in the room, so guests can come in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SayHostIsHere {
    pub link: Token,
}

/// "I can't come": no more emails, and the seat is free.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LeaveWebinar {
    pub link: Token,
    /// `false` takes it back.
    pub cannot_come: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClaimLiveGift {
    pub link: Token,
    /// The very words they agreed to, if they ticked the box to get news by email.
    #[serde(default)]
    pub news_words: Option<Line<1, 1000>>,
}

/// The same for everyone who may ask, so it never says who is a client.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LiveGiftClaimed {
    /// They have to agree to news by email first.
    pub needs_news: bool,
}

/// The host of a meeting sends its link to someone, from inside the room.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InviteToMeeting {
    pub link: Token,
    /// It goes into this one email, and nowhere else.
    pub email: Typed<Email>,
}

impl std::fmt::Debug for InviteToMeeting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("InviteToMeeting(..)")
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LiveTrouble {
    /// Someone did not get in.
    Join,
    /// Someone lost the room.
    Drop,
    /// The service with the rooms did not answer us.
    Service,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportLiveTrouble {
    pub link: Token,
    pub what: LiveTrouble,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum LiveWhen {
    /// A meeting that is open at once.
    Now {},
    /// By the clock of the studio.
    At {
        /// Such as `2027-01-28`.
        day: Typed<Date>,
        /// Such as `19:30`.
        time: Typed<Time>,
        minutes: Within<u32, 5, 240>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LivePlan {
    /// By language. The company's own language must be there.
    pub copy: BTreeMap<String, LiveCopy>,
    /// The one that is spoken. The live captions are in it.
    pub language: Typed<Locale>,
    pub when: LiveWhen,
    /// For a webinar, and only for one.
    #[serde(default)]
    pub seats: Option<Within<u32, 1, { MOST_SEATS }>>,
    /// Who is on camera, someone from the team. A meeting without one has the person who made it.
    #[serde(default)]
    pub host_id: Option<Id<Person>>,
    /// If our own room can't be used: the `https` address of another. Every link then leads there.
    #[serde(default, deserialize_with = "or_blank")]
    pub elsewhere: Option<Typed<WebAddress>>,
    /// Only for a webinar.
    #[serde(default)]
    pub gift: Option<LiveGift>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanLive {
    pub studio_id: Id<Studio>,
    pub kind: LiveKind,
    pub plan: LivePlan,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LivePlanned {
    pub live_event_id: Id<LiveEvent>,
}

/// Guests hear by email when it has another time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeLive {
    pub studio_id: Id<Studio>,
    pub live_event_id: Id<LiveEvent>,
    pub plan: LivePlan,
    pub version: u32,
}

/// Calls it off, or ends it for everyone who is in the room.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StopLive {
    pub studio_id: Id<Studio>,
    pub live_event_id: Id<LiveEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OfficeLive {
    /// Whether an account with live rooms is set up here.
    pub is_set_up: bool,
    /// The newest first.
    pub items: Vec<OfficeLiveEvent>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LiveStanding {
    Planned,
    /// Guests can be in it.
    Open,
    Over,
    CalledOff,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OfficeLiveEvent {
    pub live_event_id: Id<LiveEvent>,
    pub kind: LiveKind,
    pub standing: LiveStanding,
    pub copy: BTreeMap<String, LiveCopy>,
    pub language: String,
    #[schemars(with = "String")]
    pub starts_at: Timestamp,
    #[schemars(with = "String")]
    pub ends_at: Timestamp,
    pub is_at_once: bool,
    pub seats: Option<u32>,
    pub host: Option<NamedPerson>,
    pub elsewhere: Option<String>,
    pub gift: Option<LiveGift>,
    pub has_room: bool,
    /// How often something went wrong, by its kind.
    pub troubles: BTreeMap<LiveTrouble, u32>,
    /// While it is not over: the links that whoever asks can use or pass on.
    pub links: Option<LiveLinks>,
    /// The numbers of a webinar.
    pub totals: Option<LiveTotals>,
    pub version: u32,
}

impl std::fmt::Debug for OfficeLiveEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OfficeLiveEvent({})", self.live_event_id)
    }
}

/// Each lets whoever has it into the room.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LiveLinks {
    /// Of whoever asks, on camera.
    pub host: Token,
    /// Of whoever asks, to look after the chat and the guests of a webinar.
    pub helper: Option<Token>,
    /// Of a meeting, for everyone.
    pub invite: Option<Token>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LiveTotals {
    pub signed_up: u32,
    /// Those who said later that they can't.
    pub cannot_come: u32,
    pub said_yes_to_news: u32,
    /// Empty until it is known.
    pub came: Option<u32>,
    /// Half of those who came stayed so many minutes or more.
    pub half_stayed: Option<u32>,
    pub claims: BTreeMap<ClaimState, u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LiveGuests {
    pub items: Vec<LiveGuestInfo>,
    /// On this day they are deleted. The numbers stay.
    #[schemars(with = "String")]
    pub kept_until: Timestamp,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LiveGuestInfo {
    pub live_guest_id: Id<LiveGuest>,
    /// Their record here, if they have one.
    pub person_id: Option<Id<Person>>,
    pub name: String,
    pub email: String,
    pub language: String,
    #[schemars(with = "String")]
    pub signed_up_at: Timestamp,
    pub cannot_come: bool,
    pub said_yes_to_news: bool,
    pub opened: bool,
    pub minutes: Option<u32>,
    pub claim: Option<ClaimState>,
}

impl std::fmt::Debug for LiveGuestInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LiveGuestInfo({})", self.live_guest_id)
    }
}
