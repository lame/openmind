//! Version numbers, compared as <https://semver.org> says.

use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    numbers: [u64; 3],
    /// What stands behind a dash, such as `beta.2`. A version with it comes before the one without.
    before: Vec<Part>,
}

/// Numbers come before words.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Word(String),
}

impl Version {
    /// `2` and `2.0` are read as `2.0.0`.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.split('+').next()?;
        let (numbers, before) = match text.split_once('-') {
            Some((numbers, before)) => (numbers, before.split('.').map(part).collect()),
            None => (text, Vec::new()),
        };
        let mut read = [0; 3];
        let mut places = read.iter_mut();
        for number in numbers.split('.') {
            let is_plain = number.bytes().all(|byte| byte.is_ascii_digit());
            *places.next()? = number.parse().ok().filter(|_| is_plain)?;
        }
        Some(Self {
            numbers: read,
            before,
        })
    }
}

fn part(text: &str) -> Part {
    let number = text.parse().ok();
    number.map_or_else(|| Part::Word(text.to_owned()), Part::Number)
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.numbers.cmp(&other.numbers).then_with(|| {
            match (self.before.is_empty(), other.before.is_empty()) {
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (true, true) | (false, false) => self.before.cmp(&other.before),
            }
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_in_the_order_of_the_standard() {
        let order = [
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1",
            "1.0.1",
            "1.2",
            "1.10.0",
            "2.0.0",
        ];
        let read: Vec<_> = order
            .iter()
            .map(|text| Version::read(text).unwrap())
            .collect();
        assert!(read.is_sorted_by(|one, next| one < next));
        assert_eq!(Version::read("2.0"), Version::read("2.0.0+build.7"));
        for text in ["", "a", "1.", "1.2.3.4", "+1", "1.x"] {
            assert_eq!(Version::read(text), None, "{text}");
        }
    }
}
