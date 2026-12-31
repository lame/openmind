//! A sealed copy of a company's root key, that only the offline key can open.
//!
//! The offline key's name is the first 16 bytes of the SHA-256 of the 1,568-byte public half, in
//! base64url without padding. The private half is the 64-byte seed `d` then `z` of FIPS 203, not
//! the expanded key.
//!
//! The form is fixed for good, so another program can open it too:
//!
//! ```text
//! text = "1." + base64url without padding of:
//!   the ML-KEM-1024 ciphertext (1,568 bytes)
//!   then the AES-256-GCM output of the 32 raw bytes of the root key (32 + 16 bytes)
//! ```
//!
//! The shared secret is the ML-KEM shared secret. HKDF-SHA-256 with salt `openmind`, input the
//! shared secret, and info `root key for ` followed by the offline key's name gives 44 bytes: the
//! AES key (32), then the nonce (12). The associated data is the company's name as UTF-8.
//!
//! The seed, chance, shared secret, derived key bytes and opened bytes that this module holds are
//! wiped when dropped. Copies that the ML-KEM and AES-GCM crates make are left to those crates.

use std::fmt;

use aes_gcm::aead::consts::U12;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key as AesKey, Nonce};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hkdf::Hkdf;
use ml_kem::ml_kem_1024::{Ciphertext, DecapsulationKey, EncapsulationKey};
use ml_kem::{B32, Decapsulate, Key, KeyExport, Seed};
use sha2::{Digest, Sha256};
/// Wipes its contents when dropped; used for seeds and chances.
pub use zeroize::Zeroizing;

use crate::keys::{CannotOpen, NotAKey, RootKey};
use crate::secret::Secret;

const VERSION: &str = "1.";
const SEED_BYTES: usize = 64;
const KEY_BYTES: usize = 1568;
const CIPHERTEXT_BYTES: usize = 1568;
const HIDDEN_BYTES: usize = 48;
const SEALED_BYTES: usize = 1616;
const DERIVED_BYTES: usize = 44;

/// The private half of an offline key. It is wiped from memory when dropped.
pub struct OfflineKey(Zeroizing<[u8; SEED_BYTES]>);

impl fmt::Debug for OfflineKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OfflineKey(..)")
    }
}

/// The public half of an offline key. It seals copies and never opens them.
#[derive(Clone)]
pub struct SealingKey(EncapsulationKey);

impl fmt::Debug for SealingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SealingKey(..)")
    }
}

fn name_of(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let first: Vec<u8> = digest.iter().take(16).copied().collect();
    URL_SAFE_NO_PAD.encode(first)
}

fn derived(
    shared: &[u8],
    offline_name: &str,
) -> Result<Zeroizing<[u8; DERIVED_BYTES]>, CannotOpen> {
    let mut out = Zeroizing::new([0; DERIVED_BYTES]);
    let info = format!("root key for {offline_name}");
    Hkdf::<Sha256>::new(Some(b"openmind"), shared)
        .expand(info.as_bytes(), out.as_mut_slice())
        .map_err(|_| CannotOpen)?;
    Ok(out)
}

type Parts<'a> = (&'a AesKey<Aes256Gcm>, &'a Nonce<U12>);

fn parts(derived: &Zeroizing<[u8; DERIVED_BYTES]>) -> Result<Parts<'_>, CannotOpen> {
    let (key_bytes, rest) = derived
        .as_slice()
        .split_first_chunk::<32>()
        .ok_or(CannotOpen)?;
    let (nonce_bytes, rest) = rest.split_first_chunk::<12>().ok_or(CannotOpen)?;
    if !rest.is_empty() {
        return Err(CannotOpen);
    }
    Ok((
        AesKey::<Aes256Gcm>::cast_from_core(key_bytes),
        Nonce::<U12>::cast_from_core(nonce_bytes),
    ))
}

impl OfflineKey {
    /// From the 64 random bytes that are the private half.
    pub fn from_seed(seed: Zeroizing<[u8; SEED_BYTES]>) -> Self {
        Self(seed)
    }

    /// Reads 64 bytes written in base64url without padding.
    pub fn read(text: &str) -> Result<Self, NotAKey> {
        let bytes = Zeroizing::new(URL_SAFE_NO_PAD.decode(text.trim()).map_err(|_| NotAKey)?);
        let seed = <[u8; SEED_BYTES]>::try_from(bytes.as_slice()).map_err(|_| NotAKey)?;
        Ok(Self::from_seed(Zeroizing::new(seed)))
    }

    /// The same text [`Self::read`] takes.
    pub fn text(&self) -> Secret {
        Secret::new(URL_SAFE_NO_PAD.encode(self.0.as_slice()))
    }

    fn decapsulation(&self) -> DecapsulationKey {
        let seed: &Seed = (&*self.0).into();
        <DecapsulationKey as ml_kem::KeyInit>::new(seed)
    }

    /// The public half that seals copies for this key.
    pub fn sealing_key(&self) -> SealingKey {
        SealingKey(self.decapsulation().encapsulation_key().clone())
    }

    /// Opens a copy sealed to this key for `company`.
    pub fn open(&self, company: &str, sealed: &str) -> Result<RootKey, CannotOpen> {
        let body = sealed.strip_prefix(VERSION).ok_or(CannotOpen)?;
        let whole = Zeroizing::new(URL_SAFE_NO_PAD.decode(body).map_err(|_| CannotOpen)?);
        if whole.len() != SEALED_BYTES {
            return Err(CannotOpen);
        }
        let (ciphertext, hidden) = whole
            .split_first_chunk::<CIPHERTEXT_BYTES>()
            .ok_or(CannotOpen)?;
        if hidden.len() != HIDDEN_BYTES {
            return Err(CannotOpen);
        }
        let ciphertext: &Ciphertext = ciphertext.into();
        let key = self.decapsulation();
        let shared = Zeroizing::new(key.decapsulate(ciphertext));
        let name = name_of(key.encapsulation_key().to_bytes().as_slice());
        let derived = derived(shared.as_slice(), &name)?;
        let (aes_key, nonce) = parts(&derived)?;
        let plain = Zeroizing::new(
            Aes256Gcm::new(aes_key)
                .decrypt(
                    nonce,
                    Payload {
                        msg: hidden,
                        aad: company.as_bytes(),
                    },
                )
                .map_err(|_| CannotOpen)?,
        );
        let raw = <[u8; 32]>::try_from(plain.as_slice()).map_err(|_| CannotOpen)?;
        Ok(RootKey::from_raw(raw))
    }
}

impl SealingKey {
    /// Reads exactly 1,568 bytes written in base64url without padding, as a valid key.
    pub fn read(text: &str) -> Result<Self, NotAKey> {
        let bytes = URL_SAFE_NO_PAD.decode(text.trim()).map_err(|_| NotAKey)?;
        if bytes.len() != KEY_BYTES {
            return Err(NotAKey);
        }
        let key = Key::<EncapsulationKey>::try_from(bytes).map_err(|_| NotAKey)?;
        let inner = EncapsulationKey::new(&key).map_err(|_| NotAKey)?;
        Ok(Self(inner))
    }

    /// The same text [`Self::read`] takes.
    pub fn text(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0.to_bytes().as_slice())
    }

    /// The first 16 bytes of the SHA-256 of the key, in base64url.
    pub fn name(&self) -> String {
        name_of(self.0.to_bytes().as_slice())
    }

    /// The name and public half on one line, as the control Worker reads it.
    pub fn line(&self) -> String {
        format!("{} {}", self.name(), self.text())
    }

    /// Reads that line: exactly two words, and the name must be this key's own.
    pub fn read_line(text: &str) -> Result<Self, NotAKey> {
        let mut words = text.split_whitespace();
        let name = words.next().ok_or(NotAKey)?;
        let public = words.next().ok_or(NotAKey)?;
        if words.next().is_some() {
            return Err(NotAKey);
        }
        let key = Self::read(public)?;
        if key.name() != name {
            return Err(NotAKey);
        }
        Ok(key)
    }

    /// Seals a root key to this public half, with fresh random bytes.
    pub fn seal(
        &self,
        company: &str,
        root: &RootKey,
        chance: Zeroizing<[u8; 32]>,
    ) -> Result<String, CannotOpen> {
        let bits: &B32 = (&*chance).into();
        let (ciphertext, shared) = self.0.encapsulate_deterministic(bits);
        drop(chance);
        let shared = Zeroizing::new(shared);
        let derived = derived(shared.as_slice(), &self.name())?;
        let (aes_key, nonce) = parts(&derived)?;
        let hidden = Aes256Gcm::new(aes_key)
            .encrypt(
                nonce,
                Payload {
                    msg: root.raw(),
                    aad: company.as_bytes(),
                },
            )
            .map_err(|_| CannotOpen)?;
        let mut whole = ciphertext.as_slice().to_vec();
        whole.extend_from_slice(&hidden);
        Ok(format!("{VERSION}{}", URL_SAFE_NO_PAD.encode(whole)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::hex;

    fn offline() -> OfflineKey {
        OfflineKey::from_seed(Zeroizing::new([7; SEED_BYTES]))
    }

    fn root() -> RootKey {
        RootKey::from_raw([5; 32])
    }

    #[test]
    fn a_sealed_copy_opens_with_the_offline_key_and_no_other() {
        let key = offline();
        let sealing = key.sealing_key();
        let sealed = sealing
            .seal("harbour-yoga", &root(), Zeroizing::new([9; 32]))
            .unwrap();
        assert_eq!(
            key.open("harbour-yoga", &sealed).unwrap().raw(),
            root().raw()
        );
        let other = OfflineKey::from_seed(Zeroizing::new([8; SEED_BYTES]));
        let changed_at = sealed.len() / 2;
        let mut bytes = sealed.clone().into_bytes();
        bytes[changed_at] = if bytes[changed_at] == b'A' {
            b'B'
        } else {
            b'A'
        };
        let changed = String::from_utf8(bytes).unwrap();
        let mutations = [
            ("another-company", sealed.as_str()),
            ("harbour-yoga", &changed),
            ("harbour-yoga", "2.AAAA"),
            ("harbour-yoga", "not a sealed copy"),
            ("harbour-yoga", "1.AAAA"),
            ("harbour-yoga", &sealed[..sealed.len() - 1]),
        ];
        for (company, text) in mutations {
            assert!(key.open(company, text).is_err(), "{company}");
        }
        assert!(other.open("harbour-yoga", &sealed).is_err());
    }

    #[test]
    fn the_public_half_reads_back_and_refuses_other_shapes() {
        let sealing = offline().sealing_key();
        let text = sealing.text();
        let read = SealingKey::read(&text).unwrap();
        assert_eq!(read.text(), text);
        assert_eq!(read.name(), sealing.name());
        assert_eq!(read.name().len(), 22);
        for bad in [
            String::new(),
            URL_SAFE_NO_PAD.encode([0u8; 100]),
            URL_SAFE_NO_PAD.encode([0u8; KEY_BYTES + 1]),
            URL_SAFE_NO_PAD.encode([0xff; KEY_BYTES]),
        ] {
            assert!(SealingKey::read(&bad).is_err());
        }
    }

    #[test]
    fn the_private_half_reads_back_and_opens() {
        let key = offline();
        let text = key.text();
        let read = OfflineKey::read(&format!("  {}  ", text.reveal())).unwrap();
        let sealed = read
            .sealing_key()
            .seal("harbour-yoga", &root(), Zeroizing::new([9; 32]))
            .unwrap();
        assert_eq!(
            read.open("harbour-yoga", &sealed).unwrap().raw(),
            root().raw()
        );
        for bad in [
            String::new(),
            URL_SAFE_NO_PAD.encode([1u8; 63]),
            URL_SAFE_NO_PAD.encode([1u8; 65]),
            "not base64!".to_owned(),
        ] {
            assert!(OfflineKey::read(&bad).is_err());
        }
    }

    #[test]
    fn a_copy_sealed_by_openssl_opens() {
        let key = offline();
        let sealed = include_str!("offline/openssl.txt").trim();
        assert_eq!(
            key.open("harbour-yoga", sealed).unwrap().raw(),
            root().raw()
        );
    }

    #[test]
    fn a_setting_line_names_the_key_and_refuses_a_change() {
        let sealing = offline().sealing_key();
        let line = sealing.line();
        let read = SealingKey::read_line(&line).unwrap();
        assert_eq!(read.name(), sealing.name());
        assert_eq!(read.text(), sealing.text());
        let too_short = sealing.name();
        let too_long = format!("{} {}", sealing.name(), sealing.text());
        let wrong_name = format!(
            "{} {}",
            OfflineKey::from_seed(Zeroizing::new([8; SEED_BYTES]))
                .sealing_key()
                .name(),
            sealing.text()
        );
        for bad in [
            too_short,
            format!("{too_long} extra"),
            wrong_name,
            String::new(),
        ] {
            assert!(SealingKey::read_line(&bad).is_err(), "{bad}");
        }
        let mut bytes = line.into_bytes();
        let at = bytes.len() - 10;
        bytes[at] = if bytes[at] == b'A' { b'B' } else { b'A' };
        let changed = String::from_utf8(bytes).unwrap();
        assert!(SealingKey::read_line(&changed).is_err());
    }

    #[test]
    fn two_seals_with_different_chance_differ() {
        let sealing = offline().sealing_key();
        let one = sealing
            .seal("harbour-yoga", &root(), Zeroizing::new([1; 32]))
            .unwrap();
        let two = sealing
            .seal("harbour-yoga", &root(), Zeroizing::new([2; 32]))
            .unwrap();
        assert_ne!(one, two);
    }

    #[test]
    fn nothing_secret_is_printed() {
        let key = offline();
        assert_eq!(format!("{key:?}"), "OfflineKey(..)");
        assert_eq!(format!("{:?}", key.sealing_key()), "SealingKey(..)");
        let root = root();
        assert_eq!(format!("{root:?}"), "RootKey(..)");
        assert!(!format!("{:?}", key.text()).contains(key.text().reveal()));
    }

    #[test]
    fn a_fixed_example_keeps_its_form_for_ever() {
        let key = offline();
        let sealing = key.sealing_key();
        let sealed = sealing
            .seal("harbour-yoga", &root(), Zeroizing::new([9; 32]))
            .unwrap();
        assert_eq!(sealing.name(), "E4jELua9UsjAp7IhagZ1nA");
        assert_eq!(root().name(), "MOPTThjTsWI9iJCA5FYuwg");
        assert_eq!(
            hex(&Sha256::digest(sealed.as_bytes())),
            "a2ef03e22f6cc7a9c0109033c57c4e55ad37c0fce8db802bf947accc7f09436a"
        );
        assert_eq!(
            key.open("harbour-yoga", &sealed).unwrap().raw(),
            root().raw()
        );
    }
}
