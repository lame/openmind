//! The posts of a channel, shown on a website.

use std::str::FromStr;

use crate::looks::OtherForm;

/// How many posts a feed may show at once.
pub const MOST_SHOWN: u8 = 24;
const LONGEST_HASHTAG: usize = 100;

/// A hashtag as people type it, with or without the sign, in the form that is kept: small letters
/// and no sign.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hashtag(String);

impl FromStr for Hashtag {
    type Err = OtherForm;

    fn from_str(typed: &str) -> Result<Self, OtherForm> {
        let word = typed.strip_prefix('#').unwrap_or(typed);
        let is_one = !word.is_empty()
            && word.chars().count() <= LONGEST_HASHTAG
            && word.chars().all(is_of_a_name);
        is_one.then(|| Self(word.to_lowercase())).ok_or(OtherForm)
    }
}

impl Hashtag {
    pub fn into_text(self) -> String {
        self.0
    }
}

/// Whether a text has the hashtag, as `Hashtag` keeps it. Networks take small and large
/// letters for the same. A longer hashtag that only begins with it is another one.
pub fn has_hashtag(text: &str, hashtag: &str) -> bool {
    text.match_indices('#').any(|(at, sign)| {
        let (before, rest) = text.split_at(at);
        let name = rest.trim_start_matches(sign);
        let name = name.split(|letter| !is_of_a_name(letter)).next();
        !before.ends_with(char::is_alphanumeric)
            && name.is_some_and(|name| name.to_lowercase() == hashtag)
    })
}

fn is_of_a_name(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::looks::Typable;

    #[test]
    fn a_hashtag_is_kept_without_its_sign_and_in_small_letters() {
        let read = |typed: &str| Hashtag::read(typed).map(Hashtag::into_text);
        for (typed, kept) in [
            (" #PrenatalYoga ", Some("prenatalyoga")),
            ("mañana_2027", Some("mañana_2027")),
            ("", None),
            ("#", None),
            ("two words", None),
            ("#one#two", None),
        ] {
            assert_eq!(read(typed).as_deref(), kept, "{typed}");
        }
        assert_eq!(read(&"x".repeat(101)), None);
    }

    #[test]
    fn a_text_has_a_hashtag_only_as_a_whole_word() {
        for (text, has) in [
            ("Come along #Yoga", true),
            ("#yoga, every day", true),
            ("(#yoga)#more", true),
            ("#yogaday", false),
            ("yoga", false),
            ("page.html#yoga", false),
            ("# yoga", false),
            ("", false),
        ] {
            assert_eq!(has_hashtag(text, "yoga"), has, "{text}");
        }
    }
}
