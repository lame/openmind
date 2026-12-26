//! The part of a web address that names a thing: `morning-flow`.

use std::fmt;
use std::str::FromStr;

const LONGEST: usize = 60;
/// Leaves room for a dash and a number.
const LONGEST_START: usize = 49;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slug(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotASlug;

impl fmt::Display for NotASlug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a slug is small letters and digits with single dashes")
    }
}

impl std::error::Error for NotASlug {}

impl FromStr for Slug {
    type Err = NotASlug;

    fn from_str(text: &str) -> Result<Self, NotASlug> {
        let fits = |part: &str| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        };
        let good = text.len() <= LONGEST && text.split('-').all(fits);
        good.then(|| Self(text.to_owned())).ok_or(NotASlug)
    }
}

impl Slug {
    /// The slug of a name, or `otherwise` when the name has no letter it can use.
    pub fn of(name: &str, otherwise: &Self) -> Self {
        let plain: String = name
            .to_lowercase()
            .chars()
            .map(|letter| plain(letter).unwrap_or('-'))
            .collect();
        let mut slug = String::new();
        for word in plain.split('-').filter(|word| !word.is_empty()) {
            if slug.len().saturating_add(word.len()) >= LONGEST {
                break;
            }
            if !slug.is_empty() {
                slug.push('-');
            }
            slug.push_str(word);
        }
        slug.parse().unwrap_or_else(|_| otherwise.clone())
    }

    /// This slug, or the first one with a number behind it that is not taken.
    #[must_use]
    pub fn apart_from(self, taken: &[Self]) -> Self {
        if !taken.contains(&self) {
            return self;
        }
        let start = self.0.get(..LONGEST_START).unwrap_or(&self.0);
        let start = start.trim_end_matches('-');
        (2_usize..)
            .take(taken.len().saturating_add(1))
            .map(|number| Self(format!("{start}-{number}")))
            .find(|slug| !taken.contains(slug))
            .unwrap_or(self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The letter without its accent, for the languages studios have written in so far.
pub fn plain(letter: char) -> Option<char> {
    let same = "áaàaâaäaãaåaéeèeêeëeíiìiîiïióoòoôoöoõoúuùuûuüuñnçc";
    let mut pairs = same.chars().zip(same.chars().skip(1)).step_by(2);
    if letter.is_ascii_alphanumeric() {
        return Some(letter);
    }
    pairs.find_map(|(accented, plain)| (accented == letter).then_some(plain))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_name_becomes_its_plain_letters() {
        let studio: Slug = "studio".parse().unwrap();
        for (name, slug) in [
            ("Harbour Yoga", "harbour-yoga"),
            ("  Yoga -- para mamás & bebés! ", "yoga-para-mamas-bebes"),
            ("Niñez 2", "ninez-2"),
            ("瑜伽", "studio"),
            ("", "studio"),
        ] {
            assert_eq!(Slug::of(name, &studio).as_str(), slug, "{name}");
        }
    }

    #[test]
    fn only_plain_words_and_single_dashes_are_a_slug() {
        for text in [
            "",
            "-",
            "a-",
            "-a",
            "a--b",
            "A",
            "a b",
            "é",
            &"a".repeat(61),
        ] {
            assert_eq!(text.parse::<Slug>(), Err(NotASlug), "{text}");
        }
    }

    #[test]
    fn a_taken_slug_gets_the_next_number() {
        let slug = |text: &str| text.parse::<Slug>().unwrap();
        let taken = [slug("flow"), slug("flow-2")];
        assert_eq!(slug("flow").apart_from(&taken), slug("flow-3"));
        assert_eq!(slug("rest").apart_from(&taken), slug("rest"));
        let long = slug(&format!("{}-b", "a".repeat(58)));
        let next = long.clone().apart_from(std::slice::from_ref(&long));
        assert_eq!(next, slug(&format!("{}-2", "a".repeat(49))));
        let dash = slug(&format!("{}-bbbbbbbb", "a".repeat(48)));
        let next = dash.clone().apart_from(std::slice::from_ref(&dash));
        assert_eq!(next, slug(&format!("{}-2", "a".repeat(48))));
    }

    #[test]
    fn every_name_has_a_slug() {
        let other: Slug = "x".parse().unwrap();
        proptest!(|(name: String)| {
            let slug = Slug::of(&name, &other);
            prop_assert_eq!(slug.as_str().parse::<Slug>(), Ok(slug.clone()));
        });
    }
}
