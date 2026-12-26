//! The six digits of an authenticator app (RFC 6238), in the one form that every app knows: SHA-1,
//! 30 seconds, six digits.

use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use sha1::Sha1;

use crate::keys::same;
use crate::secret::Secret;

pub const SECRET_BYTES: usize = 20;
const STEP_SECONDS: i64 = 30;
const CODES: u32 = 1_000_000;
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Five bits a letter, as apps and people type it.
pub fn base32(bytes: &[u8]) -> String {
    let mut text = String::new();
    let (mut held, mut bits) = (0_u32, 0_u32);
    for byte in bytes {
        held = ((held & 0xff) << 8) | u32::from(*byte);
        bits = bits.saturating_add(8);
        while bits >= 5 {
            bits = bits.saturating_sub(5);
            text.push(letter(held >> bits));
        }
    }
    if bits > 0 {
        text.push(letter(held << 5_u32.saturating_sub(bits)));
    }
    text
}

fn letter(bits: u32) -> char {
    let place = usize::try_from(bits & 31).unwrap_or_default();
    BASE32.get(place).copied().map_or('A', char::from)
}

fn unbase32(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let (mut held, mut bits) = (0_u32, 0_u32);
    for letter in text.bytes() {
        let place = BASE32.iter().position(|known| *known == letter)?;
        held = ((held & 0xff) << 5) | u32::try_from(place).ok()?;
        bits = bits.saturating_add(5);
        if bits >= 8 {
            bits = bits.saturating_sub(8);
            bytes.push(u8::try_from((held >> bits) & 0xff).ok()?);
        }
    }
    Some(bytes)
}

/// What the picture for the app holds.
pub fn address(company: &str, account: &str, secret: &Secret) -> String {
    let [company, account] = [company, account].map(encoded);
    let secret = secret.reveal();
    format!("otpauth://totp/{company}:{account}?secret={secret}&issuer={company}")
}

fn encoded(text: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
    text.bytes()
        .map(|byte| {
            if plain(byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

fn step(now: Timestamp) -> i64 {
    now.as_second().div_euclid(STEP_SECONDS)
}

fn code_at(key: &[u8], step: i64) -> Option<String> {
    let mut mac = Hmac::<Sha1>::new_from_slice(key).ok()?;
    mac.update(&step.to_be_bytes());
    let mac = mac.finalize().into_bytes();
    let start = usize::from(mac.last()? & 15);
    let four = mac.get(start..)?.first_chunk::<4>()?;
    let number = u32::from_be_bytes(*four) & 0x7fff_ffff;
    Some(format!("{:06}", number.checked_rem(CODES)?))
}

/// What the app shows, as a test needs to know it.
pub fn shown(secret: &Secret, now: Timestamp) -> Option<String> {
    code_at(&unbase32(secret.reveal())?, step(now))
}

/// The step a typed code belongs to, if it is right. A phone's clock may be 30 seconds off. A step
/// up to `last_step` was used before, so a code that someone watched does not work again.
pub fn check(secret: &Secret, typed: &str, last_step: i64, now: Timestamp) -> Option<i64> {
    let key = unbase32(secret.reveal())?;
    let typed: String = typed.chars().filter(|c| !c.is_whitespace()).collect();
    let steps = [-1, 0, 1].map(|off| step(now).saturating_add(off));
    steps.into_iter().find(|step| {
        let right = code_at(&key, *step);
        *step > last_step && right.is_some_and(|right| same(right.as_bytes(), typed.as_bytes()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(second).unwrap()
    }

    /// The key of RFC 6238, appendix B.
    fn known() -> Secret {
        Secret::new(base32(b"12345678901234567890"))
    }

    #[test]
    fn gives_the_codes_of_the_standard() {
        for (second, code) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_234_567_890, "005924"),
            (20_000_000_000, "353130"),
        ] {
            let step = second / 30;
            assert_eq!(check(&known(), code, 0, at(second)), Some(step), "{second}");
            assert_eq!(shown(&known(), at(second)).as_deref(), Some(code));
        }
    }

    #[test]
    fn a_code_works_once_and_for_a_minute_around_its_time() {
        let check = |last, second| check(&known(), "287 082", last, at(second));
        assert_eq!(check(0, 59), Some(1));
        assert_eq!(check(0, 89), Some(1));
        assert_eq!(check(0, 90), None);
        assert_eq!(check(0, 5), Some(1));
        assert_eq!(check(1, 59), None);
    }

    #[test]
    fn the_address_names_the_company_and_the_account() {
        let address = address("Bay & Sea", "ana@example.com", &known());
        assert_eq!(
            address,
            "otpauth://totp/Bay%20%26%20Sea:ana%40example.com?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=Bay%20%26%20Sea"
        );
    }

    #[test]
    fn base32_reads_back() {
        proptest!(|(bytes: Vec<u8>)| {
            prop_assert_eq!(unbase32(&base32(&bytes)), Some(bytes));
        });
    }
}
