//! Passkeys (WebAuthn): whether one that was just made, or just used, is what it says it is.
//!
//! We do not ask what kind of device made it, so its maker vouches for nothing ("none"
//! attestation). Every use must have checked the face, the finger or the PIN of its owner, which is
//! why a passkey counts as two factors.
//!
//! ML-DSA is the kind that a quantum computer cannot forge. A phone or browser that does not know it
//! yet makes one of the older kinds, because its owner could not have a passkey otherwise.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ml_dsa::pkcs8::EncodePublicKey;
use ml_dsa::{EncodedVerifyingKey, MlDsa44, MlDsa65, MlDsa87, MlDsaParams};
use p256::ecdsa::signature::Verifier;
use p256::pkcs8::DecodePublicKey;
use rsa::traits::PublicKeyParts;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::keys::same;

/// ML-DSA-87, 65 and 44, then ES256, which phones and Macs use, and RS256, which some Windows PCs
/// need. The numbers are from the list of COSE algorithms, with the best one first: a device takes
/// the first that it knows.
pub const ALGORITHMS: [i32; 5] = [-50, -49, -48, -7, -257];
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
    /// In the SPKI form that `getPublicKey()` gives. A browser that does not know the kind of key
    /// gives none, and then it is read from the authenticator data.
    pub public_key: Option<&'a str>,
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
    let new = data.new.ok_or(NotGood::Unreadable)?;
    let public_key = made.public_key.map_or(new.key, |text| bytes(text).ok());
    let public_key = public_key.ok_or(NotGood::Key)?;
    drop(checker(&public_key)?);
    Ok(PublicPasskey {
        credential_id: new.credential_id,
        public_key: URL_SAFE_NO_PAD.encode(public_key),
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
    let signed_by_it = checker(&bytes(&known.public_key)?)?;
    if !signed_by_it(&signed, &bytes(shown.signature)?) {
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
    new: Option<NewKey>,
}

struct NewKey {
    credential_id: String,
    /// In SPKI form, if it is of a kind that a browser may not know.
    key: Option<Vec<u8>>,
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
            new: holds_key.then(|| new_key(rest)).transpose()?,
        })
    }
}

/// After 16 bytes that name the kind of device come the length, the id and the key.
fn new_key(data: &[u8]) -> Result<NewKey, NotGood> {
    let (_, rest) = data.split_first_chunk::<16>().ok_or(NotGood::Unreadable)?;
    let (length, rest) = rest.split_first_chunk::<2>().ok_or(NotGood::Unreadable)?;
    let length = usize::from(u16::from_be_bytes(*length));
    let (id, key) = rest
        .split_at_checked(length)
        .filter(|(id, _)| (1..=LONGEST_ID).contains(&id.len()))
        .ok_or(NotGood::Unreadable)?;
    Ok(NewKey {
        credential_id: URL_SAFE_NO_PAD.encode(id),
        key: lattice_spki(key),
    })
}

/// How a device writes an ML-DSA key (RFC 9964): a CBOR map with key type 7, the algorithm and the
/// bytes of the key. CTAP fixes the order, so the start is always the same. Extensions may follow.
fn lattice_spki(cose: &[u8]) -> Option<Vec<u8>> {
    let (start, rest) = cose.split_first_chunk::<8>()?;
    let [0xa3, 0x01, 0x07, 0x03, 0x38, algorithm, 0x20, 0x59] = *start else {
        return None;
    };
    let (length, rest) = rest.split_first_chunk::<2>()?;
    let key = rest.get(..usize::from(u16::from_be_bytes(*length)))?;
    // CBOR writes a negative number n as -1 - n.
    match algorithm {
        47 => spki::<MlDsa44>(key),
        48 => spki::<MlDsa65>(key),
        49 => spki::<MlDsa87>(key),
        _ => None,
    }
}

fn spki<P>(key: &[u8]) -> Option<Vec<u8>>
where
    P: MlDsaParams,
    ml_dsa::VerifyingKey<P>: EncodePublicKey,
{
    let key = EncodedVerifyingKey::<P>::try_from(key).ok()?;
    let der = ml_dsa::VerifyingKey::<P>::decode(&key).to_public_key_der();
    der.ok().map(|der| der.as_bytes().to_vec())
}

/// Says whether a message has this signature.
type Checker = Box<dyn Fn(&[u8], &[u8]) -> bool>;

/// Takes a public key in SPKI form, which names its own kind.
fn checker(der: &[u8]) -> Result<Checker, NotGood> {
    lattice::<MlDsa87>(der)
        .or_else(|| lattice::<MlDsa65>(der))
        .or_else(|| lattice::<MlDsa44>(der))
        .or_else(|| curve(der))
        .or_else(|| rsa(der))
        .ok_or(NotGood::Key)
}

fn lattice<P>(der: &[u8]) -> Option<Checker>
where
    P: MlDsaParams + 'static,
    ml_dsa::VerifyingKey<P>: DecodePublicKey,
{
    let key = ml_dsa::VerifyingKey::<P>::from_public_key_der(der).ok()?;
    Some(Box::new(move |message, signature| {
        ml_dsa::Signature::<P>::try_from(signature)
            .is_ok_and(|signature| key.verify(message, &signature).is_ok())
    }))
}

fn curve(der: &[u8]) -> Option<Checker> {
    let key = p256::ecdsa::VerifyingKey::from_public_key_der(der).ok()?;
    Some(Box::new(move |message, signature| {
        p256::ecdsa::Signature::from_der(signature)
            .is_ok_and(|signature| key.verify(message, &signature).is_ok())
    }))
}

fn rsa(der: &[u8]) -> Option<Checker> {
    let key = rsa::PublicKey::from_public_key_der(der).ok()?;
    if key.size() < SHORTEST_RSA {
        return None;
    }
    let key = rsa::pkcs1v15::VerifyingKey::<Sha256>::new(key);
    Some(Box::new(move |message, signature| {
        rsa::pkcs1v15::Signature::try_from(signature)
            .is_ok_and(|signature| key.verify(message, &signature).is_ok())
    }))
}

#[cfg(test)]
mod examples;
#[cfg(test)]
mod lattice_examples;

#[cfg(test)]
mod tests {
    use super::examples::*;
    use super::lattice_examples::*;
    use super::*;

    const HERE: Expected<'static> = Expected {
        challenge: &[7; 32],
        origin: "https://studio.example",
    };

    fn made(public_key: &str) -> Made<'_> {
        Made {
            client_data: CLIENT_CREATE,
            authenticator_data: DATA_CREATE,
            public_key: Some(public_key),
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
    fn each_kind_of_key_is_taken_and_then_known() {
        for (key, signature) in [
            (LATTICE_87_KEY, LATTICE_87_SIGNED),
            (LATTICE_65_KEY, LATTICE_65_SIGNED),
            (LATTICE_44_KEY, LATTICE_44_SIGNED),
            (CURVE_KEY, CURVE_SIGNED),
            (RSA_KEY, RSA_SIGNED),
        ] {
            let known = check_new(made(key), HERE).unwrap();
            assert_eq!(bytes(&known.credential_id).unwrap(), b"a-passkey-id");
            assert_eq!(check_use(shown(signature), &known, HERE), Ok(5));
        }
        for bad in [SHORT_RSA_KEY, "AAAA"] {
            assert_eq!(check_new(made(bad), HERE), Err(NotGood::Key));
        }
    }

    /// The data of a new ML-DSA passkey, as a device writes it, with this many bytes left out.
    fn lattice_data(algorithm: u8, spki: &str, cut: usize) -> String {
        const SPKI_START: usize = 22;
        let key = &bytes(spki).unwrap()[SPKI_START..];
        let mut data = bytes(DATA_CREATE).unwrap();
        data.pop();
        data.extend([0xa3, 0x01, 0x07, 0x03, 0x38, algorithm, 0x20, 0x59]);
        data.extend(u16::try_from(key.len()).unwrap().to_be_bytes());
        data.extend(key);
        data.truncate(data.len().saturating_sub(cut));
        URL_SAFE_NO_PAD.encode(data)
    }

    #[test]
    fn a_key_that_the_browser_does_not_know_is_read_from_the_data() {
        let read = |data: &str| {
            let made = Made {
                authenticator_data: data,
                public_key: None,
                ..made("")
            };
            check_new(made, HERE)
        };
        for (algorithm, key, signature) in [
            (49, LATTICE_87_KEY, LATTICE_87_SIGNED),
            (48, LATTICE_65_KEY, LATTICE_65_SIGNED),
            (47, LATTICE_44_KEY, LATTICE_44_SIGNED),
        ] {
            let known = read(&lattice_data(algorithm, key, 0)).unwrap();
            assert_eq!(known.public_key, key);
            assert_eq!(check_use(shown(signature), &known, HERE), Ok(5));
            assert_eq!(read(&lattice_data(algorithm, key, 1)), Err(NotGood::Key));
            assert_eq!(read(&lattice_data(46, key, 0)), Err(NotGood::Key));
        }
        let mismatch = lattice_data(49, LATTICE_44_KEY, 0);
        assert_eq!(read(&mismatch), Err(NotGood::Key));
        assert_eq!(read(DATA_CREATE), Err(NotGood::Key), "no key at all");
    }

    #[test]
    fn only_the_right_key_and_the_same_data_fit() {
        let known = check_new(made(CURVE_KEY), HERE).unwrap();
        for signature in [RSA_SIGNED, "AAAA", ""] {
            let used = check_use(shown(signature), &known, HERE);
            assert_eq!(used, Err(NotGood::Signature));
        }
        let known = check_new(made(LATTICE_87_KEY), HERE).unwrap();
        let bent = changed(LATTICE_87_SIGNED, 2000, 0);
        for signature in [&bent, LATTICE_65_SIGNED, CURVE_SIGNED, ""] {
            let used = check_use(shown(signature), &known, HERE);
            assert_eq!(used, Err(NotGood::Signature));
        }
        let known = check_new(made(CURVE_KEY), HERE).unwrap();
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
