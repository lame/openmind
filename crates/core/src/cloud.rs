//! Where a studio's videos are kept and its live rooms are: an account at Cloudflare, with a key for
//! each of the two.

use crate::secret::Secret;
use crate::variable::{Values, Variable};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudAccess {
    pub account: String,
    pub token: Secret,
}

impl CloudAccess {
    /// `None`: it is not set up here.
    pub fn for_videos(values: &Values) -> Option<Self> {
        Self::with(values, Variable::StreamToken)
    }

    pub fn for_rooms(values: &Values) -> Option<Self> {
        Self::with(values, Variable::RealtimeToken)
    }

    fn with(values: &Values, token: Variable) -> Option<Self> {
        Some(Self {
            account: values
                .get(Variable::CloudflareAccountId)?
                .reveal()
                .to_owned(),
            token: values.get(token)?.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_of_the_two_needs_the_account_and_its_own_key() {
        let of = |variables: &[Variable]| -> Values {
            let secret = |variable: &Variable| (*variable, Secret::new("a".to_owned()));
            variables.iter().map(secret).collect()
        };
        let both = of(&[Variable::CloudflareAccountId, Variable::StreamToken]);
        assert!(CloudAccess::for_videos(&both).is_some());
        assert_eq!(CloudAccess::for_rooms(&both), None);
        assert_eq!(CloudAccess::for_videos(&of(&[Variable::StreamToken])), None);
    }
}
