//! Passwords: which ones are good enough, and how one is kept.

use std::borrow::Cow;

use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

use crate::keys::same;
use crate::secret::Secret;

const SHORTEST: usize = 10;
const LONGEST: usize = 128;
pub const SALT_BYTES: usize = 16;
const HASH_BYTES: usize = 32;

/// The cost that OWASP recommends for Argon2id: 19 MiB of memory, two passes, one lane.
const COST: Cost = Cost {
    memory: 19 * 1024,
    passes: 2,
};
const NAME: &str = "argon2id";

/// Long enough, and still among the first that anyone would try. Compared without signs and case.
const WELL_KNOWN: &[&str] = &[
    "123456789a",
    "1q2w3e4r5t",
    "1qaz2wsx3edc",
    "qwertyuiop",
    "qwerty12345",
    "qwerty123456",
    "asdfghjkl1",
    "zxcvbnm123",
    "abcdefghij",
    "abcd123456",
    "abc1234567",
    "a123456789",
    "password12",
    "password123",
    "password1234",
    "passwordpassword",
    "contrasena",
    "contrasena1",
    "contrasena123",
    "letmein123",
    "iloveyou12",
    "iloveyou123",
    "teamo12345",
    "welcome123",
    "welcome1234",
    "changeme123",
    "administrator",
    "princess123",
    "football123",
    "sunshine123",
    "yogayogayoga",
    "namaste123",
    "namaste1234",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeakPassword {
    TooShort,
    TooLong,
    WellKnown,
}

/// For the description of a field that sets a password. What few letters or digits alone are worth,
/// the web app says while someone types. Only the server knows the well-known ones.
#[derive(Debug)]
pub struct NewPassword;

impl JsonSchema for NewPassword {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "NewPassword".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "minLength": SHORTEST,
            "maxLength": LONGEST,
            "x-typed": "password",
        })
    }
}

/// Length counts, and signs do not: rules about signs make people choose worse ones.
pub fn check_strength(password: &Secret) -> Result<(), WeakPassword> {
    let letters = password.reveal().chars();
    let length = letters.clone().count();
    if length < SHORTEST {
        return Err(WeakPassword::TooShort);
    }
    if length > LONGEST {
        return Err(WeakPassword::TooLong);
    }
    let plain: String = letters
        .flat_map(char::to_lowercase)
        .filter(|letter| letter.is_alphanumeric())
        .collect();
    let mut kinds: Vec<char> = plain.chars().collect();
    kinds.sort_unstable();
    kinds.dedup();
    // Only digits is a date, a phone number or a row of keys.
    let digits = kinds.iter().all(char::is_ascii_digit);
    if kinds.len() < 4 || digits || WELL_KNOWN.contains(&plain.as_str()) {
        return Err(WeakPassword::WellKnown);
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Cost {
    memory: u32,
    passes: u32,
}

/// What is stored: the way, its cost, the salt and the hash. `Debug` shows only that there is one.
#[derive(Clone, PartialEq, Eq)]
pub struct PasswordHash(String);

impl std::fmt::Debug for PasswordHash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PasswordHash(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CannotHash;

impl PasswordHash {
    pub fn stored(text: String) -> Self {
        Self(text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn make(password: &Secret, salt: [u8; SALT_BYTES]) -> Result<Self, CannotHash> {
        let hash = hash(password, &salt, COST)?;
        let Cost { memory, passes } = COST;
        let [salt, hash] = [URL_SAFE_NO_PAD.encode(salt), URL_SAFE_NO_PAD.encode(hash)];
        Ok(Self(format!("{NAME}${memory}${passes}${salt}${hash}")))
    }

    /// A hash of another cost stays good, so the cost can be raised later.
    pub fn fits(&self, password: &Secret) -> bool {
        self.compare(password).unwrap_or(false)
    }

    fn compare(&self, password: &Secret) -> Option<bool> {
        let mut parts = self.0.split('$');
        let name = parts.next()?;
        let cost = Cost {
            memory: parts.next()?.parse().ok()?,
            passes: parts.next()?.parse().ok()?,
        };
        let salt = URL_SAFE_NO_PAD.decode(parts.next()?).ok()?;
        let expected = URL_SAFE_NO_PAD.decode(parts.next()?).ok()?;
        let found = hash(password, &salt, cost).ok()?;
        Some(name == NAME && same(&found, &expected))
    }
}

/// Takes as long as a real comparison, so an address nobody has cannot be told by the time.
pub fn waste_time(password: &Secret) {
    hash(password, &[0; SALT_BYTES], COST).ok();
}

fn hash(password: &Secret, salt: &[u8], cost: Cost) -> Result<[u8; HASH_BYTES], CannotHash> {
    let params = Params::new(cost.memory, cost.passes, 1, Some(HASH_BYTES));
    let params = params.map_err(|_| CannotHash)?;
    let mut hash = [0; HASH_BYTES];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.reveal().as_bytes(), salt, &mut hash)
        .map_err(|_| CannotHash)?;
    Ok(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret(text: &str) -> Secret {
        Secret::new(text.to_owned())
    }

    #[test]
    fn long_and_unusual_is_good_enough() {
        for (text, expected) in [
            ("three blue teapots", Ok(())),
            ("contraseña larga de Ana", Ok(())),
            ("Tr0ub4dor!", Ok(())),
            ("short", Err(WeakPassword::TooShort)),
            (&"ab cd ".repeat(30), Err(WeakPassword::TooLong)),
            ("Password-123", Err(WeakPassword::WellKnown)),
            ("2015-06-2019", Err(WeakPassword::WellKnown)),
            ("aaaaaaaaaaaa", Err(WeakPassword::WellKnown)),
            ("ababababababab", Err(WeakPassword::WellKnown)),
        ] {
            assert_eq!(check_strength(&secret(text)), expected, "{text}");
        }
    }

    #[test]
    fn only_the_same_password_fits() {
        let kept = PasswordHash::make(&secret("three blue teapots"), [7; SALT_BYTES]).unwrap();
        assert!(kept.as_str().starts_with("argon2id$19456$2$"));
        assert_eq!(format!("{kept:?}"), "PasswordHash(..)");
        assert!(kept.fits(&secret("three blue teapots")));
        assert!(!kept.fits(&secret("three blue teapot")));
        let other = PasswordHash::make(&secret("three blue teapots"), [8; SALT_BYTES]).unwrap();
        assert_ne!(kept, other);
        for broken in ["", "argon2id$1$1$$", "plain$19456$2$AAAA$AAAA"] {
            assert!(!PasswordHash::stored(broken.to_owned()).fits(&secret("three blue teapots")));
        }
    }

    #[test]
    fn matches_a_hash_made_elsewhere() {
        // By argon2-cffi: hash_secret_raw(password, b"somesaltsomesalt", 2, 19456, 1, 32, Type.ID)
        let kept =
            "argon2id$19456$2$c29tZXNhbHRzb21lc2FsdA$8hvc5KTcuS_3JghSiI7Zp0LNTnR8ZjFlxu46weahkLc";
        assert!(PasswordHash::stored(kept.to_owned()).fits(&secret("three blue teapots")));
    }
}
