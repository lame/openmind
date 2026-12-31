//! The ticket that carries the right to take a company's root key to another instance.

use std::fmt;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use hkdf::Hkdf;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::keys::{CannotOpen, RootKey};
use crate::secret::Secret;

const START: &str = "openmind-move-1.";
const AAD_START: &str = "openmind-move-1\n";
const SALT: &[u8] = b"openmind move";
const TAKE_INFO: &[u8] = b"take";
const WRAP_INFO: &[u8] = b"root key";
const SECRET_BYTES: usize = 32;
const SECRET_TEXT: usize = 43;
const NONCE_BYTES: usize = 12;
const LONGEST: usize = 300;
const LONGEST_HOST: usize = 253;

/// Not a ticket of the form this release knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotATicket;

impl fmt::Display for NotATicket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a move ticket")
    }
}

impl std::error::Error for NotATicket {}

/// The secret of a ticket and the address of the instance that made it.
#[derive(Clone)]
pub struct MoveTicket {
    secret: Zeroizing<[u8; SECRET_BYTES]>,
    from: String,
}

impl fmt::Debug for MoveTicket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MoveTicket(..)")
    }
}

fn is_label(label: &str) -> bool {
    !label.is_empty()
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn is_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= LONGEST_HOST
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host.split('.').all(is_label)
}

fn is_port(port: &str) -> bool {
    !port.starts_with(['0', '+']) && port.parse::<u16>().is_ok_and(|number| number > 0)
}

fn split_origin(origin: &str) -> Option<(&str, Option<&str>, bool)> {
    if origin.is_empty() || origin.len() > LONGEST {
        return None;
    }
    let (one, is_local) = match origin.strip_prefix("https://") {
        Some(rest) => (rest, false),
        None => (origin.strip_prefix("http://")?, true),
    };
    let forbidden = one.bytes().any(|byte| {
        matches!(byte, b'/' | b'?' | b'#' | b'@')
            || byte.is_ascii_whitespace()
            || byte.is_ascii_control()
    });
    if forbidden {
        return None;
    }
    let (host, port) = match one.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (one, None),
    };
    Some((host, port, is_local))
}

pub(crate) fn is_good_origin(origin: &str) -> bool {
    let Some((host, port, is_local)) = split_origin(origin) else {
        return false;
    };
    if !is_host(host) {
        return false;
    }
    if is_local {
        let is_own = host == "localhost" || host == "127.0.0.1";
        return is_own && port.is_some_and(is_port);
    }
    port.is_none_or(is_port)
}

fn text_of(bytes: &[u8; SECRET_BYTES]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn derived<const N: usize>(secret: &[u8; SECRET_BYTES], info: &[u8]) -> Zeroizing<[u8; N]> {
    let mut out = Zeroizing::new([0; N]);
    // Fails only for keys longer than 8160 bytes.
    Hkdf::<Sha256>::new(Some(SALT), secret)
        .expand(info, out.as_mut_slice())
        .ok();
    out
}

impl MoveTicket {
    pub fn new(secret: Zeroizing<[u8; SECRET_BYTES]>, from: String) -> Self {
        Self { secret, from }
    }

    /// From 32 fresh random bytes.
    pub fn new_random(secret: [u8; SECRET_BYTES], from: String) -> Self {
        Self::new(Zeroizing::new(secret), from)
    }

    /// The text that a person copies: the secret, then the address of the old instance.
    pub fn text(&self) -> Secret {
        Secret::new(format!("{START}{}.{}", text_of(&self.secret), self.from))
    }

    /// Strict: only the one form that [`Self::text`] writes is read.
    pub fn read(text: &str) -> Result<Self, NotATicket> {
        let text = text.trim();
        if text.len() > LONGEST {
            return Err(NotATicket);
        }
        let body = text.strip_prefix(START).ok_or(NotATicket)?;
        let (secret, from) = body.split_once('.').ok_or(NotATicket)?;
        if secret.len() != SECRET_TEXT || !is_good_origin(from) {
            return Err(NotATicket);
        }
        let bytes = URL_SAFE_NO_PAD.decode(secret).map_err(|_| NotATicket)?;
        if URL_SAFE_NO_PAD.encode(&bytes) != secret {
            return Err(NotATicket);
        }
        let secret = <[u8; SECRET_BYTES]>::try_from(bytes.as_slice()).map_err(|_| NotATicket)?;
        Ok(Self::new(Zeroizing::new(secret), from.to_owned()))
    }

    pub fn from_address(&self) -> &str {
        &self.from
    }

    /// Proves that whoever has this has the ticket, without giving the ticket away.
    pub fn take(&self) -> Secret {
        let bytes: Zeroizing<[u8; SECRET_BYTES]> = derived(&self.secret, TAKE_INFO);
        Secret::new(text_of(&bytes))
    }

    fn wrap_key(&self) -> Zeroizing<[u8; SECRET_BYTES]> {
        derived(&self.secret, WRAP_INFO)
    }

    /// Seals the root key for the new instance. `nonce` is random and used once.
    pub fn seal_root(&self, root: &RootKey, nonce: [u8; NONCE_BYTES]) -> String {
        let key = self.wrap_key();
        let aad = format!("{AAD_START}{}", self.from);
        let payload = Payload {
            msg: root.raw(),
            aad: aad.as_bytes(),
        };
        let cipher = ChaCha20Poly1305::new((&*key).into());
        let hidden = cipher
            .encrypt(&Nonce::from(nonce), payload)
            .unwrap_or_default();
        let whole = [nonce.as_slice(), &hidden].concat();
        URL_SAFE_NO_PAD.encode(whole)
    }

    /// Opens a sealed root key of this ticket and this old instance.
    pub fn open_root(&self, sealed: &str) -> Result<RootKey, CannotOpen> {
        let whole = URL_SAFE_NO_PAD.decode(sealed).map_err(|_| CannotOpen)?;
        let (nonce, hidden) = whole.split_first_chunk::<NONCE_BYTES>().ok_or(CannotOpen)?;
        let key = self.wrap_key();
        let aad = format!("{AAD_START}{}", self.from);
        let payload = Payload {
            msg: hidden,
            aad: aad.as_bytes(),
        };
        let plain = Zeroizing::new(
            ChaCha20Poly1305::new((&*key).into())
                .decrypt(&Nonce::from(*nonce), payload)
                .map_err(|_| CannotOpen)?,
        );
        let raw = <[u8; SECRET_BYTES]>::try_from(plain.as_slice()).map_err(|_| CannotOpen)?;
        Ok(RootKey::from_raw(raw))
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;
    use crate::keys::{CannotOpen, RootKey};

    fn ticket(from: &str) -> MoveTicket {
        MoveTicket::new(Zeroizing::new([7; SECRET_BYTES]), from.to_owned())
    }

    #[derive(Deserialize)]
    struct Vector {
        secret: String,
        origin: String,
        root: String,
        nonce: String,
        take: String,
        sealed: String,
    }

    fn vector() -> Vector {
        serde_json::from_str(include_str!("vector.json")).unwrap()
    }

    fn decode_32(text: &str) -> [u8; 32] {
        let bytes = URL_SAFE_NO_PAD.decode(text).unwrap();
        <[u8; 32]>::try_from(bytes.as_slice()).unwrap()
    }

    #[test]
    fn a_ticket_reads_back_and_tells_nobody_its_secret() {
        let one = ticket("https://old.example.com");
        assert_eq!(
            one.text().reveal(),
            format!(
                "openmind-move-1.{}.https://old.example.com",
                text_of(&[7; 32])
            )
        );
        let read = MoveTicket::read(&format!("  {}  ", one.text().reveal())).unwrap();
        assert_eq!(read.take(), one.take());
        assert_eq!(read.from_address(), "https://old.example.com");
        assert_eq!(format!("{one:?}"), "MoveTicket(..)");
        assert_eq!(one.take().reveal().len(), 43);
        assert!(!one.take().reveal().contains(text_of(&[7; 32]).as_str()));
        for local in ["http://localhost:3000", "http://127.0.0.1:8080"] {
            let text = format!("openmind-move-1.{}.{local}", text_of(&[7; 32]));
            assert!(MoveTicket::read(&text).is_ok());
        }
    }

    #[test]
    fn a_wrong_ticket_is_refused_in_every_way() {
        let good = format!(
            "openmind-move-1.{}.https://old.example.com",
            text_of(&[7; 32])
        );
        let bad_secret = format!("openmind-move-1.{}.https://old.example.com", "A".repeat(42));
        let secret = text_of(&[7; 32]);
        let mut noncanonical = secret.clone().into_bytes();
        let last = noncanonical.len().saturating_sub(1);
        noncanonical[last] = if noncanonical[last] == b'B' {
            b'C'
        } else {
            b'B'
        };
        let noncanonical = String::from_utf8(noncanonical).unwrap();
        let changed = format!("openmind-move-1.{noncanonical}.https://old.example.com");
        let too_long = format!("{good}x{}", "y".repeat(300));
        let cases = [
            String::new(),
            "openmind-move-2.abc".to_owned(),
            format!("{good}."),
            bad_secret,
            changed,
            format!("openmind-move-1.{}.", text_of(&[7; 32])),
            format!(
                "openmind-move-1.{}.https://old.example.com/path",
                text_of(&[7; 32])
            ),
            format!(
                "openmind-move-1.{}.https://user@old.example.com",
                text_of(&[7; 32])
            ),
            format!(
                "openmind-move-1.{}.https://old.example.com?x=1",
                text_of(&[7; 32])
            ),
            format!(
                "openmind-move-1.{}.http://old.example.com",
                text_of(&[7; 32])
            ),
            format!("openmind-move-1.{}.http://localhost", text_of(&[7; 32])),
            format!("openmind-move-1.{}.https://", text_of(&[7; 32])),
            too_long,
        ];
        for case in cases {
            assert_eq!(MoveTicket::read(&case).err(), Some(NotATicket), "{case}");
        }
    }

    #[test]
    fn the_root_key_opens_only_with_its_own_ticket_and_origin() {
        let root = RootKey::read(&URL_SAFE_NO_PAD.encode([5; 32])).unwrap();
        let one = ticket("https://old.example.com");
        let sealed = one.seal_root(&root, [9; 12]);
        assert_eq!(
            one.open_root(&sealed).unwrap().text().reveal(),
            root.text().reveal()
        );
        let other_ticket = MoveTicket::new(
            Zeroizing::new([8; SECRET_BYTES]),
            "https://old.example.com".to_owned(),
        );
        let other_origin = ticket("https://other.example.com");
        for (key, text) in [
            (&other_ticket, sealed.as_str()),
            (&other_origin, sealed.as_str()),
            (&one, "not base64!"),
            (&one, &sealed[..sealed.len().saturating_sub(1)]),
        ] {
            assert_eq!(key.open_root(text).err(), Some(CannotOpen));
        }
        let mut changed = sealed.into_bytes();
        let last = changed.len().saturating_sub(1);
        changed[last] = if changed[last] == b'A' { b'B' } else { b'A' };
        let changed = String::from_utf8(changed).unwrap();
        assert_eq!(one.open_root(&changed).err(), Some(CannotOpen));
    }

    #[test]
    fn the_vector_file_keeps_its_values_for_the_installer() {
        let v = vector();
        let secret = Zeroizing::new(decode_32(&v.secret));
        let ticket = MoveTicket::new(secret, v.origin.clone());
        assert_eq!(ticket.take().reveal(), v.take);
        let root = RootKey::read(&v.root).unwrap();
        let nonce_bytes = URL_SAFE_NO_PAD.decode(&v.nonce).unwrap();
        let nonce = <[u8; NONCE_BYTES]>::try_from(nonce_bytes.as_slice()).unwrap();
        assert_eq!(ticket.seal_root(&root, nonce), v.sealed);
        assert_eq!(
            ticket.open_root(&v.sealed).unwrap().text().reveal(),
            root.text().reveal()
        );
    }
}
