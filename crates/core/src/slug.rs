//! The part of a web address that names a thing: `morning-flow`.

use std::fmt;
use std::str::FromStr;

const LONGEST: usize = 60;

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

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The letter without its accent, for the languages studios have written in so far.
fn plain(letter: char) -> Option<char> {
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
    fn every_name_has_a_slug() {
        let other: Slug = "x".parse().unwrap();
        proptest!(|(name: String)| {
            let slug = Slug::of(&name, &other);
            prop_assert_eq!(slug.as_str().parse::<Slug>(), Ok(slug.clone()));
        });
    }
}
