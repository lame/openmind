//! A one-time code for the owner's first visit, without letters or digits that look alike.

use openmind_ports::ambient::Entropy;

/// No 0, 1, i, l or o, and no capitals that look like them.
const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789";
const LENGTH: usize = 24;
const CHUNK: usize = 32;
/// Four times the 54 letters, so no byte would favour one letter over another.
const ACCEPTED: u8 = 216;

/// Uses 4 of every 5 bytes, so each character is as likely as every other.
pub fn make(entropy: &dyn Entropy) -> String {
    let mut code = String::with_capacity(LENGTH);
    while code.len() < LENGTH {
        let mut bytes = [0u8; CHUNK];
        entropy.fill(&mut bytes);
        for byte in bytes {
            if code.len() == LENGTH {
                break;
            }
            if byte < ACCEPTED {
                push(&mut code, byte);
            }
        }
    }
    code
}

fn push(code: &mut String, byte: u8) {
    let index = usize::from(byte).checked_rem(ALPHABET.len()).unwrap_or(0);
    if let Some(letter) = ALPHABET.get(index).copied() {
        code.push(char::from(letter));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Cycling(std::cell::Cell<u8>);

    impl Entropy for Cycling {
        fn fill(&self, into: &mut [u8]) {
            for byte in into {
                *byte = self.0.get();
                self.0.set(self.0.get().wrapping_add(1));
            }
        }
    }

    fn is_clear(letter: char) -> bool {
        !['0', '1', 'i', 'l', 'o', 'I', 'L', 'O'].contains(&letter)
    }

    #[test]
    fn makes_twenty_four_clear_characters() {
        let entropy = Cycling(std::cell::Cell::new(0));
        let code = make(&entropy);
        assert_eq!(code.len(), LENGTH);
        assert_eq!(ALPHABET.len(), 54);
        for letter in code.chars() {
            assert!(is_clear(letter), "{letter}");
            assert!(letter.is_ascii_alphanumeric(), "{letter}");
        }
    }

    #[test]
    fn skips_bytes_above_the_accepted_range() {
        let entropy = Cycling(std::cell::Cell::new(216));
        let code = make(&entropy);
        assert_eq!(code.len(), LENGTH);
        assert!(code.chars().all(is_clear));
    }
}
