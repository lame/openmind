//! One request to the outside, and the port that sends it. Only `ServiceClient` may call it.

use std::borrow::Cow;
use std::fmt::{self, Write};

use async_trait::async_trait;
use jiff::SignedDuration;
use openmind_core::secret::Secret;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

/// An `https` address, built from parts so that nothing in a part can change where it goes.
#[derive(Clone, PartialEq, Eq)]
pub struct Url(String);

impl Url {
    /// Starts from a provider's address, such as `https://api.example.com/v1`. It must be `https`,
    /// or `http` on this machine.
    pub fn parse(text: &str) -> Option<Self> {
        let host = text.strip_prefix("https://").or_else(|| {
            text.strip_prefix("http://")
                .filter(|host| host.starts_with("127.0.0.1:"))
        })?;
        let plain = host.bytes().all(|byte| byte.is_ascii_graphic())
            && !host.contains(['@', '\\', '#', '?']);
        let named = host.starts_with(|first: char| first.is_ascii_alphanumeric());
        (plain && named).then(|| Self(text.trim_end_matches('/').to_owned()))
    }

    /// An address that is written in our own code, so nothing can be wrong with it.
    pub fn fixed(address: &'static str) -> Self {
        Self(address.to_owned())
    }

    /// Adds one step to the path. A `/` in it is encoded, so it stays one step.
    #[must_use]
    pub fn step(mut self, segment: &str) -> Self {
        self.0.push('/');
        // `.` and `..` would mean "here" and "one up".
        let dots = !segment.is_empty() && segment.bytes().all(|byte| byte == b'.');
        if dots {
            self.0.push_str(&segment.replace('.', "%2E"));
        } else {
            encode(segment, &mut self.0);
        }
        self
    }

    #[must_use]
    pub fn query(mut self, name: &str, value: &str) -> Self {
        self.0.push(if self.0.contains('?') { '&' } else { '?' });
        encode(name, &mut self.0);
        self.0.push('=');
        encode(value, &mut self.0);
        self
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An address can hold a person's email or a token, so it is not printed.
impl fmt::Debug for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Url(..)")
    }
}

/// Percent-encodes all but the characters that never need it (RFC 3986, 2.3).
fn encode(text: &str, into: &mut String) {
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            into.push(char::from(byte));
        } else {
            // Writing to a String cannot fail.
            write!(into, "%{byte:02X}").ok();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeaderText {
    Plain(String),
    Secret(Secret),
}

impl HeaderText {
    pub fn reveal(&self) -> &str {
        match self {
            Self::Plain(text) => text,
            Self::Secret(secret) => secret.reveal(),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Body {
    pub content_type: Cow<'static, str>,
    pub bytes: Vec<u8>,
}

impl fmt::Debug for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Body({}, {} bytes)", self.content_type, self.bytes.len())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    pub url: Url,
    pub headers: Vec<(&'static str, HeaderText)>,
    pub body: Option<Body>,
}

impl Request {
    pub fn new(method: Method, url: Url) -> Self {
        Self {
            method,
            url,
            headers: Vec::new(),
            body: None,
        }
    }

    #[must_use]
    pub fn header(mut self, name: &'static str, text: HeaderText) -> Self {
        self.headers.push((name, text));
        self
    }

    /// Sends a value as JSON. It fails only for a type that JSON cannot hold, such as a map whose
    /// keys are not text.
    pub fn json(mut self, value: &impl Serialize) -> Result<Self, serde_json::Error> {
        self.body = Some(Body {
            content_type: Cow::Borrowed("application/json"),
            bytes: serde_json::to_vec(value)?,
        });
        Ok(self)
    }

    /// Sends names and values as a web form, which is how Stripe reads.
    #[must_use]
    pub fn form(mut self, fields: &[(&str, &str)]) -> Self {
        let mut text = String::new();
        for (name, value) in fields {
            if !text.is_empty() {
                text.push('&');
            }
            encode(name, &mut text);
            text.push('=');
            encode(value, &mut text);
        }
        self.body = Some(Body {
            content_type: Cow::Borrowed("application/x-www-form-urlencoded"),
            bytes: text.into_bytes(),
        });
        self
    }
}

/// How long to wait for one answer, and how much of it to take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub deadline: SignedDuration,
    pub max_bytes: usize,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    /// The names in lower case.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Answer {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find_map(|(other, text)| (other == name).then_some(text.as_str()))
    }
}

/// An answer holds people's details, so only its status is printed.
impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Answer({}, {} bytes)", self.status, self.body.len())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoAnswer {
    TimedOut,
    ConnectionLost,
    /// The rest of it was not read.
    TooLarge {
        status: u16,
    },
}

#[async_trait(?Send)]
pub trait Http {
    /// Sends once. It never follows a redirect, because that could carry a secret elsewhere.
    async fn send(&self, request: &Request, limits: Limits) -> Result<Answer, NoAnswer>;
}

#[async_trait(?Send)]
pub trait Pause {
    async fn pause(&self, time: SignedDuration);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url() -> Url {
        Url::parse("https://api.example.com/v1/").unwrap()
    }

    #[test]
    fn a_part_cannot_change_where_the_address_goes() {
        assert_eq!(
            url()
                .step("a/../b?c#d")
                .step("..")
                .query("e mail", "ana+1@example.com&x=1")
                .as_str(),
            "https://api.example.com/v1/a%2F..%2Fb%3Fc%23d/%2E%2E?e%20mail=ana%2B1%40example.com%26x%3D1"
        );
        assert_eq!(
            url().query("a", "1").query("b", "ñ").as_str(),
            "https://api.example.com/v1?a=1&b=%C3%B1"
        );
    }

    #[test]
    fn only_a_plain_https_address_is_taken() {
        for text in [
            "http://api.example.com",
            "https://",
            "https:///path",
            "https://user@example.com",
            "https://example.com/a b",
            "https://example.com\\@evil.example",
            "ftp://example.com",
            "",
        ] {
            assert_eq!(Url::parse(text), None, "{text}");
        }
        assert!(Url::parse("http://127.0.0.1:8080").is_some());
    }

    #[test]
    fn nothing_private_is_printed() {
        let request = Request::new(Method::Post, url().query("email", "ana@example.com"))
            .header(
                "authorization",
                HeaderText::Secret(Secret::new("key-1".into())),
            )
            .form(&[("name", "Ana & Bo")]);
        let printed = format!("{request:?}");
        for private in ["ana", "Ana", "key-1"] {
            assert!(!printed.contains(private), "{printed}");
        }
        assert_eq!(request.body.unwrap().bytes, b"name=Ana%20%26%20Bo");
    }
}
