//! Signing in with another service (`OpenID` Connect): which ones there are, and what their answer
//! says about a person.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jiff::{SignedDuration, Timestamp};
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::DecodePrivateKey;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::contact::Email;
use crate::keys::same;
use crate::secret::Secret;
use crate::sign_in::after;

/// A new one is a line here, and what it is in [`Provider::facts`].
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Google,
    Apple,
}

/// What we need to know about a service. Each publishes it under
/// `/.well-known/openid-configuration`.
#[derive(Clone, Copy, Debug)]
pub struct ProviderFacts {
    pub name: &'static str,
    pub issuer: &'static str,
    /// Where the person goes to say yes.
    pub authorize: &'static str,
    /// Where we change their code for an answer.
    pub token: &'static str,
    pub scope: &'static str,
    /// How the person comes back to us.
    pub returns: Returns,
    /// Whether every address that it calls verified is the person's own today.
    pub vouches_for: VouchesFor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Returns {
    /// The browser goes straight to our page. The code stands after the `#`, so it is in no log.
    Fragment,
    /// The service has its own page post a form to us.
    FormPost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VouchesFor {
    EveryAddress,
    /// Only mailboxes that it runs itself: at this domain, and those of companies it names.
    /// Others were checked once, and may have a new owner.
    ItsOwnMailboxes(&'static str),
}

impl Provider {
    pub const ALL: [Self; 2] = [Self::Google, Self::Apple];

    pub fn facts(self) -> ProviderFacts {
        match self {
            Self::Google => ProviderFacts {
                name: "Google",
                issuer: "https://accounts.google.com",
                authorize: "https://accounts.google.com/o/oauth2/v2/auth",
                token: "https://oauth2.googleapis.com/token",
                scope: "openid email profile",
                returns: Returns::Fragment,
                vouches_for: VouchesFor::ItsOwnMailboxes("gmail.com"),
            },
            Self::Apple => ProviderFacts {
                name: "Apple",
                issuer: "https://appleid.apple.com",
                authorize: "https://appleid.apple.com/auth/authorize",
                token: "https://appleid.apple.com/auth/token",
                scope: "openid email name",
                // The only way in which Apple gives the address.
                returns: Returns::FormPost,
                vouches_for: VouchesFor::EveryAddress,
            },
        }
    }
}

/// Who someone is, in the words of the service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub provider: Provider,
    /// Its own lasting id for the person. An address can change, this does not.
    pub subject: String,
    pub email: Option<Vouched>,
    pub given_name: String,
    pub family_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vouched {
    pub email: Email,
    /// Enough to open what already belongs to this address, and not only something new.
    pub surely_theirs: bool,
}

/// What the answer must have been made for.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    pub provider: Provider,
    pub client_id: &'a str,
    pub nonce: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadAnswer {
    Unreadable,
    ForSomethingElse,
    TooOld,
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    aud: Audience,
    exp: i64,
    sub: String,
    nonce: Option<String>,
    email: Option<String>,
    email_verified: Option<YesOrNo>,
    /// The company that runs the mailbox at Google.
    hd: Option<String>,
    #[serde(default)]
    given_name: String,
    #[serde(default)]
    family_name: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Audience {
    One(String),
    Several(Vec<String>),
}

/// Apple has sent it as a text.
#[derive(Deserialize)]
#[serde(untagged)]
enum YesOrNo {
    Plain(bool),
    Text(String),
}

/// Reads an ID token that came straight from the service over HTTPS. That connection proves who
/// made it, so its signature adds nothing (`OpenID` Connect Core, 3.1.3.7, point 6). One that came
/// by way of a browser or a phone must never be read with this.
pub fn read_answer(
    token: &Secret,
    asked: Asked<'_>,
    now: Timestamp,
) -> Result<Identity, BadAnswer> {
    let claims = claims(token).ok_or(BadAnswer::Unreadable)?;
    let facts = asked.provider.facts();
    let for_us = match &claims.aud {
        Audience::One(audience) => audience == asked.client_id,
        Audience::Several(all) => all.len() == 1 && all.iter().all(|one| one == asked.client_id),
    };
    let nonce = claims.nonce.as_deref().unwrap_or_default();
    if claims.iss != facts.issuer || !for_us || !same(nonce.as_bytes(), asked.nonce.as_bytes()) {
        return Err(BadAnswer::ForSomethingElse);
    }
    if claims.exp <= now.as_second() {
        return Err(BadAnswer::TooOld);
    }
    if claims.sub.is_empty() {
        return Err(BadAnswer::Unreadable);
    }
    Ok(Identity {
        provider: asked.provider,
        email: vouched(&claims, facts.vouches_for),
        subject: claims.sub,
        given_name: claims.given_name,
        family_name: claims.family_name,
    })
}

fn claims(token: &Secret) -> Option<Claims> {
    let mut parts = token.reveal().split('.');
    let (_, claims) = (parts.next()?, parts.next()?);
    let claims = URL_SAFE_NO_PAD.decode(claims).ok()?;
    serde_json::from_slice(&claims).ok()
}

fn vouched(claims: &Claims, vouches_for: VouchesFor) -> Option<Vouched> {
    let verified = match claims.email_verified.as_ref()? {
        YesOrNo::Plain(yes) => *yes,
        YesOrNo::Text(text) => text == "true",
    };
    let email: Email = claims.email.as_deref()?.parse().ok().filter(|_| verified)?;
    let surely_theirs = match vouches_for {
        VouchesFor::EveryAddress => true,
        VouchesFor::ItsOwnMailboxes(domain) => {
            let at = email.as_str().rsplit_once('@').map(|(_, at)| at);
            at == Some(domain) || claims.hd.is_some()
        }
    };
    Some(Vouched {
        email,
        surely_theirs,
    })
}

/// What goes along with the person, so that only we can use the code they bring back (RFC 7636).
pub fn code_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier))
}

/// What Apple wants in place of a password: a short note, signed with a key it gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppleKey {
    pub team_id: String,
    pub key_id: String,
    /// The text of the `.p8` file.
    pub private_key: Secret,
}

const NOTE_LASTS: SignedDuration = SignedDuration::from_hours(1);

impl AppleKey {
    /// `None` if the key cannot be read.
    pub fn client_secret(&self, client_id: &str, now: Timestamp) -> Option<Secret> {
        let key = SigningKey::from_pkcs8_pem(self.private_key.reveal().trim()).ok()?;
        let head = json!({ "alg": "ES256", "kid": self.key_id });
        let claims = json!({
            "iss": self.team_id,
            "sub": client_id,
            "aud": Provider::Apple.facts().issuer,
            "iat": now.as_second(),
            "exp": after(now, NOTE_LASTS).as_second(),
        });
        let [head, claims] = [head, claims].map(|part| URL_SAFE_NO_PAD.encode(part.to_string()));
        let note = format!("{head}.{claims}");
        let signature: Signature = key.sign(note.as_bytes());
        let signature = URL_SAFE_NO_PAD.encode(signature.to_bytes());
        Some(Secret::new(format!("{note}.{signature}")))
    }
}

#[cfg(test)]
mod tests {
    use p256::ecdsa::signature::Verifier;
    use p256::pkcs8::{EncodePrivateKey, LineEnding};
    use serde_json::Value;

    use super::*;

    const NOW: Timestamp = Timestamp::UNIX_EPOCH;

    fn answer(provider: Provider, change: impl FnOnce(&mut Value)) -> Result<Identity, BadAnswer> {
        let mut claims = json!({
            "iss": provider.facts().issuer,
            "aud": "our-client",
            "exp": 60,
            "sub": "1234",
            "nonce": "once",
            "email": "Ana@example.com",
            "email_verified": true,
            "given_name": "Ana",
        });
        change(&mut claims);
        let token = format!("e30.{}.c2ln", URL_SAFE_NO_PAD.encode(claims.to_string()));
        let asked = Asked {
            provider,
            client_id: "our-client",
            nonce: "once",
        };
        read_answer(&Secret::new(token), asked, NOW)
    }

    #[test]
    fn says_who_someone_is() {
        let ana = answer(Provider::Google, |_| ()).unwrap();
        assert_eq!(
            (ana.subject.as_str(), ana.given_name.as_str()),
            ("1234", "Ana")
        );
        let email = ana.email.unwrap();
        assert_eq!(email.email.as_str(), "ana@example.com");
        assert!(!email.surely_theirs);
    }

    #[test]
    fn an_answer_for_someone_else_is_refused() {
        for (claim, value, expected) in [
            (
                "iss",
                json!("https://evil.example"),
                BadAnswer::ForSomethingElse,
            ),
            ("aud", json!("another"), BadAnswer::ForSomethingElse),
            (
                "aud",
                json!(["our-client", "another"]),
                BadAnswer::ForSomethingElse,
            ),
            ("nonce", json!("other"), BadAnswer::ForSomethingElse),
            ("nonce", Value::Null, BadAnswer::ForSomethingElse),
            ("exp", json!(0), BadAnswer::TooOld),
            ("sub", json!(""), BadAnswer::Unreadable),
            ("sub", Value::Null, BadAnswer::Unreadable),
        ] {
            let read = answer(Provider::Google, |claims| claims[claim] = value);
            assert_eq!(read, Err(expected), "{claim}");
        }
        let list = answer(Provider::Google, |claims| {
            claims["aud"] = json!(["our-client"]);
        });
        assert!(list.is_ok());
    }

    #[test]
    fn an_address_counts_as_far_as_the_service_vouches_for_it() {
        let read = |provider, email: &str, verified: Value, company: Value| {
            let identity = answer(provider, |claims| {
                claims["email"] = json!(email);
                claims["email_verified"] = verified;
                claims["hd"] = company;
            });
            identity.unwrap().email.map(|email| email.surely_theirs)
        };
        let own = "ana@example.com";
        let no = Value::Null;
        assert_eq!(
            read(Provider::Google, own, json!(true), no.clone()),
            Some(false)
        );
        let company = json!("example.com");
        assert_eq!(
            read(Provider::Google, own, json!(true), company),
            Some(true)
        );
        assert_eq!(read(Provider::Google, own, json!(false), no.clone()), None);
        assert_eq!(read(Provider::Google, own, no.clone(), no.clone()), None);
        assert_eq!(
            read(Provider::Apple, own, json!("true"), no.clone()),
            Some(true)
        );
        assert_eq!(read(Provider::Apple, own, json!("false"), no), None);
    }

    #[test]
    fn a_service_knows_its_own_mailboxes() {
        for (domain, expected) in [
            ("example.com", true),
            ("example.org", false),
            ("ample.com", false),
        ] {
            let claims = json!({
                "iss": "", "aud": "", "exp": 0, "sub": "",
                "email": "ana@example.com", "email_verified": true,
            });
            let claims: Claims = serde_json::from_value(claims).unwrap();
            let vouched = vouched(&claims, VouchesFor::ItsOwnMailboxes(domain));
            assert_eq!(vouched.unwrap().surely_theirs, expected, "{domain}");
        }
    }

    #[test]
    fn the_challenge_is_that_of_the_standard() {
        // RFC 7636, appendix B.
        assert_eq!(
            code_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn apple_gets_a_note_that_our_key_signed() {
        let key = SigningKey::from_slice(&[1; 32]).unwrap();
        let pem = p256::SecretKey::from(&key).to_pkcs8_pem(LineEnding::LF);
        let mut apple = AppleKey {
            team_id: "TEAM".to_owned(),
            key_id: "KEY".to_owned(),
            private_key: Secret::new(pem.unwrap().to_string()),
        };
        let note = apple.client_secret("our-client", NOW).unwrap();
        let (text, signature) = note.reveal().rsplit_once('.').unwrap();
        let signature = URL_SAFE_NO_PAD.decode(signature).unwrap();
        let signature = Signature::from_slice(&signature).unwrap();
        assert!(
            key.verifying_key()
                .verify(text.as_bytes(), &signature)
                .is_ok()
        );
        let claims = URL_SAFE_NO_PAD
            .decode(text.split_once('.').unwrap().1)
            .unwrap();
        let claims: Value = serde_json::from_slice(&claims).unwrap();
        assert_eq!(
            (&claims["sub"], &claims["exp"]),
            (&json!("our-client"), &json!(3600))
        );
        apple.private_key = Secret::new("no key".to_owned());
        assert_eq!(apple.client_secret("our-client", NOW), None);
    }
}
