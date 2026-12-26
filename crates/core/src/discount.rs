//! Codes that make a sale cheaper.

use std::fmt;
use std::num::NonZeroU32;
use std::str::FromStr;

use jiff::Timestamp;

/// Such as `SUMMER-10`. Small and large letters are the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscountCode(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotACode;

impl fmt::Display for NotACode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a code is 3 to 20 letters, digits and dashes, with at least one letter")
    }
}

impl std::error::Error for NotACode {}

impl FromStr for DiscountCode {
    type Err = NotACode;

    fn from_str(text: &str) -> Result<Self, NotACode> {
        let text = text.trim().to_ascii_uppercase();
        let fits = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        // At the desk a code is typed where an amount could be as well.
        let is_code = (3..=20).contains(&text.len())
            && text.bytes().all(fits)
            && text.bytes().any(|byte| byte.is_ascii_uppercase());
        is_code.then_some(Self(text)).ok_or(NotACode)
    }
}

impl DiscountCode {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// When a discount code works, and how often it was used so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiscountFacts {
    pub from: Timestamp,
    /// The first moment it no longer works.
    pub until: Option<Timestamp>,
    pub most: Option<NonZeroU32>,
    pub most_each: Option<NonZeroU32>,
    pub used: u32,
    pub used_by_buyer: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscountProblem {
    NotYet,
    Over,
    UsedUp,
    UsedByYou,
}

pub fn check_discount(facts: &DiscountFacts, now: Timestamp) -> Result<(), DiscountProblem> {
    let reached = |most: Option<NonZeroU32>, used| most.is_some_and(|most| used >= most.get());
    if now < facts.from {
        Err(DiscountProblem::NotYet)
    } else if facts.until.is_some_and(|until| now >= until) {
        Err(DiscountProblem::Over)
    } else if reached(facts.most, facts.used) {
        Err(DiscountProblem::UsedUp)
    } else if reached(facts.most_each, facts.used_by_buyer) {
        Err(DiscountProblem::UsedByYou)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_short_and_is_no_number() {
        let read = |text: &str| text.parse::<DiscountCode>().map(|code| code.0);
        assert_eq!(read(" Summer-10 "), Ok("SUMMER-10".to_owned()));
        for wrong in [
            "",
            "AB",
            "100",
            "10-20",
            "TEN%",
            "A CODE",
            "VERY-LONG-CODE-OF-ALL",
            "ÑAME",
        ] {
            assert_eq!(read(wrong), Err(NotACode), "{wrong}");
        }
    }

    #[test]
    fn a_code_works_in_its_time_and_up_to_its_limits() {
        let (start, end) = (Timestamp::constant(10, 0), Timestamp::constant(20, 0));
        let facts = DiscountFacts {
            from: start,
            until: Some(end),
            most: NonZeroU32::new(5),
            most_each: NonZeroU32::new(1),
            used: 4,
            used_by_buyer: 0,
        };
        assert_eq!(check_discount(&facts, start), Ok(()));
        assert_eq!(
            check_discount(&facts, Timestamp::UNIX_EPOCH),
            Err(DiscountProblem::NotYet)
        );
        assert_eq!(check_discount(&facts, end), Err(DiscountProblem::Over));
        let used_up = DiscountFacts { used: 5, ..facts };
        assert_eq!(
            check_discount(&used_up, start),
            Err(DiscountProblem::UsedUp)
        );
        let again = DiscountFacts {
            used_by_buyer: 1,
            ..facts
        };
        assert_eq!(
            check_discount(&again, start),
            Err(DiscountProblem::UsedByYou)
        );
    }
}
