//! What Stripe sent to the bank of a merchant, and what has to be looked at there.

use jiff::SignedDuration;
use openmind_contract::books::{OddMove, PayoutInfo, Payouts};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::balance::{Share, payout_state};
use openmind_core::id::{Id, Merchant};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::balance::{OddLine, Reading};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Facts, Query, Stop};
use crate::books::merchant_or_first;

const MOST: u32 = 50;
/// A dispute takes about that long.
const SHOWN_FOR: SignedDuration = SignedDuration::from_hours(90 * 24);

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPayouts {
    /// Whose. Left out, those of the first merchant.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
}

/// The balance is read every six hours, and one that waits for a payment takes no day.
const READ_WITHIN: SignedDuration = SignedDuration::from_hours(24);

impl Query for ListPayouts {
    type Answer = Payouts;
    const FACTS: Facts = Facts {
        name: "list_payouts",
        path: "/api/v1/money/payouts",
        title: "What Stripe paid out",
        description: "What the Stripe account of a merchant sent to its bank, what is still in it, and what a person has to look at there: disputes, refunds that were made at Stripe itself, and what we do not know.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self { merchant_id: None }
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::MoneyView, Scope::Company)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Payouts, Stop> {
        let merchant = merchant_or_first(repos, self.merchant_id.as_ref())?;
        let reading = reading_of(&merchant.id, repos)?;
        let held = reading.map_or(Share::default(), |reading| reading.held);
        let today = merchant.zone.day(ask.now);
        let since = ask.now.checked_sub(SHOWN_FOR).unwrap_or(ask.now);
        let payouts = repos.balance().payouts(&merchant.id, MOST)?.into_iter();
        let items = payouts.map(|(row, elsewhere)| PayoutInfo {
            payout_id: row.id,
            amount: row.amount,
            elsewhere,
            arrives_on: row.arrives_on,
            state: payout_state(row.has_failed, row.arrives_on, today),
        });
        let odd = repos.balance().odd_lines(&merchant.id, since, MOST)?;
        Ok(Payouts {
            currency: merchant.currency.to_string(),
            merchant_id: merchant.id,
            is_behind: reading
                .is_some_and(|reading| ask.now.duration_since(reading.until) > READ_WITHIN),
            read_until: reading.map(|reading| reading.until),
            waiting: held
                .books
                .plus(held.elsewhere)
                .map_err(|_| DbFault::TooLarge)?,
            waiting_elsewhere: held.elsewhere,
            items: items.collect(),
            to_look_at: odd.into_iter().map(shown).collect(),
        })
    }
}

/// Of the account it had last, also when that is disconnected by now.
pub(crate) fn reading_of(
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
) -> Result<Option<Reading>, DbFault> {
    match repos.connections().last_card_account(merchant)? {
        Some(account) => repos.balance().reading(&account.id),
        None => Ok(None),
    }
}

fn shown(OddLine { row, order }: OddLine) -> OddMove {
    OddMove {
        reference: row.known_as.as_str().to_owned(),
        at: row.at,
        kind: row.line.kind,
        amount: row.line.amount,
        currency: row.currency.to_string(),
        order_id: order,
    }
}
