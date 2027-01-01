//! What Stripe tells us by itself. It is only a hint to ask, so a repeated or a late one does no
//! harm, and one that never comes is not missed.

use openmind_core::id::{Connection, Id};
use openmind_core::payment::PaymentState;
use openmind_ports::database::DbFault;
use openmind_ports::payments::{PaymentAccounts, PaymentNotice};
use openmind_ports::repos::connections::AccountRow;
use openmind_ports::repos::{Ending, Store};

use super::follow::look_once;
use super::{balance, give_back};
use crate::action::Ask;
use crate::card_accounts::open;

/// Where the news of all accounts come in, each at its own address below it.
pub const FOLDER: &str = "/hooks/";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Taken,
    /// Not signed by who it says it is from.
    NotGenuine,
    /// Nobody is connected at this address.
    NobodyHere,
}

/// `signature` is the header that Stripe signs with.
pub fn hear_news(
    store: &dyn Store,
    accounts: &dyn PaymentAccounts,
    ask: &Ask<'_>,
    name: &str,
    (signature, body): (&str, &[u8]),
) -> Result<News, DbFault> {
    let Ok(id) = name.parse::<Id<Connection>>() else {
        return Ok(News::NobodyHere);
    };
    let mut row: Option<AccountRow> = None;
    store.look(&mut |repos| {
        row = repos.connections().card_account(&id)?;
        Ok(())
    })?;
    let Some(row) = row else {
        return Ok(News::NobodyHere);
    };
    let Some(account) = open(&row, &ask.secrets.root, accounts)? else {
        return Ok(News::NobodyHere);
    };
    let notice = account.read_notice(signature, body, ask.now);
    let is_dispute = matches!(notice, Ok(PaymentNotice::Dispute(_)));
    let is_refund = matches!(notice, Ok(PaymentNotice::Reversal(_)));
    let payment = match notice {
        Err(_) => return Ok(News::NotGenuine),
        Ok(PaymentNotice::Other) => return Ok(News::Taken),
        Ok(
            PaymentNotice::Payment(payment)
            | PaymentNotice::Reversal(payment)
            | PaymentNotice::Dispute(payment),
        ) => payment,
    };
    store.change(&mut |repos| {
        let payment = repos.card_payments().by_provider(&row.merchant, &payment)?;
        if let Some(payment) = payment {
            look_once(&payment, repos, ask)?;
            give_back::look_at_all(&payment, repos, ask)?;
            // Someone may have paid it back in the pages of the provider.
            if is_dispute || (is_refund && payment.state == PaymentState::Succeeded) {
                balance::read_soon(&id, repos, ask)?;
            }
        }
        Ok(Ending::Keep)
    })?;
    Ok(News::Taken)
}
