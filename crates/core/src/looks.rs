//! What people type that has a form of its own, such as an email address or a day. Each form is
//! written down once here: as the type that reads it, and as a pattern for whoever has to tell a
//! person before it is sent. A test in the web app holds the two against each other.

use std::borrow::Cow;
use std::marker::PhantomData;
use std::str::FromStr;

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

use crate::contact::{Email, Phone};
use crate::desk_computer::DeskPin;
use crate::discount::DiscountCode;
use crate::feed::Hashtag;
use crate::gift_card::GiftCode;
use crate::locale::Locale;
use crate::money::Currency;
use crate::site::CalledAddress;
use crate::slug::Slug;
use crate::texting::{AccountSid, KeySid, ServiceSid};
use crate::variable::Deployment;
use crate::zone::Zone;

/// How a text looks that can be read as something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looks {
    /// Names the form, so that an app can say in words what is asked for.
    pub kind: &'static str,
    /// For JavaScript with the flag `u`, after the spaces around the text are gone. It never refuses
    /// what the type takes. Where it lets something through that the type refuses, `is_whole` says so.
    pub pattern: &'static str,
    pub longest: usize,
    /// The pattern and the type always agree.
    pub is_whole: bool,
}

/// Something that is read from what a person typed.
pub trait Typable: Sized {
    const LOOKS: Looks;
    /// `None` for what it cannot be.
    fn read(typed: &str) -> Option<Self>;
}

/// For the description of a field that is a `T` already: `#[schemars(with = "As<Date>")]`.
#[derive(Debug)]
pub struct As<T>(PhantomData<fn() -> T>);

impl<T: Typable> JsonSchema for As<T> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        T::LOOKS.kind.into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "maxLength": T::LOOKS.longest,
            "pattern": T::LOOKS.pattern,
            "x-typed": T::LOOKS.kind,
        })
    }
}

/// For the description of words inside a list: up to so many letters, and some.
#[derive(Debug)]
pub struct Words<const MAX: usize>;

impl<const MAX: usize> JsonSchema for Words<MAX> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("Words{MAX}").into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "string", "minLength": 1, "maxLength": MAX, "x-typed": "line" })
    }
}

/// The same on several lines, which may be empty.
#[derive(Debug)]
pub struct WordsInLines<const MAX: usize>;

impl<const MAX: usize> JsonSchema for WordsInLines<MAX> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("WordsInLines{MAX}").into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "string", "maxLength": MAX, "x-typed": "lines" })
    }
}

const fn looks(kind: &'static str, pattern: &'static str, longest: usize) -> Looks {
    Looks {
        kind,
        pattern,
        longest,
        is_whole: true,
    }
}

const fn about(kind: &'static str, pattern: &'static str, longest: usize) -> Looks {
    Looks {
        is_whole: false,
        ..looks(kind, pattern, longest)
    }
}

macro_rules! typable {
    ($($kind:ty: $looks:expr;)*) => {
        $(impl Typable for $kind {
            const LOOKS: Looks = $looks;

            fn read(typed: &str) -> Option<Self> {
                typed.trim().parse().ok()
            }
        })*

        /// Every form that is written down here, to try each of them.
        #[must_use]
        pub fn forms() -> Vec<Form> {
            vec![$(form::<$kind>(),)* form::<Date>(), form::<Time>()]
        }
    };
}

/// One of the forms, without its type.
#[derive(Clone, Copy, Debug)]
pub struct Form {
    pub looks: Looks,
    /// Whether the type can be read from this.
    pub reads: fn(&str) -> bool,
}

fn form<T: Typable>() -> Form {
    Form {
        looks: T::LOOKS,
        reads: |typed| T::read(typed).is_some(),
    }
}

typable! {
    Email: looks(
        "email",
        r#"^[^\s\x00-\x1f\x7f-\x9f@<>,;"]+@[^\s\x00-\x1f\x7f-\x9f@<>,;".]+(\.[^\s\x00-\x1f\x7f-\x9f@<>,;".]+)+$"#,
        254,
    );
    Phone: looks("phone", r"^\+[ .()\-]*[1-9](?:[ .()\-]*[0-9]){7,14}[ .()\-]*$", 60);
    Slug: looks("slug", r"^[a-z0-9]+(-[a-z0-9]+)*$", 60);
    Locale: looks("language", r"^[a-z]{2,3}(-[A-Z]{2})?$", 6);
    Zone: about("time_zone", r"^[A-Za-z0-9_+\-]+(/[A-Za-z0-9_+\-]+)*$", 60);
    Currency: looks("currency", r"^[A-Z]{3}$", 3);
    DiscountCode: looks("discount_code", r"^(?=.*[A-Za-z])[A-Za-z0-9\-]{3,20}$", 20);
    Deployment: looks("deployment", r"^[a-z0-9]([a-z0-9\-]*[a-z0-9])?$", 63);
    CalledAddress: about("web_address", r"^https://[^\s/?#\\@]+(/[^\s?#\\@]*)?$", 500);
    WebAddress: looks(
        "web_address",
        r"^https://(?=[^/?#]*\.)[\p{Alphabetic}\p{N}\-.:]+([/?#][^\s\x00-\x1f\x7f-\x9f]*)?$",
        500,
    );
    Country: looks("country", r"^[A-Z]{2}$", 2);
    Hashtag: looks("hashtag", r"^#?[\p{Alphabetic}\p{N}_]{1,100}$", 101);
    AccountSid: looks("text_account", r"^AC[0-9A-Fa-f]{32}$", 34);
    KeySid: looks("text_key", r"^SK[0-9A-Fa-f]{32}$", 34);
    ServiceSid: looks("text_service", r"^MG[0-9A-Fa-f]{32}$", 34);
    Timestamp: about(
        "moment",
        r"^[0-9]{4}-[0-9]{2}-[0-9]{2}[Tt ][0-9]{2}(:?[0-9]{2}){0,2}([.,][0-9]+)?([Zz]|[+\-][0-9:]+)$",
        40,
    );
    GiftCode: looks("gift_code", r"^[ \-]*([0-9A-Za-z][ \-]*){16}$", 60);
    EmailedCode: looks("emailed_code", r"^[\p{White_Space}\-]*([0-9][\p{White_Space}\-]*){8}$", 20);
    AppCode: looks("app_code", r"^\p{White_Space}*([0-9]\p{White_Space}*){6}$", 20);
    DeskPin: looks("desk_pin", r"^[0-9]{6}$", 6);
    RecoveryCode: looks("recovery_code", r"^[^0-9A-Za-z]*([0-9A-Za-z][^0-9A-Za-z]*){16}$", 60);
    Color: looks("color", r"^#[0-9A-Fa-f]{6}$", 7);
}

/// `2027-01-08`. The day itself has more ways to be written, which nobody types.
impl Typable for Date {
    const LOOKS: Looks = about(
        "day",
        r"^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$",
        10,
    );

    fn read(typed: &str) -> Option<Self> {
        let typed = typed.trim();
        let is_plain = typed.len() == 10 && !typed.starts_with(['+', '-']);
        is_plain.then(|| typed.parse().ok()).flatten()
    }
}

/// `09:30`, or with seconds, as some browsers send it.
impl Typable for Time {
    const LOOKS: Looks = looks("time", r"^([01][0-9]|2[0-3]):[0-5][0-9](:[0-5][0-9])?$", 8);

    fn read(typed: &str) -> Option<Self> {
        let typed = typed.trim();
        let parts: Vec<_> = typed.split(':').collect();
        let is_two = |part: &&str| part.len() == 2 && part.bytes().all(|one| one.is_ascii_digit());
        let is_plain = matches!(parts.len(), 2 | 3)
            && parts.iter().all(is_two)
            // A second that some clocks add, and no plan has.
            && parts.get(2).is_none_or(|seconds| *seconds < "60");
        is_plain.then(|| typed.parse().ok()).flatten()
    }
}

/// A page on the web. Only `https`, so a link never runs a script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebAddress(String);

/// Such as `#336699`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Color(String);

/// Eight digits from an email. Spaces and dashes between them do not matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmailedCode;

/// Six digits that an authenticator app shows. Spaces between them do not matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppCode;

/// Sixteen letters and digits for the day the phone is lost. Whatever stands between them does not matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryCode;

/// Two letters, such as `US`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Country(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtherForm;

impl FromStr for WebAddress {
    type Err = OtherForm;

    fn from_str(text: &str) -> Result<Self, OtherForm> {
        let rest = text.strip_prefix("https://").ok_or(OtherForm)?;
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let fits = |letter: char| letter.is_alphanumeric() || matches!(letter, '-' | '.' | ':');
        let good = text.chars().count() <= Self::LOOKS.longest
            && !text.contains(|letter: char| letter.is_whitespace() || letter.is_control())
            && host.contains('.')
            && host.chars().all(fits);
        good.then(|| Self(text.to_owned())).ok_or(OtherForm)
    }
}

impl FromStr for Color {
    type Err = OtherForm;

    fn from_str(text: &str) -> Result<Self, OtherForm> {
        let hex = text.strip_prefix('#').ok_or(OtherForm)?;
        let good = hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
        good.then(|| Self(text.to_owned())).ok_or(OtherForm)
    }
}

impl FromStr for EmailedCode {
    type Err = OtherForm;

    fn from_str(text: &str) -> Result<Self, OtherForm> {
        let is_code = are_digits(text, 8, |one| one.is_whitespace() || one == '-');
        (is_code && text.chars().count() <= Self::LOOKS.longest)
            .then_some(Self)
            .ok_or(OtherForm)
    }
}

/// Whether these are so many digits, apart from what does not matter.
fn are_digits(text: &str, count: usize, is_between: impl Fn(char) -> bool) -> bool {
    let digits: Vec<_> = text.chars().filter(|one| !is_between(*one)).collect();
    digits.len() == count && digits.iter().all(char::is_ascii_digit)
}

impl FromStr for AppCode {
    type Err = OtherForm;

    fn from_str(text: &str) -> Result<Self, OtherForm> {
        let is_code = are_digits(text, 6, char::is_whitespace);
        (is_code && text.chars().count() <= Self::LOOKS.longest)
            .then_some(Self)
            .ok_or(OtherForm)
    }
}

impl FromStr for RecoveryCode {
    type Err = OtherForm;

    fn from_str(text: &str) -> Result<Self, OtherForm> {
        let letters = text.chars().filter(char::is_ascii_alphanumeric).count();
        (letters == 16 && text.chars().count() <= Self::LOOKS.longest)
            .then_some(Self)
            .ok_or(OtherForm)
    }
}

impl FromStr for Country {
    type Err = OtherForm;

    fn from_str(text: &str) -> Result<Self, OtherForm> {
        let good = text.len() == 2 && text.bytes().all(|byte| byte.is_ascii_uppercase());
        good.then(|| Self(text.to_owned())).ok_or(OtherForm)
    }
}

impl Country {
    pub fn into_text(self) -> String {
        self.0
    }
}

impl WebAddress {
    pub fn into_text(self) -> String {
        self.0
    }
}

impl Color {
    pub fn into_text(self) -> String {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_and_a_time_are_written_one_way() {
        for text in ["2027-01-08", " 2027-12-31 "] {
            assert!(Date::read(text).is_some(), "{text}");
        }
        for text in [
            "",
            "20270108",
            "2027-1-8",
            "2027-02-30",
            "2027-01-08T10:00",
            "8/1/2027",
        ] {
            assert_eq!(Date::read(text), None, "{text}");
        }
        for text in ["09:30", "23:59:59"] {
            assert!(Time::read(text).is_some(), "{text}");
        }
        for text in ["", "9:30", "0930", "24:00", "09:30:60", "T09:30", "09:3a"] {
            assert_eq!(Time::read(text), None, "{text}");
        }
    }

    #[test]
    fn a_link_is_a_safe_page_with_a_name() {
        for text in [
            "https://example.com",
            "https://example.com:8443/a?b=c#d",
            "https://niño.example",
        ] {
            assert!(WebAddress::read(text).is_some(), "{text}");
        }
        for text in [
            "",
            "http://example.com",
            "https://example",
            "https://a.b/c d",
            "https://a@b.c",
            "javascript:1",
        ] {
            assert_eq!(WebAddress::read(text), None, "{text}");
        }
    }

    #[test]
    fn a_color_is_six_digits_after_its_sign() {
        assert!(Color::read("#33aaFF").is_some());
        for text in ["", "336699", "#36", "#33669g", "#3366990"] {
            assert_eq!(Color::read(text), None, "{text}");
        }
    }
}
