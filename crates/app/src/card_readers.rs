//! Which card reader stands in which studio. A merchant sets a reader up at Stripe first.

use openmind_contract::card_readers::{
    CardReaderInfo, CardReaders, GetCardReaders, NoReaders, PlaceCardReader, ReaderPlace,
    RemoveCardReader,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::Need;
use openmind_core::id::{Id, Merchant};
use openmind_ports::payments::{PaymentAccounts, ReaderSeen};
use openmind_ports::repos::card_readers::CardReaderRow;
use openmind_ports::repos::{Repos, Store};
use openmind_ports::service::FaultKind;

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Said, Stop};
use crate::card_accounts::{account_of, manages, open};
use crate::run::require;

/// The readers that Stripe has of a merchant, for someone who may connect accounts.
pub async fn seen(
    accounts: &dyn PaymentAccounts,
    store: &dyn Store,
    merchant: &Id<Merchant>,
    ask: &Ask<'_>,
) -> Result<Said, Stop> {
    require(ask.actor, &manages())?;
    let mut account = None;
    store.look(&mut |repos| {
        account = account_of(merchant, repos)?;
        Ok(())
    })?;
    let account = match account {
        Some(row) => open(&row, &ask.secrets.root, accounts)?,
        None => None,
    };
    let Some(account) = account else {
        return Ok(Said::Readers(Err(NoReaders::NoAccount)));
    };
    let readers = account.readers().await;
    Ok(Said::Readers(readers.map_err(|fault| match fault.kind {
        FaultKind::SignIn | FaultKind::Refused | FaultKind::NotFound => NoReaders::NoRight,
        FaultKind::RateLimited | FaultKind::Down | FaultKind::ChangedFormat => NoReaders::NotNow,
    })))
}

fn place_of(row: &CardReaderRow) -> ReaderPlace {
    ReaderPlace {
        reader_id: row.id.clone(),
        studio_id: row.studio.clone(),
    }
}

/// What Stripe has, and then what stands here all the same.
fn all(there: &[ReaderSeen], here: &[CardReaderRow]) -> Vec<CardReaderInfo> {
    let known = there.iter().map(|one| CardReaderInfo {
        known_as: one.reader.as_str().to_owned(),
        name: one.name.clone(),
        is_online: one.is_online,
        place: here
            .iter()
            .find(|row| row.known_as == one.reader)
            .map(place_of),
    });
    let is_gone = |row: &&CardReaderRow| !there.iter().any(|one| one.reader == row.known_as);
    let gone = here.iter().filter(is_gone).map(|row| CardReaderInfo {
        known_as: row.known_as.as_str().to_owned(),
        name: row.name.clone(),
        is_online: false,
        place: Some(place_of(row)),
    });
    known.chain(gone).collect()
}

impl Query for GetCardReaders {
    type Answer = CardReaders;
    const FACTS: Facts = Facts {
        name: "get_card_readers",
        path: "/api/v1/card-readers",
        title: "Card readers of a merchant",
        description: "The card readers in a merchant's Stripe account, whether each is on, and in which studio it stands. A new one is set up at Stripe first, and then placed here.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            merchant_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CardReaders, Stop> {
        let here = repos.card_readers().of_merchant(&self.merchant_id)?;
        let (there, no_answer) = match ask.outside {
            Some(Said::Readers(Ok(there))) => (there.as_slice(), None),
            Some(Said::Readers(Err(why))) => (&[][..], Some(*why)),
            Some(_) | None => (&[][..], Some(NoReaders::NotNow)),
        };
        Ok(CardReaders {
            items: all(there, &here),
            no_answer,
        })
    }
}

/// Whether the merchant sells in that studio, so that its sales can be paid there.
fn check_sells_there(place: &PlaceCardReader, repos: &dyn Repos) -> Result<(), Stop> {
    let rules = repos.places().rules(&place.studio_id)?;
    let sells = rules.is_some_and(|rules| rules.merchant == place.merchant_id);
    Ok(sells.then_some(()).ok_or(Refusal::wrong("studio_id"))?)
}

impl Command for PlaceCardReader {
    type Done = ReaderPlace;
    const FACTS: Facts = Facts {
        name: "place_card_reader",
        path: "/api/v1/card-readers/place",
        title: "Say where a card reader stands",
        description: "Lets the desk of a studio take cards at this reader of the merchant's Stripe account. A reader stands in one studio at a time.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            merchant_id: Id::example(1),
            known_as: "tmr_from_stripe".to_owned(),
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ReaderPlace, Stop> {
        let Some(Said::Readers(Ok(there))) = ask.outside else {
            return Err(ProblemCode::ServiceUnavailable.into());
        };
        let mut there = there.iter();
        let seen = there.find(|one| one.reader.as_str() == self.known_as);
        let seen = seen.ok_or(ProblemCode::NotFound)?;
        check_sells_there(self, repos)?;
        let here = repos.card_readers().of_merchant(&self.merchant_id)?;
        let before = here.into_iter().find(|row| row.known_as == seen.reader);
        let row = CardReaderRow {
            id: before.map_or_else(|| ask.new_id(), |row| Ok(row.id))?,
            merchant: self.merchant_id.clone(),
            studio: self.studio_id.clone(),
            known_as: seen.reader.clone(),
            name: seen.name.clone(),
            removed_at: None,
        };
        repos.card_readers().place(&row, ask.now)?;
        Ok(place_of(&row))
    }
}

impl Command for RemoveCardReader {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_card_reader",
        path: "/api/v1/card-readers/remove",
        title: "Remove a card reader",
        description: "The desk takes no more cards at this reader. It stays as it is at Stripe, and a payment that is on it now goes on.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            reader_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = repos.card_readers().get(&self.reader_id)?;
        let row = row.filter(|row| row.removed_at.is_none());
        let row = row.ok_or(ProblemCode::NotFound)?;
        let removed = CardReaderRow {
            removed_at: Some(ask.now),
            ..row
        };
        repos.card_readers().place(&removed, ask.now)?;
        Ok(Done {})
    }
}
