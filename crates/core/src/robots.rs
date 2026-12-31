//! When the payment box asks for a sign that a person is there. Whoever tries out stolen cards lets
//! a program do it, and many of those cards are declined.

use crate::secret::Secret;
use crate::variable::{Values, Variable};

/// Declined cards of one buyer in a day. Later, no card of theirs is taken at all.
const OF_PERSON: u32 = 5;
/// Declined cards from one network in an hour. Many people can share one.
const FROM_NETWORK: u32 = 10;

/// Before that, nobody is bothered with it.
pub fn should_ask(of_person: u32, from_network: u32) -> bool {
    of_person >= OF_PERSON || from_network >= FROM_NETWORK
}

/// The two keys of a widget of Cloudflare Turnstile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RobotKeys {
    /// Names the widget to the browser.
    pub site: String,
    /// With it, our server asks whether an answer is good.
    pub secret: Secret,
}

/// Stands for a widget in a try-out studio, which asks nothing of the internet.
pub const MADE_UP_WIDGET: &str = "made-up";
/// What its made-up widget gives when it is ticked.
pub const MADE_UP_ANSWER: &str = "made-up-person";

impl RobotKeys {
    /// `None`: it is not set up here, and nobody is asked.
    pub fn of(values: &Values) -> Option<Self> {
        Some(Self {
            site: values.get(Variable::TurnstileSiteKey)?.reveal().to_owned(),
            secret: values.get(Variable::TurnstileSecretKey)?.clone(),
        })
    }

    pub fn made_up() -> Self {
        Self {
            site: MADE_UP_WIDGET.to_owned(),
            secret: Secret::new(MADE_UP_WIDGET.to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_asked_only_after_many_declined_cards() {
        for (of_person, from_network, asks) in [
            (0, 0, false),
            (4, 9, false),
            (5, 0, true),
            (0, 10, true),
            (9, 19, true),
        ] {
            assert_eq!(
                should_ask(of_person, from_network),
                asks,
                "{of_person} {from_network}"
            );
        }
    }

    #[test]
    fn it_needs_both_keys() {
        let of = |variables: &[Variable]| -> Values {
            let secret = |variable: &Variable| (*variable, Secret::new("a".to_owned()));
            variables.iter().map(secret).collect()
        };
        let both = [Variable::TurnstileSiteKey, Variable::TurnstileSecretKey];
        assert!(RobotKeys::of(&of(&both)).is_some());
        for one in both {
            assert_eq!(RobotKeys::of(&of(&[one])), None, "{one:?}");
        }
    }
}
