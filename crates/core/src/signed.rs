//! Signed links: a link that carries its own permission, such as "confirm this booking".
//!
//! The signature is HMAC-SHA256 over the purpose and fields joined by `|`, in base64url. The
//! caller puts the expiry among the fields and checks it after the signature.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::keys::hex;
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

fn mac_of(secret: &Secret, message: &[&[u8]]) -> Option<Hmac<Sha256>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.reveal().as_bytes()).ok()?;
    for part in message {
        mac.update(part);
    }
    Some(mac)
}

/// Signs as other services do: HMAC-SHA256, written in hex.
pub fn sign_hex(secret: &Secret, message: &[&[u8]]) -> Option<String> {
    mac_of(secret, message).map(|mac| hex(&mac.finalize().into_bytes()))
}

/// Whether another service signed `message` like that.
pub fn signed_by(secret: &Secret, message: &[&[u8]], signature: &str) -> bool {
    let mac = mac_of(secret, message).zip(from_hex(signature));
    mac.is_some_and(|(mac, bytes)| mac.verify_slice(&bytes).is_ok())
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
        assert!(signed_by(&secret, &message, signature));
        assert!(!signed_by(&secret, &message[..1], signature));
        assert!(!signed_by(&secret, &message, ""));
    }
}
