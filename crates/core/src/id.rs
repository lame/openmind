//! Ids that know what they name, so one can never be passed for another.
//!
//! ```compile_fail,E0308
//! use openmind_core::id::{Id, Person, Session};
//! fn book(_session: &Id<Session>) {}
//! fn wrong(person: &Id<Person>) {
//!     book(person);
//! }
//! ```

use std::fmt;
use std::marker::PhantomData;
use std::str::FromStr;

/// What an id names. Its prefix is the start of every such id.
pub trait Kind: Copy + Ord + std::hash::Hash + fmt::Debug {
    const PREFIX: &'static str;
}

macro_rules! kinds {
    ($($name:ident = $prefix:literal),+ $(,)?) => {
        $(
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub enum $name {}
            impl Kind for $name {
                const PREFIX: &'static str = $prefix;
            }
        )+

        #[cfg(test)]
        const PREFIXES: &[&str] = &[$($prefix),+];
    };
}

kinds! {
    Merchant = "mer",
    Studio = "stu",
    Person = "per",
    Session = "ses",
    EffectRow = "eff",
    ApiGrant = "grt",
}

/// Letters and digits without i, l, o and u, in the order of their ASCII codes. So ids sort by the
/// time they were made.
const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
const BODY: usize = 26;

/// Made by [`id_text`] through the `IdSource` port, or read by `parse`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id<K: Kind>(String, PhantomData<K>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAnId;

impl fmt::Display for NotAnId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not an id of the kind asked for")
    }
}

impl std::error::Error for NotAnId {}

impl<K: Kind> FromStr for Id<K> {
    type Err = NotAnId;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let body = text
            .strip_prefix(K::PREFIX)
            .and_then(|rest| rest.strip_prefix('_'))
            .ok_or(NotAnId)?;
        if body.len() != BODY || !body.bytes().all(|byte| ALPHABET.contains(&byte)) {
            return Err(NotAnId);
        }
        Ok(Self(text.to_owned(), PhantomData))
    }
}

impl<K: Kind> Id<K> {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<K: Kind> fmt::Display for Id<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<K: Kind> fmt::Debug for Id<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The text of a new id: the prefix, then 48 bits of time and 80 random bits, five bits a letter.
pub fn id_text(prefix: &str, epoch_ms: u64, random: [u8; 10]) -> String {
    let random = random
        .iter()
        .fold(0_u128, |bits, byte| (bits << 8) | u128::from(*byte));
    let bits = (u128::from(epoch_ms & 0xffff_ffff_ffff) << 80) | random;
    let letters = (0..BODY).rev().filter_map(|place| {
        let five = (bits >> (place.saturating_mul(5))) & 31;
        ALPHABET.get(usize::try_from(five).ok()?)
    });
    format!(
        "{prefix}_{}",
        letters
            .map(|letter| char::from(*letter))
            .collect::<String>()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn prefixes_are_different_and_short() {
        let mut seen = PREFIXES.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), PREFIXES.len());
        assert!(PREFIXES.iter().all(|prefix| prefix.len() == 3));
    }

    #[test]
    fn refuses_what_is_not_an_id_of_this_kind() {
        let person = id_text("per", 1, [7; 10]);
        assert!(person.parse::<Id<Person>>().is_ok());
        assert_eq!(person.parse::<Id<Session>>(), Err(NotAnId));
        for text in [
            "",
            "per_",
            "per",
            "per_1",
            &person.to_uppercase(),
            &format!("{person}0"),
        ] {
            assert_eq!(text.parse::<Id<Person>>(), Err(NotAnId), "{text}");
        }
    }

    #[test]
    fn every_made_id_reads_back() {
        proptest!(|(at in 0_u64..1 << 48, random: [u8; 10])| {
            let text = id_text(Person::PREFIX, at, random);
            let id: Id<Person> = text.parse().unwrap();
            prop_assert_eq!(id.as_str(), text);
        });
    }

    #[test]
    fn a_later_id_sorts_after() {
        proptest!(|(at in 0_u64..(1 << 48) - 1, a: [u8; 10], b: [u8; 10])| {
            let later = at.saturating_add(1);
            prop_assert!(id_text("per", at, a) < id_text("per", later, b));
        });
    }
}
