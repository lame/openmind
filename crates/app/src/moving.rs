//! Moving a studio to another host: the owner's ticket and the old side's answers.

pub mod door;
pub mod new;
pub mod noes;
pub mod old;
pub mod ticket;

use openmind_core::locale::Locale;
use openmind_ports::ambient::Entropy;

/// The subject and text of the test email that a rehearsal sends.
pub fn test_email(locale: &str, code: &str) -> (String, String) {
    let locale = locale.parse::<Locale>().unwrap_or_default();
    let letter = crate::words::move_test_email(&locale, code);
    (letter.subject, letter.text)
}

/// Six digits that only chance knows.
pub fn email_code(random: &dyn Entropy) -> String {
    let mut bytes = [0_u8; 8];
    random.fill(&mut bytes);
    let number = u64::from_be_bytes(bytes)
        .checked_rem(1_000_000)
        .unwrap_or(0);
    format!("{number:06}")
}
