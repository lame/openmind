//! Checks that a release manifest was signed by a key we trust.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ml_dsa::{EncodedVerifyingKey, MlDsa87, Signature, VerifyingKey};

const CONTEXT: &[u8] = b"openmind release 1";
const SIGNATURE_BYTES: usize = 4627;
const PUBLIC_KEY_BYTES: usize = 2592;

fn decode_exact(text: &str, length: usize) -> Option<Vec<u8>> {
    let is_base64url = text
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if !is_base64url {
        return None;
    }
    let bytes = URL_SAFE_NO_PAD.decode(text).ok()?;
    if bytes.len() != length || URL_SAFE_NO_PAD.encode(&bytes) != text {
        return None;
    }
    Some(bytes)
}

/// Whether `manifest` has this signature under the release context and this public key.
pub fn is_signed_with(manifest: &[u8], signature: &str, public_key: &str) -> bool {
    let Some(signature_bytes) = decode_exact(signature, SIGNATURE_BYTES) else {
        return false;
    };
    let Some(key_bytes) = decode_exact(public_key, PUBLIC_KEY_BYTES) else {
        return false;
    };
    let Ok(encoded) = EncodedVerifyingKey::<MlDsa87>::try_from(key_bytes.as_slice()) else {
        return false;
    };
    let Ok(signature) = Signature::<MlDsa87>::try_from(signature_bytes.as_slice()) else {
        return false;
    };
    VerifyingKey::<MlDsa87>::decode(&encoded).verify_with_context(manifest, CONTEXT, &signature)
}

#[cfg(test)]
mod tests {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use ml_dsa::signature::Keypair;
    use ml_dsa::{MlDsa87, Seed, SigningKey};
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct Fixture {
        manifest: String,
        signature: String,
        public_key: String,
        other_public_key: String,
    }

    fn fixture() -> Fixture {
        serde_json::from_str(include_str!("release/fixture.json")).unwrap()
    }

    fn signed(manifest: &[u8], context: &[u8]) -> (String, String) {
        let key = SigningKey::<MlDsa87>::from_seed(&Seed::from([7; 32]));
        let signature = key
            .expanded_key()
            .sign_deterministic(manifest, context)
            .unwrap();
        let public_key = key.verifying_key().encode();
        let text = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
        (
            text(signature.encode().as_slice()),
            text(public_key.as_slice()),
        )
    }

    #[test]
    fn the_typescript_fixture_is_signed_with_the_release_context() {
        let fixture = fixture();
        let manifest = fixture.manifest.as_bytes();
        assert!(is_signed_with(
            manifest,
            &fixture.signature,
            &fixture.public_key
        ));
    }

    #[test]
    fn a_changed_manifest_another_key_or_another_context_is_refused() {
        let fixture = fixture();
        let manifest = fixture.manifest.as_bytes();
        assert!(!is_signed_with(
            b"{\"format\":2}",
            &fixture.signature,
            &fixture.public_key
        ));
        assert!(!is_signed_with(
            manifest,
            &fixture.signature,
            &fixture.other_public_key
        ));
        let (signature, key) = signed(manifest, b"openmind other 1");
        assert!(!is_signed_with(manifest, &signature, &key));
        let (signature, key) = signed(manifest, CONTEXT);
        assert!(is_signed_with(manifest, &signature, &key));
        assert_eq!(key, fixture.public_key);
    }

    #[test]
    fn text_of_another_length_or_alphabet_is_refused() {
        let fixture = fixture();
        let manifest = fixture.manifest.as_bytes();
        let short = fixture
            .public_key
            .get(..fixture.public_key.len() - 1)
            .unwrap();
        let bad = format!(
            "{}+",
            fixture
                .signature
                .get(..fixture.signature.len() - 1)
                .unwrap()
        );
        assert!(!is_signed_with(manifest, &fixture.signature, short));
        assert!(!is_signed_with(manifest, &bad, &fixture.public_key));
        assert!(!is_signed_with(manifest, "short", &fixture.public_key));
        assert!(!is_signed_with(manifest, &fixture.signature, "not-a-key!"));
    }
}
