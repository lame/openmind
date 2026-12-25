//! Signed links: a link that carries its own permission, such as "confirm this booking".
//!
//! The signature is HMAC-SHA256 over the purpose and fields joined by `|`, in base64url. The
//! caller puts the expiry among the fields and checks it after the signature.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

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
}
