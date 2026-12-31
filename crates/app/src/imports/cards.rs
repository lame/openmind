//! Saved cards, as the old payment company moved them: which customer of the studio's own account at
//! the provider a client is now. No card number ever comes here.

use openmind_core::id::{Id, Person};
use openmind_core::import::columns::Field;
use openmind_core::import::record::Record;
use openmind_core::import::{Trouble, TroubleKind};
use openmind_ports::database::DbFault;
use openmind_ports::payments::ProviderCustomer;
use openmind_ports::repos::directory::{ContactRow, Reach};
use openmind_ports::repos::imports::StagedRow;
use openmind_ports::repos::saved_cards::Payer;

use super::round::{Looked, Round, ours};
use crate::card_accounts::takes_cards;
use crate::saved_cards::plan_to_read;

/// The provider's numbers begin with what they are of, such as `cus_`. So a name is none.
fn customer(record: &Record) -> Looked<ProviderCustomer> {
    let text = record.text(Field::CardCustomer).unwrap_or_default();
    let customer = text.contains('_').then(|| text.parse().ok()).flatten();
    Ok(customer.ok_or(Trouble::unreadable(Field::CardCustomer))?)
}

fn payer(person: Id<Person>, round: &Round<'_>) -> Payer {
    Payer {
        person,
        merchant: round.import.merchant.clone(),
    }
}

/// Who the client is here, if they are, and whom the provider knows them as already.
fn known(row: &StagedRow, round: &Round<'_>) -> Looked<Option<(Id<Person>, ProviderCustomer)>> {
    let client = round.client(row)?;
    if client.our_id.is_none() {
        return Ok(None);
    }
    let payer = payer(ours(client.our_id.as_deref())?, round);
    let customer = round.repos.saved_cards().customer(&payer)?;
    Ok(customer.map(|customer| (payer.person, customer)))
}

pub(super) fn check(row: &StagedRow, round: &Round<'_>) -> Looked<()> {
    let new = customer(&row.record)?;
    if !takes_cards(&round.import.merchant, round.repos)? {
        return Err(Trouble::of(TroubleKind::NotSupported, Field::CardCustomer).into());
    }
    // One that this import brought may change. One that saved a card here themselves keeps it.
    let known = known(row, round)?;
    if row.applied.is_none() && known.is_some_and(|(_, known)| known != new) {
        return Err(Trouble::of(TroubleKind::Conflict, Field::CardCustomer).into());
    }
    Ok(())
}

/// The client, if the provider knows them as this one already.
pub(super) fn same(row: &StagedRow, round: &Round<'_>) -> Looked<Vec<String>> {
    let new = customer(&row.record)?;
    let known = known(row, round)?.filter(|(_, known)| *known == new);
    Ok(known
        .map(|(person, _)| person.to_string())
        .into_iter()
        .collect())
}

/// Soon after, we ask the provider which cards they have.
pub(super) fn bring(row: &StagedRow, round: &Round<'_>) -> Looked<String> {
    let new = customer(&row.record)?;
    let payer = payer(round.person(row)?, round);
    // The card came with the client. Whoever else may get in by now does not get it.
    let contacts = round.repos.directory().contacts(&payer.person)?;
    let may_open = |one: &ContactRow| one.was_added_later && matches!(one.reach, Reach::Email(_));
    if contacts.iter().any(may_open) || round.repos.joining().has_joined(&payer.person)? {
        return Err(Trouble::of(TroubleKind::ChangedHere, Field::CardCustomer).into());
    }
    let cards = round.repos.saved_cards();
    cards.keep_customer(&payer, &new)?;
    plan_to_read(&payer, round.ask.now, round.repos, round.ask)?;
    Ok(payer.person.to_string())
}

pub(super) fn remove(our_id: &str, round: &Round<'_>) -> Result<(), DbFault> {
    let payer = payer(ours(Some(our_id))?, round);
    round.repos.saved_cards().forget_customer(&payer)
}
