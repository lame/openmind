//! A language, with or without a region: `en`, `es-US`.

use std::fmt;
use std::str::FromStr;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Locale(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotALocale;

impl fmt::Display for NotALocale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a language such as `en` or `es-US`")
    }
}

impl std::error::Error for NotALocale {}

impl FromStr for Locale {
    type Err = NotALocale;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (language, region) = match text.split_once('-') {
            Some((language, region)) => (language, Some(region)),
            None => (text, None),
        };
        let language_fits = matches!(language.len(), 2 | 3)
            && language.bytes().all(|byte| byte.is_ascii_lowercase());
        let region_fits = region.is_none_or(|region| {
            region.len() == 2 && region.bytes().all(|byte| byte.is_ascii_uppercase())
        });
        if language_fits && region_fits {
            Ok(Self(text.to_owned()))
        } else {
            Err(NotALocale)
        }
    }
}

impl Locale {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for Locale {
    fn default() -> Self {
        Self("en".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_language_and_a_region_are_accepted() {
        for text in ["en", "es", "es-US", "fil"] {
            assert_eq!(text.parse::<Locale>().unwrap().as_str(), text);
        }
        for text in ["", "e", "EN", "es-", "es-us", "es_US", "english", "es-US-x"] {
            assert_eq!(text.parse::<Locale>(), Err(NotALocale), "{text}");
        }
    }
}
