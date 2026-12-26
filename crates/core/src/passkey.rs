//! Passkeys (WebAuthn): whether one that was just made, or just used, is what it says it is.
//!
//! We do not ask what kind of device made it, so its maker vouches for nothing ("none"
//! attestation). Every use must have checked the face, the finger or the PIN of its owner, which is
//! why a passkey counts as two factors.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use p256::ecdsa::signature::Verifier;
use p256::pkcs8::DecodePublicKey;
use rsa::traits::PublicKeyParts;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::keys::same;

/// ES256, which phones and Macs use, and RS256, which some Windows PCs need. The numbers are from
/// the list of COSE algorithms, with the best one first.
pub const ALGORITHMS: [i32; 2] = [-7, -257];
/// RSA keys below this can be broken. In bytes.
const SHORTEST_RSA: usize = 256;
const LONGEST_ID: usize = 1023;

const PRESENT: u8 = 0x01;
const VERIFIED: u8 = 0x04;
const HOLDS_KEY: u8 = 0x40;

/// What a passkey must have been made or used for.
#[derive(Clone, Copy, Debug)]
pub struct Expected<'a> {
    pub challenge: &'a [u8; 32],
    /// Of our own pages, such as `https://studio.example`.
    pub origin: &'a str,
}

/// The name passkeys of an address belong to: its host.
pub fn site(origin: &str) -> &str {
    let host = origin.split_once("://").map_or(origin, |(_, host)| host);
    host.split_once(':').map_or(host, |(host, _)| host)
}

/// A new passkey, as the browser hands it over. All texts are base64url.
#[derive(Clone, Copy, Debug)]
pub struct Made<'a> {
    pub client_data: &'a str,
    pub authenticator_data: &'a str,
    /// In the SPKI form that `getPublicKey()` gives.
    pub public_key: &'a str,
}

/// The use of a passkey, as the browser hands it over. All texts are base64url.
#[derive(Clone, Copy, Debug)]
pub struct Shown<'a> {
    pub client_data: &'a str,
    pub authenticator_data: &'a str,
    pub signature: &'a str,
}

/// What we keep of a passkey. None of it is secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicPasskey {
    pub credential_id: String,
    pub public_key: String,
    pub sign_count: u32,
}

/// Why a passkey is refused, for a test. People only hear that it did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotGood {
    Unreadable,
    /// Made for another page, another challenge or another step.
    ForSomethingElse,
    /// The device did not check who was there.
    Unverified,
    /// Not a key we can check.
    Key,
    Signature,
    /// It counts its uses, and has counted backwards. So there is a copy.
    Copied,
}

/// Checks a new passkey and says what to keep.
pub fn check_new(made: Made<'_>, expected: Expected<'_>) -> Result<PublicPasskey, NotGood> {
    check_client(&bytes(made.client_data)?, "webauthn.create", expected)?;
    let data = AuthData::read(&bytes(made.authenticator_data)?, expected)?;
    let credential_id = data.credential_id.ok_or(NotGood::Unreadable)?;
    Key::read(&bytes(made.public_key)?)?;
    Ok(PublicPasskey {
        credential_id,
        public_key: made.public_key.to_owned(),
        sign_count: data.sign_count,
    })
}

/// Checks the use of a passkey we know, and gives its new count.
pub fn check_use(
    shown: Shown<'_>,
    known: &PublicPasskey,
    expected: Expected<'_>,
) -> Result<u32, NotGood> {
    let client = bytes(shown.client_data)?;
    check_client(&client, "webauthn.get", expected)?;
    let mut signed = bytes(shown.authenticator_data)?;
    let data = AuthData::read(&signed, expected)?;
    signed.extend_from_slice(&Sha256::digest(&client));
    let key = Key::read(&bytes(&known.public_key)?)?;
    if !key.signed(&signed, &bytes(shown.signature)?) {
        return Err(NotGood::Signature);
    }
    // A passkey that is shared between someone's devices does not count, and always says 0.
    if known.sign_count > 0 && data.sign_count <= known.sign_count {
        return Err(NotGood::Copied);
    }
    Ok(data.sign_count)
}

fn bytes(text: &str) -> Result<Vec<u8>, NotGood> {
    let text = text.trim_end_matches('=');
    URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| NotGood::Unreadable)
}

#[derive(Deserialize)]
struct ClientData {
    #[serde(rename = "type")]
    step: String,
    challenge: String,
    origin: String,
    /// Shown inside a page of someone else.
    #[serde(default, rename = "crossOrigin")]
    framed: bool,
}

fn check_client(json: &[u8], step: &str, expected: Expected<'_>) -> Result<(), NotGood> {
    let client: ClientData = serde_json::from_slice(json).map_err(|_| NotGood::Unreadable)?;
    let challenge = bytes(&client.challenge)?;
    let fits = client.step == step
        && client.origin == expected.origin
        && !client.framed
        && same(&challenge, expected.challenge);
    fits.then_some(()).ok_or(NotGood::ForSomethingElse)
}

struct AuthData {
    sign_count: u32,
    credential_id: Option<String>,
}

impl AuthData {
    fn read(data: &[u8], expected: Expected<'_>) -> Result<Self, NotGood> {
        let (site_hash, rest) = data.split_first_chunk::<32>().ok_or(NotGood::Unreadable)?;
        let ([flags], rest) = rest.split_first_chunk::<1>().ok_or(NotGood::Unreadable)?;
        let (count, rest) = rest.split_first_chunk::<4>().ok_or(NotGood::Unreadable)?;
        if *site_hash != *Sha256::digest(site(expected.origin)) {
            return Err(NotGood::ForSomethingElse);
        }
        if flags & (PRESENT | VERIFIED) != PRESENT | VERIFIED {
            return Err(NotGood::Unverified);
        }
        let holds_key = flags & HOLDS_KEY != 0;
        Ok(Self {
            sign_count: u32::from_be_bytes(*count),
            credential_id: holds_key.then(|| credential_id(rest)).transpose()?,
        })
    }
}

/// After 16 bytes that name the kind of device come the length and the id.
fn credential_id(data: &[u8]) -> Result<String, NotGood> {
    let (_, rest) = data.split_first_chunk::<16>().ok_or(NotGood::Unreadable)?;
    let (length, rest) = rest.split_first_chunk::<2>().ok_or(NotGood::Unreadable)?;
    let length = usize::from(u16::from_be_bytes(*length));
    let id = rest
        .get(..length)
        .filter(|id| (1..=LONGEST_ID).contains(&id.len()));
    id.map(|id| URL_SAFE_NO_PAD.encode(id))
        .ok_or(NotGood::Unreadable)
}

enum Key {
    Curve(p256::ecdsa::VerifyingKey),
    Rsa(rsa::pkcs1v15::VerifyingKey<Sha256>),
}

impl Key {
    fn read(der: &[u8]) -> Result<Self, NotGood> {
        if let Ok(key) = p256::ecdsa::VerifyingKey::from_public_key_der(der) {
            return Ok(Self::Curve(key));
        }
        let key = rsa::PublicKey::from_public_key_der(der).map_err(|_| NotGood::Key)?;
        if key.size() < SHORTEST_RSA {
            return Err(NotGood::Key);
        }
        Ok(Self::Rsa(rsa::pkcs1v15::VerifyingKey::new(key)))
    }

    fn signed(&self, message: &[u8], signature: &[u8]) -> bool {
        match self {
            Self::Curve(key) => p256::ecdsa::Signature::from_der(signature)
                .is_ok_and(|signature| key.verify(message, &signature).is_ok()),
            Self::Rsa(key) => rsa::pkcs1v15::Signature::try_from(signature)
                .is_ok_and(|signature| key.verify(message, &signature).is_ok()),
        }
    }
}

#[cfg(test)]
mod examples;

#[cfg(test)]
mod tests {
    use super::examples::*;
    use super::*;

    const HERE: Expected<'static> = Expected {
        challenge: &[7; 32],
        origin: "https://studio.example",
    };

    fn made(public_key: &str) -> Made<'_> {
        Made {
            client_data: CLIENT_CREATE,
            authenticator_data: DATA_CREATE,
            public_key,
        }
    }

    fn shown(signature: &str) -> Shown<'_> {
        Shown {
            client_data: CLIENT_GET,
            authenticator_data: DATA_GET,
            signature,
        }
    }

    /// The data of an example with one byte changed.
    fn changed(text: &str, place: usize, byte: u8) -> String {
        let mut data = bytes(text).unwrap();
        data[place] = byte;
        URL_SAFE_NO_PAD.encode(data)
    }

    #[test]
    fn both_kinds_of_key_are_taken_and_then_known() {
        for (key, signature) in [(CURVE_KEY, CURVE_SIGNED), (RSA_KEY, RSA_SIGNED)] {
            let known = check_new(made(key), HERE).unwrap();
            assert_eq!(bytes(&known.credential_id).unwrap(), b"a-passkey-id");
            assert_eq!(check_use(shown(signature), &known, HERE), Ok(5));
        }
        for bad in [SHORT_RSA_KEY, "AAAA"] {
            assert_eq!(check_new(made(bad), HERE), Err(NotGood::Key));
        }
    }

    #[test]
    fn only_the_right_key_and_the_same_data_fit() {
        let known = check_new(made(CURVE_KEY), HERE).unwrap();
        for signature in [RSA_SIGNED, "AAAA", ""] {
            let used = check_use(shown(signature), &known, HERE);
            assert_eq!(used, Err(NotGood::Signature));
        }
        let more = changed(DATA_GET, 36, 6);
        let shown = Shown {
            authenticator_data: &more,
            ..shown(CURVE_SIGNED)
        };
        assert_eq!(check_use(shown, &known, HERE), Err(NotGood::Signature));
    }

    #[test]
    fn it_counts_only_here_and_now_and_for_its_own_step() {
        let known = check_new(made(CURVE_KEY), HERE).unwrap();
        for elsewhere in [
            Expected {
                origin: "https://studio.example.evil.example",
                ..HERE
            },
            Expected {
                challenge: &[8; 32],
                ..HERE
            },
        ] {
            let used = check_use(shown(CURVE_SIGNED), &known, elsewhere);
            assert_eq!(used, Err(NotGood::ForSomethingElse));
        }
        let swapped = Shown {
            client_data: CLIENT_CREATE,
            ..shown(CURVE_SIGNED)
        };
        let used = check_use(swapped, &known, HERE);
        assert_eq!(used, Err(NotGood::ForSomethingElse));
    }

    #[test]
    fn a_device_that_did_not_check_who_was_there_is_refused() {
        // Present, but neither face, finger nor PIN.
        let unchecked = changed(DATA_CREATE, 32, 0x41);
        let made = Made {
            authenticator_data: &unchecked,
            ..made(CURVE_KEY)
        };
        assert_eq!(check_new(made, HERE), Err(NotGood::Unverified));
    }

    #[test]
    fn a_count_that_goes_back_means_a_copy() {
        let mut known = check_new(made(CURVE_KEY), HERE).unwrap();
        for (count, expected) in [
            (4, Ok(5)),
            (5, Err(NotGood::Copied)),
            (9, Err(NotGood::Copied)),
        ] {
            known.sign_count = count;
            assert_eq!(check_use(shown(CURVE_SIGNED), &known, HERE), expected);
        }
    }

    #[test]
    fn the_site_is_the_host_alone() {
        assert_eq!(site("https://studio.example"), "studio.example");
        assert_eq!(site("http://localhost:8787"), "localhost");
    }

    #[test]
    fn cut_off_data_is_unreadable() {
        let whole = bytes(DATA_CREATE).unwrap();
        for length in [0, 31, 32, 36, 40, 54, 60] {
            let cut = URL_SAFE_NO_PAD.encode(&whole[..length]);
            let made = Made {
                authenticator_data: &cut,
                ..made(CURVE_KEY)
            };
            assert_eq!(check_new(made, HERE), Err(NotGood::Unreadable), "{length}");
        }
    }
}
