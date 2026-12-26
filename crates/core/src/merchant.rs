//! Who takes the money: one for a company, or one for each owner in a franchise.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::{Id, Merchant};
use crate::zone::Zone;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MerchantState {
    Setup,
    /// Imported and followed, while the old system still runs the studio.
    Shadow,
    Live,
    Paused,
}

/// The proof that a merchant is live. Whatever moves money or reaches a client asks for it, so none
/// of that can forget to check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveMerchant {
    id: Id<Merchant>,
    zone: Zone,
}

impl LiveMerchant {
    /// From what is stored about the merchant.
    pub fn check(id: Id<Merchant>, zone: Zone, state: MerchantState) -> Option<Self> {
        match state {
            MerchantState::Live => Some(Self { id, zone }),
            MerchantState::Setup | MerchantState::Shadow | MerchantState::Paused => None,
        }
    }

    pub fn id(&self) -> &Id<Merchant> {
        &self.id
    }

    /// The clock of its billing days, months and books.
    pub fn zone(&self) -> &Zone {
        &self.zone
    }
}

/// The proof that the books of a merchant are kept here: it is live, or it was and is paused. What
/// is written in the books moves no money, so a pause does not stop it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeepsBooks {
    id: Id<Merchant>,
    zone: Zone,
}

impl KeepsBooks {
    /// From what is stored about the merchant.
    pub fn check(id: Id<Merchant>, zone: Zone, state: MerchantState) -> Option<Self> {
        match state {
            MerchantState::Live | MerchantState::Paused => Some(Self { id, zone }),
            MerchantState::Setup | MerchantState::Shadow => None,
        }
    }

    pub fn id(&self) -> &Id<Merchant> {
        &self.id
    }

    /// The clock of its days and months.
    pub fn zone(&self) -> &Zone {
        &self.zone
    }
}

impl From<&LiveMerchant> for KeepsBooks {
    fn from(live: &LiveMerchant) -> Self {
        let LiveMerchant { id, zone } = live.clone();
        Self { id, zone }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_live_merchant_has_a_proof() {
        let check = |state| {
            let zone = "Europe/Madrid".parse().unwrap();
            LiveMerchant::check(Id::example(1), zone, state)
        };
        assert!(check(MerchantState::Live).is_some());
        for state in [
            MerchantState::Setup,
            MerchantState::Shadow,
            MerchantState::Paused,
        ] {
            assert_eq!(check(state), None);
        }
    }

    #[test]
    fn a_pause_does_not_stop_the_books() {
        for (state, keeps) in [
            (MerchantState::Setup, false),
            (MerchantState::Shadow, false),
            (MerchantState::Live, true),
            (MerchantState::Paused, true),
        ] {
            let zone = "Europe/Madrid".parse().unwrap();
            let proof = KeepsBooks::check(Id::example(1), zone, state);
            assert_eq!(proof.is_some(), keeps, "{state:?}");
        }
    }
}
