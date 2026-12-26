//! Which of ours an outside person or name is.

use crate::search::words_of_name;

/// Whether two names are of one person: the same words, in any order, so `Diaz, Ana` is `Ana Diaz`.
pub fn is_same_name(one: &str, other: &str) -> bool {
    let sorted = |name| {
        let mut words = words_of_name(name);
        words.sort_unstable();
        words
    };
    let one = sorted(one);
    !one.is_empty() && one == sorted(other)
}

/// The one of ours that an outside name most likely means, for a person to confirm: the one with
/// the same words, or the only one that shares at least half of all their words. A pass for ten
/// classes is never one for five.
pub fn suggest<'a, T>(name: &str, ours: &'a [(T, Vec<String>)]) -> Option<&'a T> {
    let mut best: Option<(usize, &T)> = None;
    let mut is_shared = false;
    for (one, names) in ours {
        let fit = names.iter().map(|own| likeness(name, own)).max();
        let Some(fit) = fit.filter(|fit| *fit >= HALF) else {
            continue;
        };
        match best {
            Some((most, _)) if most > fit => {}
            Some((most, _)) if most == fit => is_shared = true,
            Some(_) | None => {
                best = Some((fit, one));
                is_shared = false;
            }
        }
    }
    best.filter(|_| !is_shared).map(|(_, one)| one)
}

const HALF: usize = 50;

/// How many of all the words of two names are in both, in a hundred.
fn likeness(one: &str, other: &str) -> usize {
    let (one, other) = (words_of_name(one), words_of_name(other));
    let numbers = |words: &[String]| -> Vec<String> {
        let is_number = |word: &&String| word.starts_with(|sign: char| sign.is_ascii_digit());
        words.iter().filter(is_number).cloned().collect()
    };
    let (mine, others) = (numbers(&one), numbers(&other));
    if !mine.is_empty() && !others.is_empty() && mine != others {
        return 0;
    }
    let shared = one.iter().filter(|word| other.contains(word)).count();
    let all = one.len().saturating_add(other.len()).saturating_sub(shared);
    shared.saturating_mul(100).checked_div(all).unwrap_or(0)
}

/// What to do with a value that both systems may have changed since it was brought over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merged {
    /// The other system says nothing new.
    Keep,
    Take,
    /// Both changed it, and not to the same.
    Ask,
}

pub fn merge<T: PartialEq>(before: &T, theirs: &T, ours: &T) -> Merged {
    if theirs == before || theirs == ours {
        Merged::Keep
    } else if ours == before {
        Merged::Take
    } else {
        Merged::Ask
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_the_same_in_any_order() {
        assert!(is_same_name("Díaz, Ana", "ana diaz"));
        assert!(!is_same_name("Ana Diaz", "Ana Maria Diaz"));
        assert!(!is_same_name("", ""));
    }

    #[test]
    fn a_name_is_suggested_when_only_one_is_close() {
        let ours = [
            (
                "flow",
                vec!["Morning Flow".to_owned(), "Flujo matutino".to_owned()],
            ),
            ("yin", vec!["Yin Yoga".to_owned()]),
            ("hot", vec!["Hot Yoga".to_owned()]),
        ];
        assert_eq!(suggest("morning flow", &ours), Some(&"flow"));
        assert_eq!(suggest("Yin Yoga 60", &ours), Some(&"yin"));
        // As near to one as to the other.
        assert_eq!(suggest("Yoga", &ours), None);
        assert_eq!(suggest("Barre", &ours), None);
        let passes = [("five", vec!["5 class pass".to_owned()])];
        assert_eq!(suggest("10 class pass", &passes), None);
        assert_eq!(suggest("5 classes pass", &passes), Some(&"five"));
    }

    #[test]
    fn only_a_change_on_both_sides_is_a_question() {
        assert_eq!(merge(&1, &1, &2), Merged::Keep);
        assert_eq!(merge(&1, &2, &1), Merged::Take);
        assert_eq!(merge(&1, &2, &2), Merged::Keep);
        assert_eq!(merge(&1, &2, &3), Merged::Ask);
    }
}
