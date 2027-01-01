//! What can be said about a call to a provider: which one, which step, and how it ended. Nothing
//! here has room for an address, a body or a value, so all of it is safe to log and to show.

use std::fmt;

use jiff::SignedDuration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Service {
    /// One that people sign in with, such as Google.
    SignInProvider,
    /// A program that describes itself at its own address.
    Program,
    Stripe,
    /// The sign-in for all apps of Google that a studio connects.
    GoogleAccount,
    GoogleCalendar,
    GoogleDrive,
    GoogleBusiness,
    Meta,
    Threads,
    Tiktok,
    Youtube,
    Pinterest,
    Linkedin,
    Mailchimp,
    CloudflareEmail,
    Resend,
    AmazonSes,
    /// The storage that keeps the ledger of every change.
    AmazonS3,
    Twilio,
    RealtimeKit,
    CloudflareStream,
    /// Tells a person from a program.
    Turnstile,
    Mindbody,
    Arketa,
    // Parts of the platform. These have no row in `connections`.
    Files,
    /// The bucket that holds backups.
    Archive,
    /// The empty database that backups are tried in.
    TrialRestore,
    /// The database that reports are counted in.
    ReportsCopy,
    PushRelay,
    Broker,
    /// The live deployment, asked by one for tests.
    LiveDeployment,
    Webhook,
    /// The other side of a move, asked whether it is there.
    MoveOther,
    /// Whoever watches over the installation.
    Telemetry,
}

/// What was asked, such as `stripe.create_payment`. Each adapter has a closed list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step(pub &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultKind {
    /// The credentials were refused. A person must act.
    SignIn,
    /// Too many calls. Try later.
    RateLimited,
    /// No answer, a timeout, or the provider's own failure.
    Down,
    /// A clear no: the request is wrong or not allowed.
    Refused,
    NotFound,
    /// An answer we do not understand. It is never taken for an empty one.
    ChangedFormat,
}

impl FaultKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SignIn => "sign_in",
            Self::RateLimited => "rate_limited",
            Self::Down => "down",
            Self::Refused => "refused",
            Self::NotFound => "not_found",
            Self::ChangedFormat => "changed_format",
        }
    }
}

/// A provider's own short code, such as `card_declined`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SafeCode(String);

impl SafeCode {
    /// Takes only what looks like a code, so no message or address slips in.
    pub fn read(text: &str) -> Option<Self> {
        let safe = |byte: u8| byte.is_ascii_alphanumeric() || b"_.:-".contains(&byte);
        let fits = (1..=64).contains(&text.len()) && text.bytes().all(safe);
        fits.then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The code of a fault that a provider only repeats, because it keeps its first answer to a request.
/// It says nothing about how the provider is now.
pub const OLD_FAULT: &str = "repeated_answer";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceFault {
    pub service: Service,
    pub step: Step,
    pub kind: FaultKind,
    pub status: Option<u16>,
    pub code: Option<SafeCode>,
    pub retry_after: Option<SignedDuration>,
}

/// The code of a message that the server of its reader refused.
pub const NOT_DELIVERED: &str = "E_DELIVERY_FAILED";

impl ServiceFault {
    /// Whether it may be about this one request, so that others can go well: one that is still being
    /// worked on, or a message that only its reader does not get.
    pub fn is_about_one(&self) -> bool {
        let is_refused_there = |code: &SafeCode| code.as_str() == NOT_DELIVERED;
        self.is_old()
            || self.status == Some(409)
            || self.code.as_ref().is_some_and(is_refused_there)
    }

    pub fn is_old(&self) -> bool {
        self.code
            .as_ref()
            .is_some_and(|code| code.as_str() == OLD_FAULT)
    }
}

impl fmt::Display for ServiceFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} {}: {:?}", self.service, self.step.0, self.kind)?;
        if let Some(status) = self.status {
            write!(f, " {status}")?;
        }
        if let Some(code) = &self.code {
            write!(f, " {}", code.as_str())?;
        }
        Ok(())
    }
}

impl std::error::Error for ServiceFault {}
impl openmind_core::telemetry::Plain for ServiceFault {
    /// Without the code: it is short, but the other service chose it.
    fn words(&self) -> String {
        let without = Self {
            code: None,
            ..self.clone()
        };
        without.to_string()
    }
}

/// What we know after a write. "Maybe" must be settled by reading back.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub enum Written<T> {
    Done(T),
    Maybe(ServiceFault),
    Not(ServiceFault),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdempotencyKey(pub String);

/// What may happen when the answer to a write is lost. Every write must say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resend {
    /// The provider drops repeats of this key.
    WithKey(IdempotencyKey),
    /// Twice is the same as once, as for most `PUT` and `DELETE`.
    SameResult,
    /// Send once. A lost answer becomes [`Written::Maybe`].
    Never,
    /// The same, but if the provider clearly says that it has too much to do, it was not taken, and
    /// may be sent again.
    OnlyIfBusy,
}

/// How one call ended, after all its tries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallReport {
    pub service: Service,
    pub step: Step,
    pub fault: Option<FaultKind>,
    pub took: SignedDuration,
    pub tries: u8,
}

/// Hears about every call. It feeds a connection's health on the settings page.
pub trait ServiceWatch {
    fn saw(&self, report: CallReport);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_short_and_plain() {
        assert!(SafeCode::read("card_declined").is_some());
        for text in ["", "ana@example.com", "No such customer", &"x".repeat(65)] {
            assert_eq!(SafeCode::read(text), None, "{text}");
        }
    }

    #[test]
    fn what_another_service_chose_stays_here() {
        let fault = ServiceFault {
            service: Service::Webhook,
            step: Step("websites.tell"),
            kind: FaultKind::Refused,
            status: Some(402),
            code: SafeCode::read("13055550147"),
            retry_after: None,
        };
        assert!(fault.to_string().ends_with("402 13055550147"));
        let words = openmind_core::telemetry::Plain::words(&fault);
        assert_eq!(words, "Webhook websites.tell: Refused 402");
    }
}

/// News that a service sends by itself: the signature is wrong, too old, or not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotGenuine;
