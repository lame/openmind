//! Emails that send themselves: what each is for, and when it is due to one client.
//!
//! Many clients are pregnant, have a newborn or have lost a pregnancy. So nothing here guesses why
//! someone comes or stays away, and nobody is asked twice.

use std::ops::RangeInclusive;

use jiff::civil::{Date, time};
use jiff::{Span, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::consent::ConsentState;
use crate::id::{AutoEmail, Id, Pass, Person, Product};
use crate::keys::{Purpose, RootKey, same};
use crate::zone::Zone;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Occasion {
    /// Some days after someone came for the first time.
    FirstVisit,
    /// Someone has not come for some days, and has nothing booked.
    StayedAway,
    /// Someone has not come for long, and nothing is booked: come back for free.
    FreeClass,
    /// The last pass that someone can use ends in some days.
    PassEndsSoon,
    /// The same once more, shortly before.
    PassEndsLast,
    /// Someone has come so many times lately: bring a friend.
    BringFriend,
    /// Someone has come so many times lately: tell others about us.
    Review,
}

/// Nobody gets two of these emails in fewer days.
pub const DAYS_BETWEEN: i32 = 3;
/// What "lately" means.
pub const LATELY: i32 = 60;
/// Whoever was asked for a friend or a review, or got a free class, is written to about it again after
/// a year at the earliest.
const DAYS_TO_ASK_AGAIN: i32 = 365;

impl Occasion {
    /// The most pressing one first, for someone with several.
    pub const ALL: [Self; 7] = [
        Self::PassEndsLast,
        Self::PassEndsSoon,
        Self::FirstVisit,
        Self::FreeClass,
        Self::StayedAway,
        Self::Review,
        Self::BringFriend,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::FirstVisit => "first_visit",
            Self::StayedAway => "stayed_away",
            Self::FreeClass => "free_class",
            Self::PassEndsSoon => "pass_ends_soon",
            Self::PassEndsLast => "pass_ends_last",
            Self::BringFriend => "bring_friend",
            Self::Review => "review",
        }
    }

    /// Whether it wants something of its reader, so that only a yes to news and offers will do. The
    /// others tell people of what they have or did, and go to everyone who has not said no.
    pub fn needs_a_yes(self) -> bool {
        match self {
            Self::StayedAway | Self::FreeClass | Self::BringFriend | Self::Review => true,
            Self::FirstVisit | Self::PassEndsSoon | Self::PassEndsLast => false,
        }
    }

    pub fn is_of_a_pass(self) -> bool {
        matches!(self, Self::PassEndsSoon | Self::PassEndsLast)
    }

    /// Whether it asks someone to come back, which people can stop on its own.
    pub fn misses_them(self) -> bool {
        matches!(self, Self::StayedAway | Self::FreeClass)
    }

    /// Whether its reader can be given answers to choose from.
    pub fn asks(self) -> bool {
        matches!(self, Self::FirstVisit | Self::StayedAway)
    }

    /// Whether it can offer this.
    pub fn can_offer(self, offer: &AutoOffer) -> bool {
        match offer {
            AutoOffer::FreeClass { .. } => self == Self::FreeClass,
            AutoOffer::MoreDays { days } => self.is_of_a_pass() && MORE_DAYS.contains(days),
        }
    }

    /// What a studio can choose: days, or visits where it is about how often someone comes.
    pub fn numbers(self) -> RangeInclusive<u16> {
        match self {
            Self::FirstVisit => 1..=7,
            Self::StayedAway => 7..=365,
            Self::FreeClass => 30..=365,
            Self::PassEndsSoon | Self::PassEndsLast => 1..=90,
            Self::BringFriend | Self::Review => 2..=60,
        }
    }

    /// Until the studio chooses another.
    pub fn usual_number(self) -> u16 {
        match self {
            Self::FirstVisit => 1,
            Self::StayedAway | Self::PassEndsSoon => 21,
            Self::FreeClass => 90,
            Self::PassEndsLast => 7,
            Self::BringFriend => 8,
            Self::Review => 5,
        }
    }

    /// On how many days it can still go out. A studio that turns one on does not write to everyone
    /// who stayed away in the last ten years, and news of a first visit is stale after some days.
    pub fn stays_due(self) -> i32 {
        match self {
            Self::FirstVisit => 3,
            Self::StayedAway | Self::FreeClass => 14,
            Self::PassEndsSoon | Self::PassEndsLast => 5,
            Self::BringFriend | Self::Review => 1,
        }
    }
}

/// What its reader can take on the page behind it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum AutoOffer {
    /// A visit or a pack for nothing.
    FreeClass { product_id: Id<Product> },
    /// The pass it is about lasts so many days longer.
    MoreDays { days: u16 },
}

/// By how many days a pass can last longer.
pub const MORE_DAYS: RangeInclusive<u16> = 1..=90;
/// For so many days from when it was planned, a free class can be taken.
const OFFER_LASTS: i32 = 30;
/// And an answer can be given or changed.
const ANSWER_LASTS: i32 = 90;

/// The last day on which its free class can be taken.
pub fn offer_until(on: Date) -> Date {
    days_from(on, OFFER_LASTS)
}

pub fn can_answer(on: Date, today: Date) -> bool {
    today <= days_from(on, ANSWER_LASTS)
}

/// What the link to the page behind an email carries. It says which email it is, so no answer is ever
/// in a link.
pub fn page_token(root: &RootKey, id: &Id<AutoEmail>) -> String {
    format!("{}.{}", id.as_str(), page_mark(root, id))
}

fn page_mark(root: &RootKey, id: &Id<AutoEmail>) -> String {
    root.mark_text(Purpose::AutoEmailPage, id.as_str())
}

pub fn read_page_token(root: &RootKey, token: &str) -> Option<Id<AutoEmail>> {
    let (id, given) = token.split_once('.')?;
    let id: Id<AutoEmail> = id.parse().ok()?;
    same(page_mark(root, &id).as_bytes(), given.as_bytes()).then_some(id)
}

/// How someone has come to the company's studios so far, by the days there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visits {
    /// `None` while it is not sure that they came, and for someone who came before the move.
    pub first_on: Option<Date>,
    pub last_on: Date,
    /// In the last [`LATELY`] days.
    pub lately: u32,
}

/// The last pass that someone can use, if the end of all they have is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastPass {
    pub pass: Id<Pass>,
    pub begins_on: Date,
    pub ends_on: Date,
    /// `None`: without a limit.
    pub visits_left: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientFacts {
    pub visits: Option<Visits>,
    /// Booked, or in line for a place.
    pub comes_again: bool,
    /// `None` also for someone with a membership.
    pub pass: Option<LastPass>,
    pub said: ConsentState,
    pub no_we_miss_you: bool,
}

/// One that went out to them, or is about to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Had {
    pub occasion: Occasion,
    pub pass: Option<Id<Pass>>,
    pub on: Date,
}

/// When someone asks what is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AskedOn {
    pub today: Date,
    /// What happened before the studio moved here is no reason to write.
    pub live_on: Date,
    /// How many days before today count too, to see what would have gone out.
    pub back: i32,
}

/// So many days later, or earlier. Dates end, so it stops there.
pub fn days_from(day: Date, days: i32) -> Date {
    let latest = if days < 0 { Date::MIN } else { Date::MAX };
    let moved = Span::new()
        .try_days(days)
        .and_then(|span| day.checked_add(span));
    moved.unwrap_or(latest)
}

impl AskedOn {
    /// Whether something that is due from a day on still is.
    fn is_in_time(self, from: Date, stays: i32) -> bool {
        let over = days_from(from, stays.saturating_add(self.back));
        from <= self.today && self.today < over
    }
}

/// A pass that lasts hardly longer than the notice would end "soon" on its first day.
fn pass_ends(pass: &LastPass, number: u16, asked: AskedOn, stays: i32) -> bool {
    let notice = i32::from(number);
    let from = days_from(pass.ends_on, notice.saturating_neg());
    let is_long = days_from(pass.begins_on, notice) <= from;
    is_long && asked.today <= days_from(pass.ends_on, asked.back) && asked.is_in_time(from, stays)
}

/// Whether what the email is about is true now.
pub fn is_true(occasion: Occasion, number: u16, client: &ClientFacts, asked: AskedOn) -> bool {
    let days = i32::from(number);
    let stays = occasion.stays_due();
    let visits = client.visits;
    match occasion {
        Occasion::FirstVisit => {
            let first = visits.and_then(|visits| visits.first_on);
            first.is_some_and(|first| {
                first >= asked.live_on && asked.is_in_time(days_from(first, days), stays)
            })
        }
        Occasion::StayedAway | Occasion::FreeClass => visits.is_some_and(|visits| {
            !client.comes_again
                && visits.last_on >= asked.live_on
                && asked.is_in_time(days_from(visits.last_on, days), stays)
        }),
        Occasion::PassEndsSoon | Occasion::PassEndsLast => {
            let pass = client.pass.as_ref();
            pass.is_some_and(|pass| pass_ends(pass, number, asked, stays))
        }
        Occasion::BringFriend | Occasion::Review => {
            visits.is_some_and(|visits| visits.lately >= u32::from(number))
        }
    }
}

/// Whether they let us write to them about this.
pub fn may_get(occasion: Occasion, client: &ClientFacts) -> bool {
    let said = match client.said {
        ConsentState::Granted => true,
        ConsentState::Refused => false,
        ConsentState::Unknown => !occasion.needs_a_yes(),
    };
    said && !(occasion.misses_them() && client.no_we_miss_you)
}

/// Whether they had this one: ever, for this pass, or in the last year.
fn had_it(occasion: Occasion, client: &ClientFacts, had: &[Had], today: Date) -> bool {
    let pass = client.pass.as_ref().map(|pass| &pass.pass);
    let mut same = had.iter().filter(|one| one.occasion == occasion);
    match occasion {
        Occasion::FirstVisit | Occasion::StayedAway => same.next().is_some(),
        Occasion::PassEndsSoon | Occasion::PassEndsLast => {
            same.any(|one| one.pass.as_ref() == pass)
        }
        Occasion::FreeClass | Occasion::BringFriend | Occasion::Review => {
            same.any(|one| days_from(one.on, DAYS_TO_ASK_AGAIN) > today)
        }
    }
}

/// Whether to send this one, asked right before it goes out. `had` is without it.
pub fn is_due(
    (occasion, number): (Occasion, u16),
    client: &ClientFacts,
    had: &[Had],
    asked: AskedOn,
) -> bool {
    let had_one_just_now = had
        .iter()
        .any(|one| days_from(one.on, DAYS_BETWEEN) > asked.today);
    !had_one_just_now
        && may_get(occasion, client)
        && is_true(occasion, number, client, asked)
        && !had_it(occasion, client, had, asked.today)
}

/// The one email to send to a client now, of those that are turned on.
pub fn due(
    turned_on: &[(Occasion, u16)],
    client: &ClientFacts,
    had: &[Had],
    asked: AskedOn,
) -> Option<Occasion> {
    let mut by_need = Occasion::ALL.into_iter();
    by_need.find(|occasion| {
        let mut own = turned_on.iter().filter(|(one, _)| one == occasion);
        own.any(|one| is_due(*one, client, had, asked))
    })
}

/// The same for the same email, so the database takes it once.
pub fn once_key(
    occasion: Occasion,
    person: &Id<Person>,
    pass: Option<&Id<Pass>>,
    on: Date,
) -> String {
    let name = occasion.as_str();
    match occasion {
        Occasion::FirstVisit | Occasion::StayedAway => format!("{name}:{person}"),
        Occasion::PassEndsSoon | Occasion::PassEndsLast => {
            let pass = pass.map_or("", Id::as_str);
            format!("{name}:{person}:{pass}")
        }
        Occasion::FreeClass | Occasion::BringFriend | Occasion::Review => {
            format!("{name}:{person}:{on}")
        }
    }
}

/// Stand for how many visits are left on the pass, and for its last day.
pub const VISITS_LEFT: &str = "{left}";
pub const LAST_DAY: &str = "{last_day}";

/// Whether a text asks only for what this email knows.
pub fn can_fill(occasion: Occasion, text: &str) -> bool {
    occasion.is_of_a_pass() || !(text.contains(VISITS_LEFT) || text.contains(LAST_DAY))
}

/// Nobody's phone rings at night: now if it is between nine and seven there, or else the next
/// morning at nine.
pub fn good_time(zone: &Zone, now: Timestamp) -> Timestamp {
    let today = zone.day(now);
    let hour = zone.time(now).hour();
    let day = match hour {
        ..9 => Some(today),
        9..19 => return now,
        19.. => today.tomorrow().ok(),
    };
    day.and_then(|day| zone.end_at(day, time(9, 0, 0, 0)))
        .unwrap_or(now)
}

/// When to look again for what is due: at eight, before anyone may be written to.
pub fn next_morning(zone: &Zone, now: Timestamp) -> Option<Timestamp> {
    zone.end_at(zone.day(now).tomorrow().ok()?, time(8, 0, 0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: Date = Date::constant(2027, 1, 20);

    fn ago(days: i32) -> Date {
        days_from(TODAY, days.saturating_neg())
    }

    fn asked() -> AskedOn {
        AskedOn {
            today: TODAY,
            live_on: ago(500),
            back: 0,
        }
    }

    fn client() -> ClientFacts {
        ClientFacts {
            visits: None,
            comes_again: false,
            pass: None,
            said: ConsentState::Granted,
            no_we_miss_you: false,
        }
    }

    fn came(first: i32, last: i32, lately: u32) -> ClientFacts {
        ClientFacts {
            visits: Some(Visits {
                first_on: Some(ago(first)),
                last_on: ago(last),
                lately,
            }),
            ..client()
        }
    }

    fn holds(begun: i32, ends_in: i32) -> ClientFacts {
        ClientFacts {
            pass: Some(LastPass {
                pass: Id::example(1),
                begins_on: ago(begun),
                ends_on: days_from(TODAY, ends_in),
                visits_left: Some(3),
            }),
            ..client()
        }
    }

    fn had(occasion: Occasion, days: i32) -> Had {
        Had {
            occasion,
            pass: occasion.is_of_a_pass().then(|| Id::example(1)),
            on: ago(days),
        }
    }

    /// The days on which it is true, of those asked for.
    fn days(
        among: std::ops::Range<i32>,
        one: (Occasion, u16),
        client: impl Fn(i32) -> ClientFacts,
    ) -> Vec<i32> {
        among
            .filter(|day| is_true(one.0, one.1, &client(*day), asked()))
            .collect()
    }

    #[test]
    fn each_goes_out_only_for_some_days() {
        use Occasion::{FirstVisit, PassEndsLast, PassEndsSoon, StayedAway};
        let first = days(0..30, (FirstVisit, 1), |day| came(day, day, 1));
        assert_eq!(first, [1, 2, 3]);
        let away = days(0..60, (StayedAway, 21), |day| came(90, day, 0));
        assert_eq!(away, (21..35).collect::<Vec<_>>());
        let soon = days(-9..60, (PassEndsSoon, 21), |day| holds(60, day));
        assert_eq!(soon, [17, 18, 19, 20, 21]);
        // Never after its end.
        let last = days(-9..60, (PassEndsLast, 2), |day| holds(60, day));
        assert_eq!(last, [0, 1, 2]);
    }

    #[test]
    fn looking_back_finds_what_would_have_gone_out() {
        let month = AskedOn {
            back: 30,
            ..asked()
        };
        let was = |one: (Occasion, u16), client: &ClientFacts| is_true(one.0, one.1, client, month);
        assert!(was((Occasion::FirstVisit, 1), &came(33, 2, 9)));
        assert!(!was((Occasion::FirstVisit, 1), &came(34, 2, 9)));
        assert!(!was((Occasion::FirstVisit, 1), &came(0, 0, 1)));
        assert!(was((Occasion::PassEndsLast, 7), &holds(90, -20)));
        assert!(!was((Occasion::PassEndsLast, 7), &holds(90, -31)));
    }

    #[test]
    fn a_short_pass_does_not_end_soon_on_its_first_day() {
        let last = (Occasion::PassEndsLast, 7);
        let is_true = |begun, ends_in| is_true(last.0, last.1, &holds(begun, ends_in), asked());
        assert!(!is_true(0, 7));
        assert!(!is_true(6, 7));
        assert!(is_true(7, 7));
        assert!(is_true(9, 5));
    }

    #[test]
    fn whoever_comes_again_is_not_missed() {
        let away = (Occasion::StayedAway, 21);
        let mut eve = came(90, 25, 0);
        assert_eq!(due(&[away], &eve, &[], asked()), Some(away.0));
        eve.no_we_miss_you = true;
        assert_eq!(due(&[away], &eve, &[], asked()), None);
        eve.no_we_miss_you = false;
        eve.comes_again = true;
        assert_eq!(due(&[away], &eve, &[], asked()), None);
    }

    #[test]
    fn what_happened_before_the_move_is_no_reason() {
        let moved = AskedOn {
            live_on: ago(10),
            ..asked()
        };
        let all = Occasion::ALL.map(|one| (one, one.usual_number()));
        assert_eq!(
            due(&all, &came(1, 1, 1), &[], moved),
            Some(Occasion::FirstVisit)
        );
        assert_eq!(due(&all, &came(90, 25, 0), &[], moved), None);
        let new = AskedOn {
            live_on: TODAY,
            ..asked()
        };
        assert_eq!(due(&all, &came(1, 1, 1), &[], new), None);
    }

    #[test]
    fn only_a_yes_opens_what_wants_something() {
        for occasion in Occasion::ALL {
            let says = |said| may_get(occasion, &ClientFacts { said, ..client() });
            assert!(says(ConsentState::Granted));
            assert!(!says(ConsentState::Refused));
            assert_eq!(says(ConsentState::Unknown), !occasion.needs_a_yes());
        }
    }

    #[test]
    fn one_in_three_days_and_the_most_pressing_first() {
        let all = Occasion::ALL.map(|one| (one, one.usual_number()));
        let both = ClientFacts {
            pass: holds(60, 7).pass,
            ..came(1, 1, 20)
        };
        let next = |had: &[Had]| due(&all, &both, had, asked());
        let last = had(Occasion::PassEndsLast, 0);
        assert_eq!(next(&[]), Some(Occasion::PassEndsLast));
        assert_eq!(next(&[last]), None);
        let earlier = had(Occasion::PassEndsLast, 2);
        assert_eq!(next(&[earlier]), None);
        let earlier = had(Occasion::PassEndsLast, 3);
        assert_eq!(next(&[earlier]), Some(Occasion::FirstVisit));
    }

    #[test]
    fn nobody_is_asked_twice() {
        let once = |occasion: Occasion, client: &ClientFacts, days: i32| {
            let one = (occasion, occasion.usual_number());
            assert!(is_due(one, client, &[], asked()));
            is_due(one, client, &[had(occasion, days)], asked())
        };
        assert!(!once(Occasion::FirstVisit, &came(1, 1, 1), 400));
        assert!(!once(Occasion::StayedAway, &came(900, 22, 0), 800));
        assert!(!once(Occasion::PassEndsSoon, &holds(60, 21), 20));
        assert!(!once(Occasion::Review, &came(400, 1, 9), 364));
        assert!(once(Occasion::Review, &came(400, 1, 9), 365));
        // Another pass is another reason.
        let mut other = had(Occasion::PassEndsSoon, 20);
        other.pass = Some(Id::example(2));
        let soon = (Occasion::PassEndsSoon, 21);
        assert!(is_due(soon, &holds(60, 21), &[other], asked()));
    }

    #[test]
    fn the_usual_number_can_be_chosen() {
        for occasion in Occasion::ALL {
            assert!(occasion.numbers().contains(&occasion.usual_number()));
        }
    }

    #[test]
    fn a_text_asks_only_for_what_is_known() {
        assert!(can_fill(Occasion::PassEndsSoon, "{left} until {last_day}"));
        assert!(!can_fill(Occasion::Review, "until {last_day}"));
        assert!(can_fill(Occasion::Review, "Hi {name}"));
    }

    #[test]
    fn nobody_is_written_to_at_night() {
        let zone: Zone = "America/New_York".parse().unwrap();
        let at = |now: &str| good_time(&zone, now.parse().unwrap()).to_string();
        assert_eq!(at("2027-01-20T10:00:00Z"), "2027-01-20T14:00:00Z");
        assert_eq!(at("2027-01-20T14:00:00Z"), "2027-01-20T14:00:00Z");
        assert_eq!(at("2027-01-20T23:59:00Z"), "2027-01-20T23:59:00Z");
        assert_eq!(at("2027-01-21T00:00:00Z"), "2027-01-21T14:00:00Z");
        assert_eq!(at("2027-01-21T04:59:00Z"), "2027-01-21T14:00:00Z");
        let next = next_morning(&zone, "2027-01-20T14:00:00Z".parse().unwrap());
        assert_eq!(next.unwrap().to_string(), "2027-01-21T13:00:00Z");
    }

    #[test]
    fn a_free_class_comes_once_a_year_and_only_to_whoever_wants_to_be_asked_back() {
        let free = (Occasion::FreeClass, 90);
        let both = [free, (Occasion::StayedAway, 80)];
        let mut eve = came(700, 92, 0);
        assert_eq!(due(&both, &eve, &[], asked()), Some(free.0));
        let year = |days| is_due(free, &eve, &[had(free.0, days)], asked());
        assert!(!year(364));
        assert!(year(365));
        eve.no_we_miss_you = true;
        assert_eq!(due(&both, &eve, &[], asked()), None);
    }

    #[test]
    fn each_offers_only_what_belongs_to_it() {
        let gift = AutoOffer::FreeClass {
            product_id: Id::example(1),
        };
        let more = |days| AutoOffer::MoreDays { days };
        for occasion in Occasion::ALL {
            assert_eq!(occasion.can_offer(&gift), occasion == Occasion::FreeClass);
            assert_eq!(occasion.can_offer(&more(14)), occasion.is_of_a_pass());
            assert!(!occasion.can_offer(&more(0)));
            assert!(!occasion.can_offer(&more(91)));
        }
        assert_eq!(offer_until(TODAY), days_from(TODAY, 30));
        assert!(can_answer(ago(90), TODAY));
        assert!(!can_answer(ago(91), TODAY));
    }

    #[test]
    fn a_page_opens_only_with_its_own_mark() {
        let root = RootKey::read(&"A".repeat(43)).unwrap();
        let (one, other) = (Id::<AutoEmail>::example(1), Id::<AutoEmail>::example(2));
        let token = page_token(&root, &one);
        assert_eq!(read_page_token(&root, &token), Some(one.clone()));
        let forged = token.replace(one.as_str(), other.as_str());
        assert_eq!(read_page_token(&root, &forged), None);
        assert_eq!(read_page_token(&root, one.as_str()), None);
    }
}
