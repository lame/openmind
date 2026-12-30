//! An email to a group of clients: who gets it, what state it is in, and its words for one person.

use std::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::locale::Locale;
use crate::posting::WrongMoment;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CampaignState {
    Draft,
    /// Approved, and waits for its time.
    Scheduled,
    Sending,
    Sent,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampaignStep {
    /// The words or the group change.
    Edit,
    /// Someone approves it for a time.
    Schedule,
    /// Its time came.
    Begin,
    /// Everyone was dealt with.
    Finish,
    /// Who has not got it yet never will.
    Cancel,
}

impl CampaignState {
    pub const ALL: [Self; 5] = [
        Self::Draft,
        Self::Scheduled,
        Self::Sending,
        Self::Sent,
        Self::Cancelled,
    ];

    /// Whatever changes after an approval needs a new one.
    pub fn after(self, step: CampaignStep) -> Result<Self, WrongMoment> {
        use CampaignState::{Cancelled, Draft, Scheduled, Sending, Sent};
        match (step, self) {
            (CampaignStep::Edit, Draft | Scheduled) => Ok(Draft),
            (CampaignStep::Schedule, Draft | Scheduled) => Ok(Scheduled),
            (CampaignStep::Begin, Scheduled) => Ok(Sending),
            (CampaignStep::Finish, Sending) => Ok(Sent),
            (CampaignStep::Cancel, Draft | Scheduled | Sending) => Ok(Cancelled),
            (
                CampaignStep::Edit
                | CampaignStep::Schedule
                | CampaignStep::Begin
                | CampaignStep::Finish
                | CampaignStep::Cancel,
                Draft | Scheduled | Sending | Sent | Cancelled,
            ) => Err(WrongMoment),
        }
    }
}

/// What became of the email to one person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryState {
    Queued,
    /// Handed over, and no answer yet.
    Sending,
    /// The email service has taken it. Whether it arrived is not known.
    Sent,
    /// They took their yes back, or no email reaches them any more.
    Skipped,
    Failed,
}

/// How long the email service knows a message by its key, less an hour to be safe. Later it could
/// send the same email twice.
pub const KEY_LASTS: SignedDuration = SignedDuration::from_hours(23);

/// Whether a message whose answer never came may be handed over once more.
pub fn may_hand_over_again(first_at: Timestamp, now: Timestamp) -> bool {
    now.duration_since(first_at) < KEY_LASTS
}

/// Stands for the first name of whoever gets it.
pub const GIVEN_NAME: &str = "{name}";

/// The words for one person.
pub fn for_person(text: &str, given_name: &str) -> String {
    text.replace(GIVEN_NAME, given_name)
}

/// What is said in the language of the person, or in one with another region, or in that of the
/// company. The company may have another language by now than when it was written, so without any
/// of these it is the first there is.
pub fn in_language<'a, T>(
    said: &'a BTreeMap<String, T>,
    person: Option<&Locale>,
    company: &Locale,
) -> Option<(&'a str, &'a T)> {
    let exactly = |locale: &Locale| said.get_key_value(locale.as_str());
    let nearly = |locale: &Locale| {
        said.iter()
            .find(|(name, _)| base(name) == base(locale.as_str()))
    };
    let of = |locale: &Locale| exactly(locale).or_else(|| nearly(locale));
    let found = person.and_then(of).or_else(|| of(company));
    let found = found.or_else(|| said.iter().next());
    found.map(|(name, said)| (name.as_str(), said))
}

/// Whether a text in one language is also one for readers of the other, whatever the country.
pub fn is_same_tongue(name: &str, locale: &Locale) -> bool {
    base(name) == base(locale.as_str())
}

fn base(language: &str) -> &str {
    language.split_once('-').map_or(language, |(base, _)| base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_ends_the_approval_and_nothing_brings_back_what_is_over() {
        use CampaignState::{Cancelled, Draft, Scheduled, Sending, Sent};
        let table = [
            (CampaignStep::Edit, [Some(Draft), Some(Draft), None]),
            (
                CampaignStep::Schedule,
                [Some(Scheduled), Some(Scheduled), None],
            ),
            (CampaignStep::Begin, [None, Some(Sending), None]),
            (CampaignStep::Finish, [None, None, Some(Sent)]),
            (CampaignStep::Cancel, [Some(Cancelled); 3]),
        ];
        for (step, wanted) in table {
            for (state, wanted) in [Draft, Scheduled, Sending].into_iter().zip(wanted) {
                assert_eq!(state.after(step).ok(), wanted, "{step:?} {state:?}");
            }
            assert!(Sent.after(step).is_err());
            assert!(Cancelled.after(step).is_err());
        }
    }

    #[test]
    fn a_lost_answer_is_asked_for_again_only_while_the_key_is_known() {
        let first = Timestamp::UNIX_EPOCH;
        let hours = |hours| {
            first
                .checked_add(SignedDuration::from_hours(hours))
                .unwrap()
        };
        assert!(may_hand_over_again(first, hours(22)));
        assert!(!may_hand_over_again(first, hours(23)));
    }

    #[test]
    fn everyone_reads_it_in_the_nearest_language_there_is() {
        let said = BTreeMap::from([("en".to_owned(), 1), ("es-US".to_owned(), 2)]);
        let read = |person: Option<&str>| {
            let person = person.map(|person| person.parse::<Locale>().unwrap());
            in_language(&said, person.as_ref(), &"en".parse().unwrap()).map(|(name, _)| name)
        };
        assert_eq!(read(None), Some("en"));
        assert_eq!(read(Some("en-GB")), Some("en"));
        assert_eq!(read(Some("es-US")), Some("es-US"));
        assert_eq!(read(Some("es")), Some("es-US"));
        assert_eq!(read(Some("fr")), Some("en"));
        // The company speaks Italian since it was written.
        let first = in_language(&said, None, &"it".parse().unwrap());
        assert_eq!(first, Some(("en", &1)));
        let none = BTreeMap::<String, u8>::new();
        assert_eq!(in_language(&none, None, &"en".parse().unwrap()), None);
    }

    #[test]
    fn the_name_stands_where_it_was_asked_for() {
        assert_eq!(for_person("Hi {name}!", "Ana"), "Hi Ana!");
        assert_eq!(for_person("Hi {all}!", "Ana"), "Hi {all}!");
    }
}
