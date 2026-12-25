//! Money as whole cents, read digit by digit and never through a float.

use std::fmt;
use std::str::FromStr;

/// An amount in whole cents. `Display` writes plain decimal text, such as `-19.99`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cents(pub i64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmountError {
    /// Not a plain decimal of at most 13 whole digits.
    NotAnAmount,
    /// More than two decimals, other than trailing zeros.
    TooPrecise,
}

impl fmt::Display for AmountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotAnAmount => "not an amount",
            Self::TooPrecise => "an amount has at most two decimals",
        })
    }
}

impl std::error::Error for AmountError {}

const MAX_WHOLE_DIGITS: usize = 13;

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

impl FromStr for Cents {
    type Err = AmountError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        let (negative, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (whole, fraction) = match digits.split_once('.') {
            Some((_, "")) => return Err(AmountError::NotAnAmount),
            Some(parts) => parts,
            None => (digits, "0"),
        };
        if !all_digits(whole) || whole.len() > MAX_WHOLE_DIGITS || !all_digits(fraction) {
            return Err(AmountError::NotAnAmount);
        }
        let decimals = fraction.trim_end_matches('0');
        if decimals.len() > 2 {
            return Err(AmountError::TooPrecise);
        }
        let cents = format!("{whole}{decimals:0<2}")
            .parse::<i64>()
            .map_err(|_| AmountError::NotAnAmount)?;
        Ok(Self(if negative { -cents } else { cents }))
    }
}

impl fmt::Display for Cents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let abs = self.0.unsigned_abs();
        let sign = if self.0 < 0 { "-" } else { "" };
        write!(f, "{sign}{}.{:02}", abs / 100, abs % 100)
    }
}

impl Cents {
    /// US dollars for people to read, such as `-$1,234.56`.
    pub fn to_dollars(self) -> String {
        let abs = self.0.unsigned_abs();
        let sign = if self.0 < 0 { "-" } else { "" };
        format!("{sign}${}.{:02}", with_commas(abs / 100), abs % 100)
    }
}

fn with_commas(whole: u64) -> String {
    let digits = whole.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cents(text: &str) -> Result<i64, AmountError> {
        text.parse::<Cents>().map(|amount| amount.0)
    }

    #[test]
    fn reads_plain_decimals() {
        for (text, expected) in [
            ("19.99", 1999),
            ("0.1", 10),
            ("25", 2500),
            ("130.5", 13050),
            ("  12.34 ", 1234),
            ("1.2300", 123),
            ("-12.34", -1234),
            ("-0.00", 0),
            ("9999999999999.99", 999_999_999_999_999),
        ] {
            assert_eq!(cents(text), Ok(expected), "{text}");
        }
    }

    #[test]
    fn refuses_what_would_need_rounding() {
        for text in ["1.005", "0.001", "-1.239"] {
            assert_eq!(cents(text), Err(AmountError::TooPrecise), "{text}");
        }
    }

    #[test]
    fn refuses_anything_that_is_not_a_plain_decimal() {
        for text in [
            "",
            " ",
            "abc",
            "1,234.00",
            ".5",
            "5.",
            "+5",
            "1e3",
            "--1",
            "1.2.3",
            "$5",
            "-",
            "99999999999999",
        ] {
            assert_eq!(cents(text), Err(AmountError::NotAnAmount), "{text}");
        }
    }

    #[test]
    fn writes_dollars_with_commas() {
        for (amount, expected) in [
            (0, "$0.00"),
            (5, "$0.05"),
            (123_456, "$1,234.56"),
            (100_000_000, "$1,000,000.00"),
            (-4025, "-$40.25"),
        ] {
            assert_eq!(Cents(amount).to_dollars(), expected);
        }
    }

    #[test]
    fn plain_text_reads_back_as_the_same_amount() {
        for amount in [0, 1, 5, 99, 100, 1999, 123_456_789, -1, -1999] {
            assert_eq!(cents(&Cents(amount).to_string()), Ok(amount));
        }
    }
}
