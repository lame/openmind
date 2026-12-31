//! Signing in on a website with its own server, by the standard that such servers know: `OpenID`
//! Connect. Here we are the service that says who someone is. In [`crate::outside`] another one is.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Sha256;

use crate::id::{Id, SiteSession};
use crate::keys::{Purpose, RootKey, same};
use crate::secret::Secret;
use crate::sign_in::after;

/// What comes after our address in the name we have as such a service.
pub const ISSUER: &str = "/oidc";
/// From the button on our page to the call of the website's server.
pub const OPENID_CODE_LASTS: SignedDuration = SignedDuration::from_mins(2);
/// How long a sign-in still counts as new, when a website wants one.
pub const JUST_NOW: SignedDuration = SignedDuration::from_mins(5);

const REFRESH: &str = "osr.";

/// What a website may be told, and whether it may go on without the person.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum OpenIdScope {
    Openid,
    Email,
    Profile,
    /// A new token without asking, for as long as it is used.
    OfflineAccess,
}

impl OpenIdScope {
    pub const ALL: [Self; 4] = [
        Self::Openid,
        Self::Email,
        Self::Profile,
        Self::OfflineAccess,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Self::Openid => "openid",
            Self::Email => "email",
            Self::Profile => "profile",
            Self::OfflineAccess => "offline_access",
        }
    }
}

/// Those we know of what was asked. The standard wants the others passed over.
pub fn read_scopes(text: &str) -> Vec<OpenIdScope> {
    let asked = |scope: &OpenIdScope| text.split(' ').any(|word| word == scope.word());
    OpenIdScope::ALL.into_iter().filter(asked).collect()
}

pub fn scope_text(scopes: &[OpenIdScope]) -> String {
    let words: Vec<_> = scopes.iter().map(|scope| scope.word()).collect();
    words.join(" ")
}

/// Whether the person has to sign in once more, because the website wants to be sure who is there.
/// `max_age` is in seconds. With 0 nobody would ever be new enough, so it means "now".
pub fn is_too_long_ago(
    signed_in_at: Timestamp,
    (wants_new, max_age): (bool, Option<u32>),
    now: Timestamp,
) -> bool {
    let longest = match max_age {
        Some(0) => Some(JUST_NOW),
        Some(seconds) => Some(SignedDuration::from_secs(i64::from(seconds))),
        None => None,
    };
    let longest = if wants_new {
        Some(longest.map_or(JUST_NOW, |longest| longest.min(JUST_NOW)))
    } else {
        longest
    };
    longest.is_some_and(|longest| after(signed_in_at, longest) < now)
}

/// What says to the website's server who signed in (a JSON Web Token). It is signed with the secret
/// that only that server and we know, by HMAC with SHA-256: no quantum computer helps against that,
/// and every other way that such servers know today would fall to one.
pub fn id_token(claims: &Value, client_secret: &Secret) -> Option<Secret> {
    let part = |json: &str| URL_SAFE_NO_PAD.encode(json);
    let body = format!(
        "{}.{}",
        part(r#"{"alg":"HS256","typ":"JWT"}"#),
        part(&claims.to_string())
    );
    let mut mac = Hmac::<Sha256>::new_from_slice(client_secret.reveal().as_bytes()).ok()?;
    mac.update(body.as_bytes());
    let mark = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Some(Secret::new(format!("{body}.{mark}")))
}

/// For whom an ID token was made, as it says itself. That is not checked, so it only helps to look
/// something up.
pub fn said_audience(id_token: &str) -> Option<String> {
    let claims = id_token.split('.').nth(1)?;
    let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims).ok()?).ok()?;
    claims.get("aud")?.as_str().map(str::to_owned)
}

/// Such as `osr.sis_….3.…`. The last part shows that we made it, so only the number is stored.
pub fn refresh_token(root: &RootKey, session: &Id<SiteSession>, number: u32) -> Secret {
    let about = format!("{session}.{number}");
    let mark = root.mark_text(Purpose::OpenIdRefresh, &about);
    Secret::new(format!("{REFRESH}{about}.{mark}"))
}

/// The session and the number of a refresh token that we made.
pub fn read_refresh(root: &RootKey, text: &str) -> Option<(Id<SiteSession>, u32)> {
    let mut parts = text.strip_prefix(REFRESH)?.split('.');
    let session = parts.next()?.parse().ok()?;
    let number = parts.next()?.parse().ok()?;
    let ours = refresh_token(root, &session, number);
    same(ours.reveal().as_bytes(), text.as_bytes()).then_some((session, number))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn root(byte: u8) -> RootKey {
        RootKey::read(&URL_SAFE_NO_PAD.encode([byte; 32])).unwrap()
    }

    #[test]
    fn scopes_we_do_not_know_are_passed_over() {
        let read = read_scopes("profile address openid  openid");
        assert_eq!(read, [OpenIdScope::Openid, OpenIdScope::Profile]);
        assert_eq!(scope_text(&read), "openid profile");
        assert_eq!(read_scopes("OPENID"), []);
    }

    #[test]
    fn a_website_can_ask_for_a_new_sign_in() {
        let then = Timestamp::UNIX_EPOCH;
        let soon = after(then, SignedDuration::from_mins(4));
        let later = after(then, SignedDuration::from_mins(6));
        for (asked, now, expected) in [
            ((false, None), later, false),
            ((true, None), soon, false),
            ((true, None), later, true),
            ((false, Some(0)), soon, false),
            ((false, Some(0)), later, true),
            ((false, Some(60)), soon, true),
            ((false, Some(3_600)), later, false),
            ((true, Some(3_600)), later, true),
            ((true, Some(60)), soon, true),
        ] {
            assert_eq!(is_too_long_ago(then, asked, now), expected, "{asked:?}");
        }
    }

    #[test]
    fn an_id_token_is_as_other_tools_make_it() {
        // printf '%s' "$BODY" | openssl dgst -sha256 -hmac secret -binary | base64url
        let made = id_token(&json!({"aud": "sit_1"}), &Secret::new("secret".to_owned())).unwrap();
        assert_eq!(
            made.reveal(),
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJhdWQiOiJzaXRfMSJ9.ymU5ZWl6hf0J_SWGqST5yXyjdzAMEkiKQCTtOksdnEA"
        );
        assert_eq!(said_audience(made.reveal()).as_deref(), Some("sit_1"));
        for odd in ["", "a.b.c", "..", "a.e30.c"] {
            assert_eq!(said_audience(odd), None, "{odd}");
        }
    }

    #[test]
    fn a_refresh_token_is_ours_or_nothing() {
        let session = Id::example(1);
        let made = refresh_token(&root(1), &session, 3);
        assert_eq!(
            read_refresh(&root(1), made.reveal()),
            Some((session.clone(), 3))
        );
        assert_eq!(read_refresh(&root(2), made.reveal()), None);
        let forged = made.reveal().replacen(".3.", ".4.", 1);
        assert_eq!(read_refresh(&root(1), &forged), None);
        // What the browser keeps for a page is another thing, although it names the same.
        let cookie = crate::site_session::renewal(&root(1), &session, 3);
        assert_eq!(read_refresh(&root(1), cookie.reveal()), None);
        assert_eq!(
            read_refresh(&root(1), &format!("osr.{}", cookie.reveal())),
            None
        );
    }
}
