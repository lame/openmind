//! A client brings a friend. The friend pays less for the first thing they buy, and the client gets
//! credit once the friend has come.

use jiff::SignedDuration;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::order::OrderState;

/// How long after a visit it counts. By then staff have put right who came.
pub const COUNTS_AFTER: SignedDuration = SignedDuration::from_hours(24);

/// Who wants to use the code of a client.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FriendFacts {
    /// It is their own code, or that of someone they share an address or a family with.
    pub is_close: bool,
    /// They bought something or came before, here or in the system before this one.
    pub is_known: bool,
    /// They are paying for something with such a code already.
    pub has_begun: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FriendProblem {
    NotNew,
    Begun,
}

pub fn check_friend(facts: FriendFacts) -> Result<(), FriendProblem> {
    if facts.is_close || facts.is_known {
        Err(FriendProblem::NotNew)
    } else if facts.has_begun {
        Err(FriendProblem::Begun)
    } else {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReferralState {
    /// The friend has not come yet.
    Waiting,
    Rewarded,
    /// The friend never paid, or has all their money back.
    Refused,
}

/// What becomes of it, now that the sale is there and the friend has come or not. A reward stays,
/// also when money goes back later.
pub const fn outcome(sale: OrderState, has_come: bool) -> ReferralState {
    match (sale, has_come) {
        (OrderState::Void | OrderState::Refunded, _) => ReferralState::Refused,
        (OrderState::Paid | OrderState::PartRefunded, true) => ReferralState::Rewarded,
        (
            OrderState::Open
            | OrderState::AwaitingPayment
            | OrderState::Paid
            | OrderState::PartRefunded,
            _,
        ) => ReferralState::Waiting,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_friend_is_new_and_nobody_brings_themselves() {
        let new = FriendFacts::default();
        assert_eq!(check_friend(new), Ok(()));
        let close = FriendFacts {
            is_close: true,
            ..new
        };
        let known = FriendFacts {
            is_known: true,
            ..new
        };
        let begun = FriendFacts {
            has_begun: true,
            ..new
        };
        assert_eq!(check_friend(close), Err(FriendProblem::NotNew));
        assert_eq!(check_friend(known), Err(FriendProblem::NotNew));
        assert_eq!(check_friend(begun), Err(FriendProblem::Begun));
    }

    #[test]
    fn the_reward_waits_for_the_money_and_for_the_visit() {
        for (sale, not_come, come) in [
            (OrderState::Open, "waiting", "waiting"),
            (OrderState::AwaitingPayment, "waiting", "waiting"),
            (OrderState::Paid, "waiting", "rewarded"),
            (OrderState::PartRefunded, "waiting", "rewarded"),
            (OrderState::Refunded, "refused", "refused"),
            (OrderState::Void, "refused", "refused"),
        ] {
            let said = |has_come| serde_json::to_value(outcome(sale, has_come)).unwrap();
            assert_eq!([said(false), said(true)], [not_come, come], "{sale:?}");
        }
    }
}
