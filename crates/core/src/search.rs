//! How people are found by what someone types. A person is kept under words, and what is typed is
//! turned into the starts of words the same way.

use crate::contact::{Email, Phone};
use crate::slug::plain;

/// What someone remembers of a phone number is its end.
const ENDS: [usize; 3] = [10, 7, 4];
/// More than anyone types to find one person.
const MOST_STARTS: usize = 4;
/// One letter would find a large part of everyone.
const SHORTEST_START: usize = 2;

/// The words of a name, in small letters without accents.
pub fn words_of_name(name: &str) -> Vec<String> {
    let letters = name.to_lowercase();
    let letters: String = letters
        .chars()
        .filter(|letter| !"'\u{2019}".contains(*letter))
        .map(|letter| plain(letter).unwrap_or(letter))
        .collect();
    letters
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn word_of_email(email: &Email) -> String {
    email.as_str().to_owned()
}

/// The whole number, and its ends.
pub fn words_of_phone(phone: &Phone) -> Vec<String> {
    let digits = phone.as_str().trim_start_matches('+');
    let end = |length: usize| {
        let start = digits.len().checked_sub(length)?;
        digits.get(start..).map(str::to_owned)
    };
    let ends = ENDS.into_iter().filter_map(end);
    let mut words: Vec<_> = std::iter::once(digits.to_owned()).chain(ends).collect();
    words.dedup();
    words
}

/// The starts of words that a person must have, all of them, the longest first. None at all when too
/// little was typed.
pub fn starts(typed: &str) -> Vec<String> {
    let typed = typed.trim();
    let is_number = typed
        .chars()
        .all(|letter| letter.is_ascii_digit() || " +-.()".contains(letter));
    let mut starts = if typed.contains('@') {
        vec![typed.to_lowercase()]
    } else if is_number {
        vec![typed.chars().filter(char::is_ascii_digit).collect()]
    } else {
        words_of_name(typed)
    };
    starts.sort_by_key(|start| std::cmp::Reverse(start.chars().count()));
    let longest = starts.first().map_or(0, |start| start.chars().count());
    // A single sign is a whole word in some languages.
    let long_enough = longest >= SHORTEST_START || !typed.is_ascii();
    starts.truncate(if long_enough { MOST_STARTS } else { 0 });
    starts.retain(|start| !start.is_empty());
    starts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_found_without_its_accents_and_signs() {
        assert_eq!(
            words_of_name("José-María O'Neil"),
            ["jose", "maria", "oneil"]
        );
        assert_eq!(words_of_name("王 芳"), ["王", "芳"]);
        assert_eq!(words_of_name(" - "), Vec::<String>::new());
    }

    #[test]
    fn a_phone_number_is_found_by_its_end() {
        let phone = "+1 305 555 0123".parse().unwrap();
        let words = words_of_phone(&phone);
        assert_eq!(words, ["13055550123", "3055550123", "5550123", "0123"]);
        let short = "+3725550123".parse().unwrap();
        assert_eq!(words_of_phone(&short), ["3725550123", "5550123", "0123"]);
    }

    #[test]
    fn what_is_typed_becomes_starts_of_words() {
        for (typed, expected) in [
            ("Jo Garc\u{ed}a", &["garcia", "jo"][..]),
            ("Ana@Example.com", &["ana@example.com"]),
            ("(305) 555-01", &["30555501"]),
            ("a", &[]),
            ("", &[]),
            ("王", &["王"]),
            ("a b c d ef g", &["ef", "a", "b", "c"]),
        ] {
            assert_eq!(starts(typed), expected, "{typed}");
        }
    }
}
