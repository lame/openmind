//! Who agreed to get marketing email, and how they take that back.

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{Id, Person};
use crate::keys::{Purpose, RootKey, same};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConsentState {
    Granted,
    Refused,
    /// Nobody asked, or the answer is not known. It means no.
    Unknown,
}

/// How we know.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    SignUp,
    /// They chose it in their own account.
    Settings,
    /// The link at the end of an email.
    UnsubscribeLink,
    /// They told someone who works there.
    Staff,
    Import,
    /// They called an email of ours spam.
    ProviderComplaint,
}

impl Evidence {
    /// Whether the person did it with their own hands.
    fn is_their_own(self) -> bool {
        match self {
            Self::SignUp | Self::Settings | Self::UnsubscribeLink | Self::ProviderComplaint => true,
            Self::Staff | Self::Import => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Consent {
    pub state: ConsentState,
    pub evidence: Evidence,
    pub at: Timestamp,
}

impl Consent {
    /// Whether they gave this answer with their own hands, after that.
    pub fn is_later_own(&self, at: Timestamp) -> bool {
        self.at > at && self.evidence.is_their_own()
    }
}

/// They said no themselves, so only they can say yes again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TheirOwnNo;

/// Whether someone who works there may write down this answer.
pub fn staff_may_note(now: Option<&Consent>, to: ConsentState) -> Result<(), TheirOwnNo> {
    let own_no =
        now.is_some_and(|now| now.state == ConsentState::Refused && now.evidence.is_their_own());
    if own_no && to != ConsentState::Refused {
        Err(TheirOwnNo)
    } else {
        Ok(())
    }
}

/// What counts for an address that several people share: the newest answer, because whoever reads it
/// can't tell them apart. A yes and a no of the same moment are a no.
pub fn newest<'a>(said: impl IntoIterator<Item = &'a Consent>) -> Option<&'a Consent> {
    said.into_iter()
        .max_by_key(|said| (said.at, said.state != ConsentState::Granted))
}

/// Proof that this person agreed. A marketing email cannot be made without one.
///
/// ```compile_fail,E0451
/// use openmind_core::consent::Agreed;
/// use openmind_core::id::Id;
/// let made_up = Agreed { person: Id::example(1) };
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agreed {
    person: Id<Person>,
}

impl Agreed {
    /// `None` for anything but a clear yes.
    pub fn read(person: Id<Person>, consent: Option<&Consent>) -> Option<Self> {
        let yes = consent.is_some_and(|consent| consent.state == ConsentState::Granted);
        yes.then_some(Self { person })
    }

    /// For what tells people only of what they have or did here, and wants nothing of them: whoever
    /// did not say no.
    pub fn unless_refused(person: Id<Person>, consent: Option<&Consent>) -> Option<Self> {
        let no = consent.is_some_and(|consent| consent.state == ConsentState::Refused);
        (!no).then_some(Self { person })
    }

    /// For a test of an email that this person asked for themselves a moment ago, and that goes to
    /// nobody else. It says nothing of news and offers.
    pub fn for_a_test(person: Id<Person>) -> Self {
        Self { person }
    }

    pub fn person(&self) -> &Id<Person> {
        &self.person
    }

    /// What the links at the end of an email to them carry.
    pub fn stop_token(&self, root: &RootKey) -> String {
        format!("{}.{}", self.person.as_str(), mark(root, &self.person))
    }
}

fn mark(root: &RootKey, person: &Id<Person>) -> String {
    root.mark_text(Purpose::StopMarketing, person.as_str())
}

/// Whose emails are to stop. It never gets too old, because an old email must work too.
pub fn read_stop_token(root: &RootKey, token: &str) -> Option<Id<Person>> {
    let (person, given) = token.split_once('.')?;
    let person: Id<Person> = person.parse().ok()?;
    same(mark(root, &person).as_bytes(), given.as_bytes()).then_some(person)
}

#[cfg(test)]
mod tests {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    use super::*;

    const STATES: [ConsentState; 3] = [
        ConsentState::Granted,
        ConsentState::Refused,
        ConsentState::Unknown,
    ];

    fn consent(state: ConsentState, evidence: Evidence) -> Consent {
        Consent {
            state,
            evidence,
            at: Timestamp::UNIX_EPOCH,
        }
    }

    fn root(byte: u8) -> RootKey {
        RootKey::read(&URL_SAFE_NO_PAD.encode([byte; 32])).unwrap()
    }

    #[test]
    fn only_a_clear_yes_counts() {
        let read = |consent: Option<&Consent>| Agreed::read(Id::example(1), consent).is_some();
        assert!(!read(None));
        assert!(Agreed::unless_refused(Id::example(1), None).is_some());
        for state in STATES {
            let said = consent(state, Evidence::Import);
            assert_eq!(read(Some(&said)), state == ConsentState::Granted);
            let told = Agreed::unless_refused(Id::example(1), Some(&said));
            assert_eq!(told.is_some(), state != ConsentState::Refused);
        }
    }

    #[test]
    fn staff_cannot_undo_a_no_that_the_person_gave() {
        for (evidence, own) in [
            (Evidence::Settings, true),
            (Evidence::SignUp, true),
            (Evidence::UnsubscribeLink, true),
            (Evidence::ProviderComplaint, true),
            (Evidence::Staff, false),
            (Evidence::Import, false),
        ] {
            let no = consent(ConsentState::Refused, evidence);
            for to in STATES {
                let refused = own && to != ConsentState::Refused;
                assert_eq!(staff_may_note(Some(&no), to).is_err(), refused);
            }
            let yes = consent(ConsentState::Granted, evidence);
            assert_eq!(staff_may_note(Some(&yes), ConsentState::Refused), Ok(()));
        }
        assert_eq!(staff_may_note(None, ConsentState::Granted), Ok(()));
    }

    #[test]
    fn the_newest_answer_counts_for_a_shared_address() {
        let at = |second: i64, state| Consent {
            at: Timestamp::from_second(second).unwrap(),
            ..consent(state, Evidence::Settings)
        };
        let yes = at(2, ConsentState::Granted);
        let older = at(1, ConsentState::Refused);
        let same = at(2, ConsentState::Refused);
        assert_eq!(newest([&yes, &older]), Some(&yes));
        assert_eq!(newest([&same, &yes]), Some(&same));
        assert_eq!(newest([&yes, &same]), Some(&same));
        assert_eq!(newest([]), None);
    }

    #[test]
    fn a_stop_link_works_only_as_it_was_made() {
        let yes = consent(ConsentState::Granted, Evidence::Settings);
        let agreed = Agreed::read(Id::example(1), Some(&yes)).unwrap();
        let token = agreed.stop_token(&root(1));
        assert_eq!(read_stop_token(&root(1), &token), Some(Id::example(1)));
        assert_eq!(read_stop_token(&root(2), &token), None);
        let other = token.replace(
            Id::<Person>::example(1).as_str(),
            Id::<Person>::example(2).as_str(),
        );
        for wrong in ["", ".", "per_1.x", &other, &format!("{token}x")] {
            assert_eq!(read_stop_token(&root(1), wrong), None, "{wrong}");
        }
    }
}
