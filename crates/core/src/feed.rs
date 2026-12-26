//! The posts of a channel, shown on a website.

/// How many posts a feed may show at once.
pub const MOST_SHOWN: u8 = 24;
const LONGEST_HASHTAG: usize = 100;

/// A hashtag as people type it, with or without the sign, in the form that is kept: small letters
/// and no sign. `None` if it is no hashtag.
pub fn read_hashtag(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let word = typed.strip_prefix('#').unwrap_or(typed);
    let is_one = !word.is_empty()
        && word.chars().count() <= LONGEST_HASHTAG
        && word.chars().all(is_of_a_name);
    is_one.then(|| word.to_lowercase())
}

/// Whether a text has the hashtag, as `read_hashtag` gives it. Networks take small and large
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

    #[test]
    fn a_hashtag_is_kept_without_its_sign_and_in_small_letters() {
        for (typed, kept) in [
            (" #PrenatalYoga ", Some("prenatalyoga")),
            ("mañana_2027", Some("mañana_2027")),
            ("", None),
            ("#", None),
            ("two words", None),
            ("#one#two", None),
        ] {
            assert_eq!(read_hashtag(typed).as_deref(), kept, "{typed}");
        }
        assert_eq!(read_hashtag(&"x".repeat(101)), None);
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
