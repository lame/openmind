//! Signed links: a link that carries its own permission, such as "confirm this booking".
//!
//! The signature is HMAC-SHA256 over the purpose and fields joined by `|`, in base64url. The
//! caller puts the expiry among the fields and checks it after the signature.

use base64::{Engine, engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

use crate::keys::{hex, same};
use crate::secret::Secret;

const MIN_SECRET_BYTES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignError {
    /// The secret is shorter than 32 bytes.
    WeakSecret,
    /// A part holds the `|` separator, so two different links could share a signature.
    SeparatorInPart,
}

impl std::fmt::Display for SignError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::WeakSecret => "the signing secret is shorter than 32 bytes",
            Self::SeparatorInPart => "a signed part cannot hold '|'",
        })
    }
}

impl std::error::Error for SignError {}

fn mac(secret: &[u8], purpose: &str, fields: &[&str]) -> Result<Hmac<Sha256>, SignError> {
    if secret.len() < MIN_SECRET_BYTES {
        return Err(SignError::WeakSecret);
    }
    if purpose.contains('|') || fields.iter().any(|field| field.contains('|')) {
        return Err(SignError::SeparatorInPart);
    }
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).map_err(|_| SignError::WeakSecret)?;
    mac.update(purpose.as_bytes());
    for field in fields {
        mac.update(b"|");
        mac.update(field.as_bytes());
    }
    Ok(mac)
}

/// The signature of a link. A signature for one purpose never works for another.
pub fn sign(secret: &[u8], purpose: &str, fields: &[&str]) -> Result<String, SignError> {
    let mac = mac(secret, purpose, fields)?;
    Ok(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
}

/// Whether `signature` is the signature of these parts, compared in constant time.
pub fn verify(
    secret: &[u8],
    purpose: &str,
    fields: &[&str],
    signature: &str,
) -> Result<bool, SignError> {
    let mac = mac(secret, purpose, fields)?;
    Ok(URL_SAFE_NO_PAD
        .decode(signature)
        .is_ok_and(|bytes| mac.verify_slice(&bytes).is_ok()))
}

fn mac_of(key: &[u8], message: &[&[u8]]) -> Option<Hmac<Sha256>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).ok()?;
    for part in message {
        mac.update(part);
    }
    Some(mac)
}

/// Signs as other services do: HMAC-SHA256, written in hex.
pub fn sign_hex(secret: &Secret, message: &[&[u8]]) -> Option<String> {
    mac_of(secret.reveal().as_bytes(), message).map(|mac| hex(&mac.finalize().into_bytes()))
}

/// Services send two while a secret is changed. A stranger could send thousands to keep us busy.
const MOST_SIGNATURES: usize = 5;

/// Whether one of the signatures is right. The message is read once, however many there are.
fn is_one_of(mac: Hmac<Sha256>, signatures: impl Iterator<Item = Option<Vec<u8>>>) -> bool {
    let right = mac.finalize().into_bytes();
    let mut given = signatures.take(MOST_SIGNATURES).flatten();
    given.any(|given| same(&given, &right))
}

/// Whether another service signed `message` like that, with one of these.
pub fn signed_by<'a>(
    secret: &Secret,
    message: &[&[u8]],
    signatures: impl Iterator<Item = &'a str>,
) -> bool {
    let mac = mac_of(secret.reveal().as_bytes(), message);
    mac.is_some_and(|mac| is_one_of(mac, signatures.map(from_hex)))
}

/// The key of a service that writes it, and its signatures, in base64. An empty one would let
/// anyone sign.
fn key_in_base64(key: &str) -> Option<Vec<u8>> {
    STANDARD.decode(key).ok().filter(|key| !key.is_empty())
}

pub fn is_key_in_base64(key: &str) -> bool {
    key_in_base64(key).is_some()
}

pub fn sign_base64(key: &str, message: &[&[u8]]) -> Option<String> {
    let mac = mac_of(&key_in_base64(key)?, message)?;
    Some(STANDARD.encode(mac.finalize().into_bytes()))
}

pub fn signed_in_base64<'a>(
    key: &str,
    message: &[&[u8]],
    signatures: impl Iterator<Item = &'a str>,
) -> bool {
    let mac = key_in_base64(key).and_then(|key| mac_of(&key, message));
    let signatures = signatures.map(|one| STANDARD.decode(one).ok());
    mac.is_some_and(|mac| is_one_of(mac, signatures))
}

/// The text itself is the key, so an empty one would let anyone sign.
fn text_key(secret: &Secret) -> Option<&[u8]> {
    let text = secret.reveal();
    (!text.is_empty()).then_some(text.as_bytes())
}

/// Signs as the old system does: HMAC-SHA256 over the message, with the secret text as the key, in
/// standard base64.
pub fn sign_text_in_base64(secret: &Secret, message: &[u8]) -> Option<String> {
    let mac = mac_of(text_key(secret)?, &[message])?;
    Some(STANDARD.encode(mac.finalize().into_bytes()))
}

/// Whether another service signed `message` like that, compared in constant time.
pub fn signed_by_text_in_base64(secret: &Secret, message: &[u8], signature: &str) -> bool {
    let mac = text_key(secret).and_then(|key| mac_of(key, &[message]));
    mac.is_some_and(|mac| is_one_of(mac, std::iter::once(STANDARD.decode(signature).ok())))
}

/// Signs with a key made for this day and purpose: each signature is the key of the next one.
pub fn sign_in_turn(start: &Secret, texts: &[&str]) -> Option<Vec<u8>> {
    let start = start.reveal().as_bytes().to_vec();
    texts.iter().try_fold(start, |key, text| {
        let mac = mac_of(&key, &[text.as_bytes()])?;
        Some(mac.finalize().into_bytes().to_vec())
    })
}

/// What stands for some bytes: SHA-256.
pub fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// The same in hex, for a text that is signed.
pub fn digest_hex(bytes: &[u8]) -> String {
    hex(&digest(bytes))
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let mut digits = text.chars().map(|digit| digit.to_digit(16));
    let mut bytes = Vec::new();
    while let Some(high) = digits.next() {
        let byte = high?.checked_mul(16)?.checked_add(digits.next()??)?;
        bytes.push(u8::try_from(byte).ok()?);
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"a test secret of thirty-two bytes!";

    #[test]
    fn only_the_same_link_verifies() {
        let signature = sign(SECRET, "booking", &["b1", "1800"]).unwrap();
        let check = |purpose, fields: &[&str], signature: &str| {
            verify(SECRET, purpose, fields, signature).unwrap()
        };
        assert!(check("booking", &["b1", "1800"], &signature));
        assert!(!check("cancel", &["b1", "1800"], &signature));
        assert!(!check("booking", &["b1", "1801"], &signature));
        assert!(!check("booking", &["b1", "1800"], &format!("{signature}A")));
        assert!(!check("booking", &["b1", "1800"], &signature[1..]));
        assert!(!check("booking", &["b1", "1800"], ""));
    }

    #[test]
    fn matches_a_signature_made_elsewhere() {
        // printf 'done|eng.x|1800' | openssl dgst -sha256 -hmac "$SECRET" -binary | base64url
        assert_eq!(
            sign(SECRET, "done", &["eng.x", "1800"]).unwrap(),
            "AtLqjudsCbkoRwLQmSf9ysW_Pon1cMxZFXSlA7POtUg"
        );
    }

    #[test]
    fn refuses_a_short_secret_and_a_separator_in_a_part() {
        assert_eq!(sign(b"short", "a", &[]), Err(SignError::WeakSecret));
        assert_eq!(sign(SECRET, "a", &["b|c"]), Err(SignError::SeparatorInPart));
    }

    /// The second example of RFC 4231.
    #[test]
    fn checks_the_signature_of_another_service() {
        let secret = Secret::new("Jefe".to_owned());
        let message: [&[u8]; 2] = [b"what do ya want ", b"for nothing?"];
        let signature = "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843";
        let check = |message: &[&[u8]], signatures: &[&str]| {
            signed_by(&secret, message, signatures.iter().copied())
        };
        assert!(check(&message, &[signature]));
        assert!(check(&message, &["", "00", "x", "é", signature]));
        assert!(!check(&message[..1], &[signature]));
        assert!(!check(&message, &[""]));
        assert!(!check(&message, &[&signature[2..]]));
        assert!(!check(&message, &[]));
        // Nobody sends so many.
        assert!(!check(&message, &["", "", "", "", "", signature]));
    }

    #[test]
    fn signs_with_the_secret_text_in_base64() {
        let secret = Secret::new("the text itself is the key".to_owned());
        let message = b"the body as it came";
        let signature = sign_text_in_base64(&secret, message).unwrap();
        assert!(signed_by_text_in_base64(&secret, message, &signature));
        assert!(!signed_by_text_in_base64(
            &secret,
            b"the body changed",
            &signature
        ));
        assert!(!signed_by_text_in_base64(&secret, message, &signature[1..]));
        let other = Secret::new("another text".to_owned());
        assert!(!signed_by_text_in_base64(&other, message, &signature));
        let empty = Secret::new(String::new());
        assert_eq!(sign_text_in_base64(&empty, message), None);
        assert!(!signed_by_text_in_base64(&empty, message, &signature));
    }
}
