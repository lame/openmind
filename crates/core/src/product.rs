//! What a studio sells, and what a pass may be used for.

use std::collections::BTreeSet;
use std::num::{NonZeroU8, NonZeroU16};

use jiff::civil::Date;
use jiff::{Span, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{AppointmentOption, CourseRun, Id, Service, Studio, Tag};
use crate::money::Cents;

/// What the buyer gets. An agreement is copied when it is made, so a later change of the product
/// changes nothing for those who bought it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProductTerms {
    /// One visit.
    DropIn {
        valid: Validity,
    },
    /// A number of visits.
    Pack {
        uses: NonZeroU16,
        valid: Validity,
    },
    Membership(MembershipTerms),
    /// Every session of one run of a course.
    Course {
        run: Id<CourseRun>,
    },
    GiftCard(GiftCardTerms),
    Retail,
    Fee,
    /// A room, by the time it is taken for.
    Rental {
        minutes: NonZeroU16,
    },
}

/// The kinds, as they are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProductKind {
    DropIn,
    Pack,
    Membership,
    Course,
    GiftCard,
    Retail,
    Fee,
    Rental,
}

impl ProductKind {
    /// Whether it lets someone into sessions, so it must say into which.
    pub fn has_coverage(self) -> bool {
        match self {
            Self::DropIn | Self::Pack | Self::Membership => true,
            Self::Course | Self::GiftCard | Self::Retail | Self::Fee | Self::Rental => false,
        }
    }

    /// Whether clients can pick it from a list. A fee is asked for, never chosen.
    pub fn is_picked(self) -> bool {
        self != Self::Fee
    }
}

impl ProductTerms {
    pub fn kind(&self) -> ProductKind {
        match self {
            Self::DropIn { .. } => ProductKind::DropIn,
            Self::Pack { .. } => ProductKind::Pack,
            Self::Membership(_) => ProductKind::Membership,
            Self::Course { .. } => ProductKind::Course,
            Self::GiftCard(_) => ProductKind::GiftCard,
            Self::Retail => ProductKind::Retail,
            Self::Fee => ProductKind::Fee,
            Self::Rental { .. } => ProductKind::Rental,
        }
    }

    /// Whether every amount in it makes sense.
    pub fn is_sound(&self) -> bool {
        match self {
            Self::Membership(terms) => terms.sign_up_fee >= Cents::ZERO,
            Self::GiftCard(terms) => terms.is_sound(),
            Self::DropIn { .. }
            | Self::Pack { .. }
            | Self::Course { .. }
            | Self::Retail
            | Self::Fee
            | Self::Rental { .. } => true,
        }
    }
}

/// What of it is not in the room. The app stores have rules of their own for that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Digital {
    #[default]
    None,
    OneToOne,
    Group,
    Recorded,
    Mixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub starts: StartsOn,
    pub lasts: Lasts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StartsOn {
    Purchase,
    /// The day of the first session it is used for.
    FirstUse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "count", rename_all = "snake_case")]
pub enum Lasts {
    Days(NonZeroU16),
    Months(NonZeroU8),
    Forever,
}

impl Lasts {
    /// The last good day of something that starts on `from`. 30 days from the 1st is the 31st, and
    /// a month from January 31 is the last of February. `None`: it has no last day.
    pub fn last_day(self, from: Date) -> Option<Date> {
        let span = match self {
            Self::Days(days) => Span::new().days(days.get()),
            Self::Months(months) => Span::new().months(months.get()),
            Self::Forever => return None,
        };
        Some(from.saturating_add(span))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MembershipTerms {
    pub every: BillingInterval,
    pub uses: UsesPerPeriod,
    /// Months the member agrees to stay.
    pub commitment: Option<NonZeroU8>,
    pub freeze: FreezePolicy,
    pub sign_up_fee: Cents,
    /// Unused visits that move on to the next period, at most.
    pub rollover: Option<NonZeroU16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "count", rename_all = "snake_case")]
pub enum BillingInterval {
    Weeks(NonZeroU8),
    Months(NonZeroU8),
    Years(NonZeroU8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "count", rename_all = "snake_case")]
pub enum UsesPerPeriod {
    Unlimited,
    Count(NonZeroU16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "count", rename_all = "snake_case")]
pub enum FreezePolicy {
    Never,
    /// At most this many days in any 365.
    DaysInAYear(NonZeroU16),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GiftCardTerms {
    /// Amounts to choose from.
    pub choices: BTreeSet<Cents>,
    /// Any amount between these two.
    pub custom: Option<CustomAmount>,
    pub lasts: Lasts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CustomAmount {
    pub least: Cents,
    pub most: Cents,
}

impl GiftCardTerms {
    /// Whether anything can be chosen, and nothing without a price.
    fn is_sound(&self) -> bool {
        let some = !self.choices.is_empty() || self.custom.is_some();
        let within =
            |custom: CustomAmount| custom.least > Cents::ZERO && custom.least <= custom.most;
        some && self.choices.iter().all(|choice| *choice > Cents::ZERO)
            && self.custom.is_none_or(within)
    }

    pub fn offers(&self, amount: Cents) -> bool {
        let within = |custom: CustomAmount| (custom.least..=custom.most).contains(&amount);
        amount > Cents::ZERO && (self.choices.contains(&amount) || self.custom.is_some_and(within))
    }
}

/// One allowed use. `None` means any, and all that is named must fit.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Coverage {
    pub service: Option<Id<Service>>,
    /// Services with this tag.
    pub tag: Option<Id<Tag>>,
    /// Only this option of a private service, such as 60 minutes alone.
    pub option: Option<Id<AppointmentOption>>,
    pub studio: Option<Id<Studio>>,
}

/// The session someone wants to use a pass for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionToCover {
    pub service: Id<Service>,
    pub tags: BTreeSet<Id<Tag>>,
    pub option: Option<Id<AppointmentOption>>,
    pub studio: Id<Studio>,
    pub course: Option<Id<CourseRun>>,
    /// Its day on the studio's own calendar.
    pub local_on: Date,
}

impl Coverage {
    pub fn covers(&self, session: &SessionToCover) -> bool {
        self.service
            .as_ref()
            .is_none_or(|id| *id == session.service)
            && self.tag.as_ref().is_none_or(|id| session.tags.contains(id))
            && self.studio.as_ref().is_none_or(|id| *id == session.studio)
            && (self.option.is_none() || self.option == session.option)
            && (session.option.is_none() || self.names_something())
    }

    /// A pass for "any class" is no pass for a private hour, which costs much more. So a private
    /// session wants to be named, by itself or with its service.
    fn names_something(&self) -> bool {
        self.service.is_some() || self.tag.is_some() || self.option.is_some()
    }

    /// Whether the other one lets into at least the same sessions. A line that names nothing is no
    /// wider than one that may name a private service.
    pub fn is_within(&self, wider: &Self) -> bool {
        fn fits<T: PartialEq>(narrow: Option<&T>, wide: Option<&T>) -> bool {
            wide.is_none() || narrow == wide
        }
        (wider.names_something() || !self.names_something())
            && fits(self.service.as_ref(), wider.service.as_ref())
            && fits(self.tag.as_ref(), wider.tag.as_ref())
            && fits(self.option.as_ref(), wider.option.as_ref())
            && fits(self.studio.as_ref(), wider.studio.as_ref())
    }
}

/// An amount for some days and some people. It is never edited, so an old order still explains
/// itself. One without an end holds until the next such price for the same people begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Price {
    pub amount: Cents,
    pub from: Timestamp,
    /// The first moment it no longer holds.
    pub until: Option<Timestamp>,
    pub audience: Audience,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "tag_id", rename_all = "snake_case")]
pub enum Audience {
    Everyone,
    NewClients,
    /// People who have this tag.
    Tagged(Id<Tag>),
}

/// What a price needs to know about the buyer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Buyer {
    pub history: History,
    pub tags: BTreeSet<Id<Tag>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum History {
    /// Has never bought or attended anything.
    New,
    Known,
}

impl Price {
    fn is_for(&self, buyer: &Buyer, now: Timestamp) -> bool {
        let audience = match &self.audience {
            Audience::Everyone => true,
            Audience::NewClients => buyer.history == History::New,
            Audience::Tagged(tag) => buyer.tags.contains(tag),
        };
        audience && self.from <= now && self.until.is_none_or(|until| now < until)
    }
}

/// Whether the price at this place of the list is gone for good: its end has passed, or another
/// one took its place. The list has all prices of one product, in the order they were set.
pub fn is_over(prices: &[Price], place: usize, now: Timestamp) -> bool {
    let Some(price) = prices.get(place) else {
        return true;
    };
    let took_its_place = |(other_place, other): (usize, &Price)| {
        other.until.is_none()
            && other.audience == price.audience
            && other.from <= now
            && (other.from, other_place) > (price.from, place)
    };
    price.until.map_or_else(
        || prices.iter().enumerate().any(took_its_place),
        |until| until <= now,
    )
}

/// Ends the price at this place now, or takes it back if it has not begun. Those that it took the
/// place of must not come back, so each of them ends too: when the next one began, as it was. The
/// list has all prices of one product, in the order they begin.
pub fn end_price(prices: &[Price], place: usize, now: Timestamp) -> Vec<(usize, Timestamp)> {
    let Some(price) = prices.get(place) else {
        return Vec::new();
    };
    let mut ends = vec![(place, price.from.max(now))];
    if price.until.is_some() || price.from > now {
        return ends;
    }
    let before = prices.iter().enumerate().take(place).rev();
    let replaced =
        before.filter(|(_, other)| other.until.is_none() && other.audience == price.audience);
    let mut next = price.from;
    for (place, other) in replaced {
        ends.push((place, next));
        next = other.from;
    }
    ends
}

/// The lowest price this buyer can have now. `None`: it is not for sale to them.
pub fn price_now<'a>(prices: &'a [Price], buyer: &Buyer, now: Timestamp) -> Option<&'a Price> {
    let holds = |(place, price): &(usize, &Price)| {
        price.is_for(buyer, now) && !is_over(prices, *place, now)
    };
    let mine = prices.iter().enumerate().filter(holds);
    mine.map(|(_, price)| price)
        .min_by_key(|price| price.amount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn session() -> SessionToCover {
        SessionToCover {
            service: Id::example(1),
            tags: BTreeSet::from([Id::example(1)]),
            option: None,
            studio: Id::example(1),
            course: None,
            local_on: date(2027, 1, 5),
        }
    }

    #[test]
    fn the_last_day_counts_and_short_months_do_not_spill_over() {
        let days = |n| Lasts::Days(NonZeroU16::new(n).unwrap());
        let months = |n| Lasts::Months(NonZeroU8::new(n).unwrap());
        for (lasts, from, expected) in [
            (days(30), date(2027, 1, 1), Some(date(2027, 1, 31))),
            (days(1), date(2027, 12, 31), Some(date(2028, 1, 1))),
            (months(1), date(2027, 1, 31), Some(date(2027, 2, 28))),
            (months(12), date(2028, 2, 29), Some(date(2029, 2, 28))),
            (Lasts::Forever, date(2027, 1, 1), None),
        ] {
            assert_eq!(lasts.last_day(from), expected, "{lasts:?}");
        }
    }

    #[test]
    fn everything_a_line_names_must_fit() {
        let any = Coverage::default();
        assert!(any.covers(&session()));
        let service = |n| Coverage {
            service: Some(Id::example(n)),
            ..Coverage::default()
        };
        assert!(service(1).covers(&session()));
        assert!(!service(2).covers(&session()));
        let elsewhere = Coverage {
            studio: Some(Id::example(2)),
            ..service(1)
        };
        assert!(!elsewhere.covers(&session()));
        let tagged = |n| Coverage {
            tag: Some(Id::example(n)),
            ..Coverage::default()
        };
        assert!(tagged(1).covers(&session()));
        assert!(!tagged(2).covers(&session()));
    }

    #[test]
    fn a_pass_for_one_option_is_not_for_a_class_or_another_option() {
        let hour_alone = Coverage {
            option: Some(Id::example(1)),
            ..Coverage::default()
        };
        assert!(!hour_alone.covers(&session()));
        let with = |n| SessionToCover {
            option: Some(Id::example(n)),
            ..session()
        };
        assert!(hour_alone.covers(&with(1)));
        assert!(!hour_alone.covers(&with(2)));
    }

    #[test]
    fn a_buyer_gets_the_lowest_price_that_is_for_them_today() {
        let at = |text: &str| text.parse::<Timestamp>().unwrap();
        let price = |amount, from, until: Option<&str>, audience| Price {
            amount: Cents::new(amount).unwrap(),
            from: at(from),
            until: until.map(at),
            audience,
        };
        let (january, february) = ("2027-01-01T05:00:00Z", "2027-02-01T05:00:00Z");
        let prices = [
            price(2_500, january, None, Audience::Everyone),
            price(2_000, january, Some(february), Audience::Everyone),
            price(1_000, january, None, Audience::NewClients),
            price(500, january, None, Audience::Tagged(Id::example(1))),
        ];
        let pays = |history, tags: &[u8], now| {
            let tags = tags.iter().map(|tag| Id::example(*tag)).collect();
            price_now(&prices, &Buyer { history, tags }, at(now)).map(|price| price.amount.get())
        };
        assert_eq!(
            pays(History::Known, &[], "2027-01-31T05:00:00Z"),
            Some(2_000)
        );
        assert_eq!(pays(History::Known, &[], february), Some(2_500));
        assert_eq!(pays(History::New, &[2], february), Some(1_000));
        assert_eq!(pays(History::Known, &[1], february), Some(500));
        assert_eq!(pays(History::New, &[1], "2026-12-31T05:00:00Z"), None);
    }

    #[test]
    fn a_gift_card_has_only_the_amounts_on_offer() {
        let cents = |n| Cents::new(n).unwrap();
        let terms = GiftCardTerms {
            choices: BTreeSet::from([cents(5_000)]),
            custom: Some(CustomAmount {
                least: cents(10_000),
                most: cents(20_000),
            }),
            lasts: Lasts::Forever,
        };
        for (amount, offered) in [(5_000, true), (6_000, false), (20_000, true), (0, false)] {
            assert_eq!(terms.offers(cents(amount)), offered, "{amount}");
        }
    }

    #[test]
    fn terms_read_back_from_what_is_stored() {
        let json = r#"{"type":"pack","uses":10,"valid":{"starts":"first_use","lasts":{"type":"months","count":6}}}"#;
        let terms: ProductTerms = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::to_string(&terms).unwrap(), json);
        // A misspelt name must not quietly take a term away.
        for (right, wrong) in [
            ("10", "0"),
            ("uses", "use"),
            ("valid", "good"),
            ("lasts", "last"),
        ] {
            let json = json.replace(right, wrong);
            assert!(
                serde_json::from_str::<ProductTerms>(&json).is_err(),
                "{json}"
            );
        }
        let member = r#"{"type":"membership","every":{"type":"months","count":1},"uses":{"type":"unlimited"},
            "commitment":null,"freeze":{"type":"never"},"sign_up_fee":0,"rollover":null}"#;
        assert!(serde_json::from_str::<ProductTerms>(member).is_ok());
        let wrong = member.replace("commitment", "commitement");
        assert!(serde_json::from_str::<ProductTerms>(&wrong).is_err());
    }

    #[test]
    fn a_membership_keeps_how_many_visits_it_has_in_its_terms() {
        let terms = |uses| {
            ProductTerms::Membership(MembershipTerms {
                every: BillingInterval::Months(NonZeroU8::new(1).unwrap()),
                uses,
                commitment: None,
                freeze: FreezePolicy::Never,
                sign_up_fee: Cents::ZERO,
                rollover: None,
            })
        };
        let unlimited = serde_json::to_string(&terms(UsesPerPeriod::Unlimited)).unwrap();
        assert!(
            unlimited.contains(r#""uses":{"type":"unlimited"}"#),
            "{unlimited}"
        );
        let counted = terms(UsesPerPeriod::Count(NonZeroU16::new(10).unwrap()));
        let counted = serde_json::to_string(&counted).unwrap();
        assert!(
            counted.contains(r#""uses":{"type":"count","count":10}"#),
            "{counted}"
        );
    }

    #[test]
    fn a_line_is_within_one_that_names_less() {
        let any = Coverage::default();
        let studio = Coverage {
            studio: Some(Id::example(1)),
            ..Coverage::default()
        };
        let both = Coverage {
            service: Some(Id::example(1)),
            ..studio.clone()
        };
        let service = Coverage {
            studio: None,
            ..both.clone()
        };
        for (narrow, wide, within) in [
            // It may name a private service, which the wider ones never pay for.
            (&both, &studio, false),
            (&both, &any, false),
            (&both, &service, true),
            (&studio, &any, true),
            (&both, &both, true),
            (&studio, &both, false),
            (&any, &studio, false),
        ] {
            assert_eq!(narrow.is_within(wide), within, "{narrow:?} {wide:?}");
        }
    }

    #[test]
    fn ending_a_price_leaves_the_past_as_it_was() {
        let day = |day: i64| Timestamp::from_second(86_400 * day).unwrap();
        let price = |from, audience| Price {
            amount: Cents::new(from).unwrap(),
            from: day(from),
            until: None,
            audience,
        };
        let everyone = |from| price(from, Audience::Everyone);
        let mut prices = vec![
            everyone(1),
            everyone(2),
            price(2, Audience::NewClients),
            everyone(3),
            everyone(9),
        ];
        // The last one has not begun, so it is only taken back.
        assert_eq!(end_price(&prices, 4, day(5)), [(4, day(9))]);
        let ends = end_price(&prices, 3, day(5));
        assert_eq!(ends, [(3, day(5)), (1, day(3)), (0, day(2))]);
        let known = Buyer {
            history: History::Known,
            tags: BTreeSet::new(),
        };
        let held = |prices: &[Price]| {
            let at = |on| price_now(prices, &known, day(on)).map(|price| price.amount.get());
            [1, 2, 3, 4].map(at)
        };
        let before = held(&prices);
        for (place, end) in ends {
            prices[place].until = Some(end);
        }
        assert_eq!(held(&prices), before);
        assert_eq!(price_now(&prices, &known, day(5)), None);
        // One that had an end of its own keeps it.
        prices[1].until = Some(day(4));
        prices[3].until = None;
        prices[0].until = None;
        assert_eq!(end_price(&prices, 3, day(5)), [(3, day(5)), (0, day(3))]);
    }

    #[test]
    fn a_gift_card_that_offers_nothing_or_something_for_free_is_not_sound() {
        let cents = |n| Cents::new(n).unwrap();
        let card = |choices: &[i64], custom: Option<(i64, i64)>| {
            ProductTerms::GiftCard(GiftCardTerms {
                choices: choices.iter().copied().map(cents).collect(),
                custom: custom.map(|(least, most)| CustomAmount {
                    least: cents(least),
                    most: cents(most),
                }),
                lasts: Lasts::Forever,
            })
        };
        for (terms, sound) in [
            (card(&[5_000], None), true),
            (card(&[], Some((100, 200))), true),
            (card(&[], None), false),
            (card(&[0], None), false),
            (card(&[5_000], Some((0, 200))), false),
            (card(&[], Some((200, 100))), false),
        ] {
            assert_eq!(terms.is_sound(), sound, "{terms:?}");
        }
    }
}
