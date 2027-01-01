//! Money as whole cents, read digit by digit and never through a float.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, de};

/// An amount in whole cents, at most [`Cents::MAX`] either way. `Display` writes plain decimal
/// text, such as `-19.99`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Cents(i64);

impl<'de> Deserialize<'de> for Cents {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Self::new(i64::deserialize(from)?).map_err(de::Error::custom)
    }
}

impl JsonSchema for Cents {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Cents".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "integer",
            "format": Self::FORMAT,
            "description": "Whole cents: 1999 is 19.99",
            "minimum": -Self::MAX.0,
            "maximum": Self::MAX.0,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmountError {
    /// Not a plain decimal of at most 13 whole digits.
    NotAnAmount,
    /// More than two decimals, other than trailing zeros.
    TooPrecise,
    /// Beyond what JavaScript can hold as a whole number.
    TooLarge,
}

impl fmt::Display for AmountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotAnAmount => "not an amount",
            Self::TooPrecise => "an amount has at most two decimals",
            Self::TooLarge => "the amount is too large",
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
        let sign = if negative { "-" } else { "" };
        let cents = format!("{sign}{whole}{decimals:0<2}")
            .parse()
            .map_err(|_| AmountError::NotAnAmount)?;
        Self::new(cents)
    }
}

impl fmt::Display for Cents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let abs = self.0.unsigned_abs();
        let sign = if self.0 < 0 { "-" } else { "" };
        write!(f, "{sign}{}.{:02}", abs / 100, abs % 100)
    }
}

impl From<u32> for Cents {
    fn from(cents: u32) -> Self {
        Self(cents.into())
    }
}

impl Cents {
    /// The largest whole number JavaScript holds exactly, so no amount changes on its way to a
    /// screen.
    pub const MAX: Self = Self((1 << 53) - 1);

    pub const fn new(cents: i64) -> Result<Self, AmountError> {
        if cents.unsigned_abs() > Self::MAX.0.unsigned_abs() {
            return Err(AmountError::TooLarge);
        }
        Ok(Self(cents))
    }

    pub const ZERO: Self = Self(0);

    /// How the API description marks an amount, so that each program gives it a type of its own.
    pub const FORMAT: &str = "cents";

    pub fn get(self) -> i64 {
        self.0
    }

    /// Its size, without the sign.
    pub fn size(self) -> u64 {
        self.0.unsigned_abs()
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn sum(amounts: impl IntoIterator<Item = Self>) -> Result<Self, AmountError> {
        amounts.into_iter().try_fold(Self::ZERO, Self::plus)
    }

    pub fn times(self, count: u32) -> Result<Self, AmountError> {
        Self::new(self.0.saturating_mul(i64::from(count)))
    }

    pub fn plus(self, other: Self) -> Result<Self, AmountError> {
        Self::new(self.0.saturating_add(other.0))
    }

    pub fn minus(self, other: Self) -> Result<Self, AmountError> {
        Self::new(self.0.saturating_sub(other.0))
    }

    #[must_use]
    pub fn negated(self) -> Self {
        Self(self.0.saturating_neg())
    }

    /// US dollars for people to read, such as `-$1,234.56`.
    pub fn to_dollars(self) -> String {
        let abs = self.0.unsigned_abs();
        let sign = if self.0 < 0 { "-" } else { "" };
        format!("{sign}${}.{:02}", with_commas(abs / 100), abs % 100)
    }
}

/// Three capital letters of ISO 4217, such as `USD`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Currency([u8; 3]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoneyError {
    NotACurrency,
    /// Two amounts in different currencies have no sum.
    TwoCurrencies,
    Amount(AmountError),
}

impl fmt::Display for MoneyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotACurrency => f.write_str("a currency is three capital letters"),
            Self::TwoCurrencies => f.write_str("the amounts are in different currencies"),
            Self::Amount(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for MoneyError {}

impl From<AmountError> for MoneyError {
    fn from(error: AmountError) -> Self {
        Self::Amount(error)
    }
}

impl FromStr for Currency {
    type Err = MoneyError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let letters: [u8; 3] = text
            .as_bytes()
            .try_into()
            .map_err(|_| MoneyError::NotACurrency)?;
        if !letters.iter().all(u8::is_ascii_uppercase) {
            return Err(MoneyError::NotACurrency);
        }
        Ok(Self(letters))
    }
}

/// Whose smallest unit is no hundredth, or that have none, such as gold, by ISO 4217. Stripe counts
/// whole ariary too.
const NOT_IN_HUNDREDTHS: [&str; 40] = [
    "BHD", "BIF", "CLF", "CLP", "DJF", "GNF", "IQD", "ISK", "JOD", "JPY", "KMF", "KRW", "KWD",
    "LYD", "MGA", "OMR", "PYG", "RWF", "TND", "UGX", "UYI", "UYW", "VND", "VUV", "XAF", "XAG",
    "XAU", "XBA", "XBB", "XBC", "XBD", "XDR", "XOF", "XPD", "XPF", "XPT", "XSU", "XTS", "XUA",
    "XXX",
];

impl Currency {
    /// Whether [`Cents`] can count it. In any other one an amount would be off by ten times or more
    /// wherever it is read or written as text, so nobody can sell in it.
    pub fn has_cents(self) -> bool {
        !NOT_IN_HUNDREDTHS
            .iter()
            .any(|code| code.as_bytes() == self.0)
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|letter| write!(f, "{}", char::from(*letter)))
    }
}

impl fmt::Debug for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// An amount and its currency, for the places where more than one currency can meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Money {
    pub amount: Cents,
    pub currency: Currency,
}

impl Money {
    pub fn plus(self, other: Self) -> Result<Self, MoneyError> {
        if self.currency != other.currency {
            return Err(MoneyError::TwoCurrencies);
        }
        Ok(Self {
            amount: self.amount.plus(other.amount)?,
            currency: self.currency,
        })
    }
}

fn with_commas(whole: u64) -> String {
    if whole < 1000 {
        return whole.to_string();
    }
    format!("{},{:03}", with_commas(whole / 1000), whole % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cents(text: &str) -> Result<i64, AmountError> {
        text.parse::<Cents>().map(Cents::get)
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
    fn refuses_an_amount_javascript_cannot_hold() {
        let most = Cents::MAX.get();
        assert_eq!(Cents::new(most), Ok(Cents::MAX));
        assert_eq!(Cents::new(-most).map(Cents::get), Ok(-most));
        for beyond in [most + 1, -most - 1, i64::MAX, i64::MIN] {
            assert_eq!(Cents::new(beyond), Err(AmountError::TooLarge));
        }
    }

    #[test]
    fn a_sum_that_is_too_large_is_refused_not_wrapped() {
        let one = Cents::new(1).unwrap();
        assert_eq!(Cents::MAX.plus(one), Err(AmountError::TooLarge));
        assert_eq!(Cents::MAX.negated().minus(one), Err(AmountError::TooLarge));
        assert_eq!(one.minus(one).map(Cents::get), Ok(0));
    }

    #[test]
    fn sums_and_multiples_are_checked_too() {
        let five = Cents::new(5).unwrap();
        assert_eq!(Cents::sum([five, five, five.negated()]), Ok(five));
        assert_eq!(five.times(3).map(Cents::get), Ok(15));
        assert_eq!(Cents::MAX.times(2), Err(AmountError::TooLarge));
        assert_eq!(Cents::sum([Cents::MAX, five]), Err(AmountError::TooLarge));
    }

    #[test]
    fn goes_over_the_wire_as_a_whole_number() {
        let read = |text| serde_json::from_str::<Cents>(text).ok().map(Cents::get);
        assert_eq!(serde_json::to_string(&Cents(1999)).unwrap(), "1999");
        assert_eq!(read("-1999"), Some(-1999));
        for text in ["19.99", "\"1999\"", "9007199254740992"] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn two_currencies_are_never_added() {
        let money = |cents, currency: &str| Money {
            amount: Cents::new(cents).unwrap(),
            currency: currency.parse().unwrap(),
        };
        assert_eq!(money(1, "USD").plus(money(2, "USD")), Ok(money(3, "USD")));
        assert_eq!(
            money(1, "USD").plus(money(2, "EUR")),
            Err(MoneyError::TwoCurrencies)
        );
        for text in ["usd", "US", "USDT", "US1"] {
            assert_eq!(text.parse::<Currency>(), Err(MoneyError::NotACurrency));
        }
    }

    #[test]
    fn only_a_currency_with_hundredths_is_counted_in_cents() {
        let has_cents = |code: &str| code.parse::<Currency>().unwrap().has_cents();
        for code in ["USD", "EUR", "GBP", "MXN", "CAD", "HUF"] {
            assert!(has_cents(code), "{code}");
        }
        for code in ["JPY", "KRW", "CLP", "KWD", "UYW", "XAU", "XXX"] {
            assert!(!has_cents(code), "{code}");
        }
    }

    #[test]
    fn writes_dollars_with_commas() {
        for (amount, expected) in [
            (0, "$0.00"),
            (5, "$0.05"),
            (123_456, "$1,234.56"),
            (99_999, "$999.99"),
            (100_000_000, "$1,000,000.00"),
            (-4025, "-$40.25"),
        ] {
            assert_eq!(Cents::new(amount).unwrap().to_dollars(), expected);
        }
    }

    #[test]
    fn plain_text_reads_back_as_the_same_amount() {
        for amount in [0, 1, 5, 99, 100, 1999, 123_456_789, -1, -1999] {
            assert_eq!(cents(&Cents::new(amount).unwrap().to_string()), Ok(amount));
        }
    }
}
