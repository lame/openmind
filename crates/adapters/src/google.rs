//! Google, for the apps that a studio connects.
//!
//! Written from the types of Google's own libraries for Node, `google-auth-library` 11.4.1 and
//! `@googleapis/calendar` 20.2.0. Not tried against Google itself yet:
//! docs/design/13-open-points.md.

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jiff::SignedDuration;
use openmind_core::linked::Registration;
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_ports::http::{Answer, HeaderText, Method, Request, Url};
use openmind_ports::linked::{AccessKey, AppCode, AppSignIn, Granted, OutsideAccount, Renewed};
use openmind_ports::service::{FaultKind, Resend, SafeCode, Service, ServiceFault, Step, Written};
use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::client::{Outside, Profile, ServiceClient, kind_of};

mod calendar;
mod drive;
#[cfg(test)]
mod tests;

pub use calendar::GoogleCalendar;
pub use drive::GoogleDrive;

const TOKEN: &str = "https://oauth2.googleapis.com/token";
const REVOKE: &str = "https://oauth2.googleapis.com/revoke";

const EXCHANGE: Step = Step("google.exchange_code");
const RENEW: Step = Step("google.renew_access");
const GIVE_BACK: Step = Step("google.give_back_access");

/// Signs in to the account of a studio, for its apps.
#[derive(Clone, Debug)]
pub struct GoogleSignIn {
    client: ServiceClient,
    outside: Outside,
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    /// In seconds.
    expires_in: u32,
    refresh_token: Option<String>,
    #[serde(default)]
    scope: String,
    id_token: Option<String>,
}

#[derive(Deserialize)]
struct Refusal {
    error: String,
}

/// Who the token is about. It came straight from Google over HTTPS, so its signature adds nothing.
#[derive(Deserialize)]
struct Claims {
    sub: String,
    #[serde(default)]
    email: String,
}

fn word(answer: &Answer) -> Option<SafeCode> {
    let refusal: Refusal = serde_json::from_slice(&answer.body).ok()?;
    SafeCode::read(&refusal.error)
}

/// `invalid_grant` is about the person's yes, and a new one mends it. `invalid_client` and the like
/// are about the app that is registered.
fn kind(answer: &Answer) -> FaultKind {
    match kind_of(answer.status) {
        FaultKind::Refused | FaultKind::SignIn => {
            if word(answer) == SafeCode::read("invalid_grant") {
                FaultKind::SignIn
            } else {
                FaultKind::Refused
            }
        }
        other @ (FaultKind::RateLimited
        | FaultKind::Down
        | FaultKind::NotFound
        | FaultKind::ChangedFormat) => other,
    }
}

#[derive(Deserialize)]
struct ApiRefusal {
    error: RefusalFacts,
}

#[derive(Deserialize)]
struct RefusalFacts {
    #[serde(default)]
    errors: Vec<Reason>,
}

#[derive(Deserialize)]
struct Reason {
    reason: String,
}

fn reason(answer: &Answer) -> Option<SafeCode> {
    let refusal: ApiRefusal = serde_json::from_slice(&answer.body).ok()?;
    SafeCode::read(&refusal.error.errors.first()?.reason)
}

/// Google says 403 for three things: too many calls, a right that is missing, and an interface that
/// is turned off for the registered app.
fn api_kind(answer: &Answer) -> FaultKind {
    let reason = reason(answer);
    match (answer.status, reason.as_ref().map_or("", SafeCode::as_str)) {
        (403, "rateLimitExceeded" | "userRateLimitExceeded" | "quotaExceeded") => {
            FaultKind::RateLimited
        }
        (403, "insufficientPermissions") => FaultKind::SignIn,
        (403, _) => FaultKind::Refused,
        (410, _) => FaultKind::NotFound,
        (status, _) => kind_of(status),
    }
}

fn request(method: Method, url: Url, access: &Secret) -> Request {
    let key = Secret::new(format!("Bearer {}", access.reveal()));
    Request::new(method, url).header("authorization", HeaderText::Secret(key))
}

fn changed(service: Service, step: Step) -> ServiceFault {
    ServiceFault {
        service,
        step,
        kind: FaultKind::ChangedFormat,
        status: None,
        code: None,
        retry_after: None,
    }
}

fn account(token: &str) -> Option<OutsideAccount> {
    let claims = URL_SAFE_NO_PAD.decode(token.split('.').nth(1)?).ok()?;
    let claims: Claims = serde_json::from_slice(&claims).ok()?;
    (!claims.sub.is_empty()).then_some(OutsideAccount {
        id: claims.sub,
        name: claims.email,
    })
}

/// Short enough that a turn of a connection, with a write that has just begun, ends in the time that
/// the runner has for it.
fn profile(service: Service) -> Profile {
    Profile {
        try_deadline: SignedDuration::from_secs(5),
        total_deadline: SignedDuration::from_secs(8),
        tries: 2,
        ..Profile::of(service)
    }
}

impl GoogleSignIn {
    pub fn new(outside: Outside) -> Self {
        let profile = Profile {
            read_kind: kind,
            read_code: word,
            ..profile(Service::GoogleAccount)
        };
        Self {
            client: ServiceClient::new(outside.clone(), profile),
            outside,
        }
    }

    fn keys(&self, tokens: &Tokens) -> Renewed {
        let lasts = SignedDuration::from_secs(i64::from(tokens.expires_in));
        Renewed {
            access: AccessKey {
                key: Secret::new(tokens.access_token.clone()),
                until: Some(after(self.outside.clock.now(), lasts)),
            },
            lasting: tokens.refresh_token.clone().map(Secret::new),
        }
    }
}

#[async_trait(?Send)]
impl AppSignIn for GoogleSignIn {
    async fn exchange(&self, code: &AppCode) -> Result<Granted, ServiceFault> {
        let request = Request::new(Method::Post, Url::fixed(TOKEN)).form(&[
            ("grant_type", "authorization_code"),
            ("code", code.code.reveal()),
            ("redirect_uri", &code.return_address),
            ("client_id", &code.registration.id),
            ("client_secret", code.registration.secret.reveal()),
            ("code_verifier", code.verifier.reveal()),
        ]);
        let written = self.client.write(EXCHANGE, request, Resend::Never).await;
        let tokens: Tokens = match written {
            Written::Done(tokens) => tokens,
            // The person can only begin again, whether or not the code was used.
            Written::Maybe(fault) | Written::Not(fault) => return Err(fault),
        };
        let account = tokens.id_token.as_deref().and_then(account);
        // Without a lasting key, all would end in an hour.
        let is_whole = tokens.refresh_token.is_some();
        let account = account.filter(|_| is_whole);
        Ok(Granted {
            account: account.ok_or_else(|| changed(Service::GoogleAccount, EXCHANGE))?,
            keys: self.keys(&tokens),
            rights: tokens.scope.split(' ').map(str::to_owned).collect(),
        })
    }

    async fn renew(
        &self,
        registration: &Registration,
        lasting: &Secret,
    ) -> Result<Renewed, ServiceFault> {
        let request = Request::new(Method::Post, Url::fixed(TOKEN)).form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", lasting.reveal()),
            ("client_id", &registration.id),
            ("client_secret", registration.secret.reveal()),
        ]);
        // Google keeps the lasting key as it is, so asking twice does no harm.
        let written = self
            .client
            .write::<Tokens>(RENEW, request, Resend::SameResult)
            .await;
        match written {
            Written::Done(tokens) => Ok(self.keys(&tokens)),
            Written::Maybe(fault) | Written::Not(fault) => Err(fault),
        }
    }

    async fn give_back(&self, lasting: &Secret) -> Written<()> {
        let request = Request::new(Method::Post, Url::fixed(REVOKE));
        let request = request.form(&[("token", lasting.reveal())]);
        let written = self
            .client
            .write::<IgnoredAny>(GIVE_BACK, request, Resend::SameResult)
            .await;
        match written {
            Written::Done(_) => Written::Done(()),
            // It was given back before, by us or by the person.
            Written::Maybe(fault) | Written::Not(fault)
                if fault.code == SafeCode::read("invalid_token") =>
            {
                Written::Done(())
            }
            Written::Maybe(fault) => Written::Maybe(fault),
            Written::Not(fault) => Written::Not(fault),
        }
    }
}
