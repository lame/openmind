//! Gift cards. Whoever has the code turns the card into credit, once and as a whole.

use std::fmt;
use std::str::FromStr;

use jiff::civil::Date;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{Id, Merchant};
use crate::secret::Secret;
use crate::totp::base32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GiftCardState {
    Active,
    /// It became the credit of someone.
    Used,
    /// It was paid back, or the bank of the buyer took the money back.
    Void,
    /// Nobody used it in time.
    Expired,
}

/// How it stands today. The last day still counts. One that nobody used in time is over at once,
/// also before the books say so.
pub fn state_on(state: GiftCardState, last_day: Option<Date>, today: Date) -> GiftCardState {
    let is_late = last_day.is_some_and(|last| last < today);
    if state == GiftCardState::Active && is_late {
        GiftCardState::Expired
    } else {
        state
    }
}

const LETTERS: usize = 16;
const RANDOM_BYTES: usize = 10;

/// Sixteen letters and digits: too many to guess. It is as good as money, so it is never logged.
#[derive(Clone, Debug)]
pub struct GiftCode(Secret);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAGiftCode;

impl fmt::Display for NotAGiftCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the code of a gift card has 16 letters and digits")
    }
}

impl std::error::Error for NotAGiftCode {}

impl GiftCode {
    pub fn new(random: [u8; RANDOM_BYTES]) -> Self {
        Self(Secret::new(base32(&random)))
    }

    /// Without the dashes.
    pub fn secret(&self) -> &Secret {
        &self.0
    }

    /// Four groups of four, which is easier to copy from paper.
    pub fn in_groups(&self) -> Secret {
        let mut text = String::new();
        for (place, letter) in self.0.reveal().chars().enumerate() {
            if place > 0 && place.is_multiple_of(4) {
                text.push('-');
            }
            text.push(letter);
        }
        Secret::new(text)
    }
}

impl FromStr for GiftCode {
    type Err = NotAGiftCode;

    /// People type it with or without the dashes, and in small letters. It has no 0 and no 1, so
    /// those are the letters that look like them.
    fn from_str(typed: &str) -> Result<Self, NotAGiftCode> {
        let kept = typed.chars().filter(|one| !matches!(one, ' ' | '-'));
        let letters = kept.take(LETTERS.saturating_add(1)).map(|one| match one {
            '0' => 'O',
            '1' => 'I',
            other => other.to_ascii_uppercase(),
        });
        let code: String = letters.collect();
        let is_code = code.len() == LETTERS && code.bytes().all(|one| one.is_ascii_alphanumeric());
        is_code.then(|| Self(Secret::new(code))).ok_or(NotAGiftCode)
    }
}

/// The code of a card that another system sold, as it is kept. Such a code may be short enough to
/// guess, so it is good only at the desk of the merchant who owes for it.
pub fn code_from_elsewhere(merchant: &Id<Merchant>, typed: &str) -> Secret {
    let letters = typed.chars().filter(char::is_ascii_alphanumeric);
    let letters: String = letters.map(|one| one.to_ascii_uppercase()).collect();
    Secret::new(format!("{merchant}:{letters}"))
}

/// A code as it stands on the card, also of one from elsewhere.
pub fn on_the_card(code: &str) -> &str {
    code.rsplit_once(':').map_or(code, |(_, typed)| typed)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn a_code_from_elsewhere_is_good_for_one_merchant() {
        let code = |merchant, typed| {
            let code = code_from_elsewhere(&Id::example(merchant), typed);
            code.reveal().to_owned()
        };
        assert_eq!(code(1, "ab-12"), code(1, " AB 12 "));
        assert_ne!(code(1, "ab-12"), code(2, "ab-12"));
        // A code of ours never looks like it.
        assert!(code(1, "ab-12").contains(':'));
    }

    #[test]
    fn a_code_reads_however_it_is_typed() {
        let code = GiftCode::new([0x39, 0xce, 0, 7, 255, 1, 2, 3, 4, 5]);
        let shown = code.in_groups();
        assert_eq!(shown.reveal().len(), 19);
        let read = |typed: &str| {
            typed
                .parse::<GiftCode>()
                .map(|code| code.0.reveal().to_owned())
        };
        let plain = code.secret().reveal().to_owned();
        assert_eq!(read(shown.reveal()), Ok(plain.clone()));
        let small = shown
            .reveal()
            .to_lowercase()
            .replace('-', " ")
            .replace('o', "0");
        assert_eq!(read(&small), Ok(plain.clone()));
        for wrong in [
            "",
            "ABCD",
            &format!("{plain}A"),
            &plain.replacen('A', "%", 1),
        ] {
            assert_eq!(read(wrong), Err(NotAGiftCode), "{wrong}");
        }
    }

    #[test]
    fn a_card_is_good_through_its_last_day() {
        use GiftCardState::{Active, Expired, Used};
        let last = Some(date(2027, 1, 31));
        let on = |state, today| state_on(state, last, today);
        assert_eq!(on(Active, date(2027, 1, 31)), Active);
        assert_eq!(on(Active, date(2027, 2, 1)), Expired);
        assert_eq!(on(Used, date(2027, 2, 1)), Used);
        assert_eq!(state_on(Active, None, date(2099, 1, 1)), Active);
    }
}
