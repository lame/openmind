//! The lines of business of a studio, which can come here one after the other while another system
//! still runs the rest.

use std::collections::BTreeMap;

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::merchant::MerchantState;
use crate::product::ProductKind;
use crate::service::ServiceKind;

/// What changes over together. Emails to groups of clients, and things from the shelf, belong to
/// none: they come with the first of them, or before.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Business {
    /// Workshops and courses.
    Workshops,
    /// Private sessions, and the passes that are only for them.
    PrivateSessions,
    /// Classes, and what pays for more than one line: passes, memberships, gift cards and credit.
    Classes,
}

impl Business {
    pub const ALL: [Self; 3] = [Self::Workshops, Self::PrivateSessions, Self::Classes];

    /// As it is stored.
    pub fn word(self) -> &'static str {
        match self {
            Self::Workshops => "workshops",
            Self::PrivateSessions => "private_sessions",
            Self::Classes => "classes",
        }
    }

    pub fn of_service(kind: ServiceKind) -> Self {
        match kind {
            ServiceKind::Class => Self::Classes,
            ServiceKind::Course | ServiceKind::Workshop => Self::Workshops,
            ServiceKind::Appointment | ServiceKind::Rental => Self::PrivateSessions,
        }
    }

    /// The line of something that is sold. `covers` has the kind of service of each line of its
    /// coverage, or `None` for one that names no service. A pass that is good for more than one line
    /// goes with the classes. `None`: it hangs on no line.
    pub fn of_product(kind: ProductKind, covers: &[Option<ServiceKind>]) -> Option<Self> {
        match kind {
            ProductKind::Course => Some(Self::Workshops),
            ProductKind::Membership | ProductKind::GiftCard => Some(Self::Classes),
            ProductKind::DropIn | ProductKind::Pack => {
                let mut lines = covers.iter().map(|kind| kind.map(Self::of_service));
                let first = lines.next().flatten();
                let is_one = lines.all(|line| line == first);
                Some(first.filter(|_| is_one).unwrap_or(Self::Classes))
            }
            ProductKind::Retail | ProductKind::Fee | ProductKind::Rental => None,
        }
    }
}

/// How far each line of a merchant is, while it changes over one line at a time. Empty for one that
/// did so at once, or never had another system.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lines(BTreeMap<Business, Option<Timestamp>>);

impl Lines {
    /// Each with the moment since when it runs here. `None`: it still follows the other system.
    pub fn new(lines: impl IntoIterator<Item = (Business, Option<Timestamp>)>) -> Self {
        Self(lines.into_iter().collect())
    }

    pub fn follows(&self, line: Business) -> bool {
        self.0.get(&line).is_some_and(Option::is_none)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn follow_any(&self) -> bool {
        self.0.values().any(Option::is_none)
    }

    /// How one line stands in a merchant of this state. For one that follows, all is as it was
    /// before the merchant went live, so nobody books, pays or hears anything of it here.
    pub fn state_of(&self, line: Business, merchant: MerchantState) -> MerchantState {
        match merchant {
            MerchantState::Live | MerchantState::Paused if self.follows(line) => {
                MerchantState::Shadow
            }
            MerchantState::Setup
            | MerchantState::Shadow
            | MerchantState::Live
            | MerchantState::Paused => merchant,
        }
    }

    /// Since when a line runs here, in a merchant that is live since then.
    pub fn live_from(&self, line: Business, merchant: Option<Timestamp>) -> Option<Timestamp> {
        self.0.get(&line).map_or(merchant, |line| *line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(second).unwrap()
    }

    #[test]
    fn a_line_that_follows_is_as_quiet_as_before() {
        let lines = Lines::new([
            (Business::Workshops, Some(at(9))),
            (Business::Classes, None),
        ]);
        for (line, state, stands) in [
            (
                Business::Workshops,
                MerchantState::Live,
                MerchantState::Live,
            ),
            (
                Business::Workshops,
                MerchantState::Paused,
                MerchantState::Paused,
            ),
            (
                Business::Classes,
                MerchantState::Live,
                MerchantState::Shadow,
            ),
            (
                Business::Classes,
                MerchantState::Paused,
                MerchantState::Shadow,
            ),
            (
                Business::Classes,
                MerchantState::Shadow,
                MerchantState::Shadow,
            ),
            (
                Business::Classes,
                MerchantState::Setup,
                MerchantState::Setup,
            ),
        ] {
            assert_eq!(lines.state_of(line, state), stands, "{line:?} {state:?}");
        }
        assert!(lines.follow_any() && lines.follows(Business::Classes));
        assert_eq!(
            lines.live_from(Business::Workshops, Some(at(1))),
            Some(at(9))
        );
        assert_eq!(lines.live_from(Business::Classes, Some(at(1))), None);
    }

    #[test]
    fn a_merchant_that_changed_over_at_once_has_no_lines_of_its_own() {
        let lines = Lines::default();
        assert!(!lines.follow_any());
        for line in Business::ALL {
            let state = lines.state_of(line, MerchantState::Live);
            assert_eq!(state, MerchantState::Live);
            assert_eq!(lines.live_from(line, Some(at(1))), Some(at(1)));
        }
    }

    #[test]
    fn a_pass_goes_with_the_one_line_it_is_for() {
        let class = Some(ServiceKind::Class);
        let private = Some(ServiceKind::Appointment);
        let workshop = Some(ServiceKind::Workshop);
        for (covers, line) in [
            (vec![private, private], Business::PrivateSessions),
            (
                vec![workshop, Some(ServiceKind::Course)],
                Business::Workshops,
            ),
            (vec![private, class], Business::Classes),
            (vec![private, None], Business::Classes),
            (vec![None, private], Business::Classes),
            (vec![None], Business::Classes),
            (vec![], Business::Classes),
        ] {
            let found = Business::of_product(ProductKind::Pack, &covers);
            assert_eq!(found, Some(line), "{covers:?}");
        }
        assert_eq!(Business::of_product(ProductKind::Retail, &[]), None);
        let member = Business::of_product(ProductKind::Membership, &[private]);
        assert_eq!(member, Some(Business::Classes));
        let course = Business::of_product(ProductKind::Course, &[]);
        assert_eq!(course, Some(Business::Workshops));
    }
}
