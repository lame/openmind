//! Addresses of people. They are normalised once, so one address is always the same text, and they
//! never print themselves.

use std::fmt;
use std::str::FromStr;

const LONGEST_EMAIL: usize = 254;

/// An email address in lower case.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Email(String);

/// A phone number in the international form, such as `+13055550123`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Phone(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAnAddress;

impl fmt::Debug for Email {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Email(..)")
    }
}

impl fmt::Debug for Phone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Phone(..)")
    }
}

impl Email {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The mailbox behind it, by which one person with several addresses is known again:
    /// `ana+news@example.com` is that of `ana@example.com`. Only to compare, never to write to.
    pub fn mailbox(&self) -> String {
        let (name, domain) = self.0.rsplit_once('@').unwrap_or((&self.0, ""));
        let name = name.split('+').next().unwrap_or(name);
        if matches!(domain, "gmail.com" | "googlemail.com") {
            format!("{}@gmail.com", name.replace('.', ""))
        } else {
            format!("{name}@{domain}")
        }
    }
}

impl Phone {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for Email {
    type Err = NotAnAddress;

    /// Whether an address exists is known only by writing to it, so this refuses only what can
    /// never be one.
    fn from_str(text: &str) -> Result<Self, NotAnAddress> {
        let text = text.trim().to_lowercase();
        let (name, domain) = text.rsplit_once('@').ok_or(NotAnAddress)?;
        let plain = |part: &str| {
            !part.is_empty()
                && !part.contains(|c: char| {
                    c.is_whitespace() || c.is_control() || "@<>,;\"".contains(c)
                })
        };
        let labels = domain.split('.').count();
        let fits = text.len() <= LONGEST_EMAIL
            && plain(name)
            && plain(domain)
            && labels > 1
            && domain.split('.').all(|label| !label.is_empty());
        fits.then_some(Self(text)).ok_or(NotAnAddress)
    }
}

impl FromStr for Phone {
    type Err = NotAnAddress;

    /// Needs the country's code. Guessing it would send messages to a stranger.
    fn from_str(text: &str) -> Result<Self, NotAnAddress> {
        let digits = text.trim().strip_prefix('+').ok_or(NotAnAddress)?;
        let digits: String = digits.chars().filter(|c| !" -.()".contains(*c)).collect();
        let fits = (8..=15).contains(&digits.len())
            && digits.bytes().all(|byte| byte.is_ascii_digit())
            && !digits.starts_with('0');
        fits.then(|| Self(format!("+{digits}"))).ok_or(NotAnAddress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_address_has_one_form() {
        let email: Email = "  Ana.Diaz@Example.com ".parse().unwrap();
        assert_eq!(email.as_str(), "ana.diaz@example.com");
        let phone: Phone = "+1 (305) 555-0123".parse().unwrap();
        assert_eq!(phone.as_str(), "+13055550123");
        assert_eq!(format!("{email:?} {phone:?}"), "Email(..) Phone(..)");
    }

    #[test]
    fn one_mailbox_can_have_many_addresses() {
        let mailbox = |text: &str| text.parse::<Email>().unwrap().mailbox();
        assert_eq!(mailbox("ana+news@example.com"), "ana@example.com");
        assert_eq!(mailbox("ana.diaz@example.com"), "ana.diaz@example.com");
        let [other, plain] = ["googlemail.com", "gmail.com"].map(|host| format!("@{host}"));
        assert_eq!(mailbox(&format!("An.A+x{other}")), format!("ana{plain}"));
    }

    #[test]
    fn what_can_never_be_an_address_is_refused() {
        let long = format!("{}@example.com", "a".repeat(250));
        for text in [
            "",
            "ana",
            "@example.com",
            "ana@",
            "ana@example",
            "ana@example..com",
            "a b@example.com",
            "a@b@example.com",
            "ana@example.com\nBcc:x@example.com",
            "Ana <ana@example.com>",
            &long,
        ] {
            assert_eq!(text.parse::<Email>(), Err(NotAnAddress), "{text}");
        }
        for text in ["", "305 555 0123", "+0305550123", "+1305", "+1305555012x"] {
            assert_eq!(text.parse::<Phone>(), Err(NotAnAddress), "{text}");
        }
    }
}
