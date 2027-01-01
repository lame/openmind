//! A client asks for their record to be erased.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What has to be settled first, before a record can be erased.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Unsettled {
    /// They have or had a role, taught or were paid. What staff did stays under their name.
    WorksHere,
    /// A membership that has not ended, as the member or as the payer.
    Membership,
    /// A place, a wait or a hold in a session that is not over, or in a course that is not over.
    Coming,
    /// A standing time that has not ended.
    StandingTime,
    /// An open appointment request.
    Request,
    /// An order that waits for payment or is open, a fee that is due, or a payment that the bank
    /// took back and nobody settled.
    Unpaid,
    /// A payment or a refund is not settled, or a card is being saved.
    PaymentUnderWay,
    /// A pass that is active or paused.
    Pass,
    /// The credit at a merchant is not zero.
    Credit,
    /// They look after someone who has no other guardian.
    OnlyGuardian,
    /// An import still has work to do, or a file that was not read yet.
    Import,
}

/// Where the name of a client still stands in text that staff look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MentionIn {
    /// The title or notes of a task.
    Task,
    /// A note about someone else.
    Note,
    /// What someone is paid extra, or why it is held.
    Pay,
    /// The payee or note of an expense.
    Expense,
}

fn collapsed(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|letter| match letter {
            '\u{2018}' | '\u{2019}' => '\'',
            other => other,
        })
        .collect();
    let words: Vec<_> = text.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// Whether what was typed is the name on the record. Space and case do not matter.
pub fn is_named(typed: &str, given: &str, family: &str) -> bool {
    let typed = collapsed(typed);
    if typed.is_empty() {
        return false;
    }
    let name = collapsed(&format!("{given} {family}"));
    !name.is_empty() && typed == name
}

#[cfg(test)]
mod tests {
    use super::is_named;

    #[test]
    fn space_and_case_do_not_matter() {
        assert!(is_named("Eve Hill", "Eve", "Hill"));
        assert!(is_named("  eve   HILL ", "Eve", "Hill"));
        assert!(is_named("Eve", "Eve", ""));
        assert!(is_named("Hill", "", "Hill"));
    }

    #[test]
    fn the_whole_name_is_needed() {
        assert!(!is_named("Eve", "Eve", "Hill"));
        assert!(!is_named("Hill", "Eve", "Hill"));
        assert!(!is_named("Eve Hill", "Eve", "Ives"));
        assert!(!is_named("", "", ""));
        assert!(!is_named("   ", "Eve", "Hill"));
        assert!(!is_named("", "Eve", ""));
    }

    #[test]
    fn curly_apostrophes_are_the_same_as_straight_ones() {
        assert!(is_named("O\u{2019}Brien", "O'Brien", ""));
        assert!(is_named("O\u{2018}Brien", "O'Brien", ""));
        assert!(is_named("O'Brien", "O\u{2019}Brien", ""));
    }
}
