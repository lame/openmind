//! The cards that a client lets a studio keep. Stripe has their numbers, and we only know what they
//! are called there.

use std::rc::Rc;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::saved_cards::{
    CheckMyCards, GetSaveCardForm, RemoveMyCard, SaveCardForm, SavedCard, SavedCards, UseMyCard,
};
use openmind_contract::sign_in::Token;
use openmind_core::access::Need;
use openmind_core::id::{Id, Merchant, PaymentMethod, Person, Studio};
use openmind_core::keys::token;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::effects::Effect;
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::payments::{
    MethodKind, MethodSeen, PaymentAccounts, Payments, ProviderCustomer,
};
use openmind_ports::repos::connections::AccountRow;
use openmind_ports::repos::saved_cards::{CardState, Payer, SavedCardRow};
use openmind_ports::repos::{Ending, Repos, Store};
use openmind_ports::service::{FaultKind, ServiceFault, Written};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, RuledBy, Said, Stop};
use crate::card_accounts::{account_of, open, takes_cards};
use crate::checkout::follow::{outcome, plan};
use crate::effects::{Outside, message};
use crate::memberships::charge::with_new_card;
use crate::words::card_wanted;

/// When we look by ourselves which card was saved, if the page never told us.
const LOOKS_AFTER: SignedDuration = SignedDuration::from_mins(15);
/// When a card was not in the list any more, though it may be new.
const LOOKS_ONCE_MORE: SignedDuration = SignedDuration::from_mins(1);

/// Those they can pay with at a merchant, the newest first.
pub fn usable(payer: &Payer, repos: &dyn Repos) -> Result<Vec<SavedCardRow>, DbFault> {
    let mut cards = repos.saved_cards().of(&payer.person)?;
    cards.retain(|card| card.is_usable() && card.payer == *payer);
    Ok(cards)
}

/// What memberships are charged to.
pub fn in_use(payer: &Payer, repos: &dyn Repos) -> Result<Option<SavedCardRow>, DbFault> {
    Ok(usable(payer, repos)?
        .into_iter()
        .find(|card| card.is_default))
}

pub fn shown(card: SavedCardRow) -> SavedCard {
    SavedCard {
        card_id: card.id,
        merchant_id: card.payer.merchant,
        brand: card.brand,
        last4: card.last4,
        expires: card.expires,
        is_in_use: card.is_default,
    }
}

/// The others are no longer in use. There can be only one, so they come first.
fn put_in_use(chosen: &SavedCardRow, repos: &dyn Repos) -> Result<(), DbFault> {
    for mut card in usable(&chosen.payer, repos)? {
        if card.is_default && card.id != chosen.id {
            card.is_default = false;
            repos.saved_cards().change(&card)?;
        }
    }
    repos.saved_cards().change(&SavedCardRow {
        is_default: true,
        ..chosen.clone()
    })
}

/// They bought a membership with this one, so it pays for all of them there from now on. A bill that
/// failed before waits for its next try: the email with the code named one amount, and no more than
/// that is taken now.
pub fn use_for_memberships(card: &Id<PaymentMethod>, repos: &dyn Repos) -> Result<(), DbFault> {
    let card = repos.saved_cards().get(card)?;
    match card.filter(SavedCardRow::is_usable) {
        Some(card) if !card.is_default => put_in_use(&card, repos),
        Some(_) | None => Ok(()),
    }
}

fn stop_using(mut card: SavedCardRow, state: CardState, repos: &dyn Repos) -> Result<(), DbFault> {
    card.state = state;
    card.is_default = false;
    repos.saved_cards().change(&card)
}

/// The card that was saved last takes the place of one that is gone, and pays what failed with it.
fn fill_gap(payer: &Payer, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let cards = usable(payer, repos)?;
    match cards.first() {
        Some(newest) if !cards.iter().any(|card| card.is_default) => {
            put_in_use(newest, repos)?;
            with_new_card(payer, repos, ask)
        }
        Some(_) | None => Ok(()),
    }
}

/// Asks the provider to forget one that is not used here any more.
fn plan_to_remove(
    card: Id<PaymentMethod>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let names = (format!("remove-card:{card}"), format!("card:{card}"));
    plan(Effect::RemoveCard(card), names, ask.now, (repos, ask))
}

/// Forgets all cards of someone, at every merchant, also those that nobody read yet. Only while
/// nothing of theirs is being paid.
pub(crate) fn forget_all_of(
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let mut cards = repos.saved_cards().of(person)?;
    cards.retain(SavedCardRow::is_usable);
    for card in cards {
        stop_using(card.clone(), CardState::Removed, repos)?;
        plan_to_remove(card.id, repos, ask)?;
    }
    repos.saved_cards().forget_customers(person)
}

fn row_of(
    payer: &Payer,
    seen: &MethodSeen,
    ask: &Ask<'_>,
) -> Result<Option<SavedCardRow>, DbFault> {
    let MethodKind::Card { year, month } = seen.kind else {
        return Ok(None);
    };
    Ok(Some(SavedCardRow {
        id: ask.new_id()?,
        payer: payer.clone(),
        known_as: seen.method.clone(),
        brand: seen.brand.clone(),
        last4: seen.last4.clone(),
        expires: Some(format!("{year:04}-{month:02}")),
        is_default: false,
        state: CardState::Usable,
    }))
}

/// Forgets the cards that Stripe no longer lists. The answer may be older than what we know, so we
/// look once more.
fn drop_missing(
    known: &[SavedCardRow],
    seen: &[MethodSeen],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let is_missing = |card: &&SavedCardRow| {
        card.is_usable() && !seen.iter().any(|one| one.method == card.known_as)
    };
    let mut payer = None;
    for card in known.iter().filter(is_missing) {
        stop_using(card.clone(), CardState::Gone, repos)?;
        payer = Some(&card.payer);
    }
    match payer {
        Some(payer) => plan_to_read(payer, after(ask.now, LOOKS_ONCE_MORE), repos, ask),
        None => Ok(()),
    }
}

/// Keeps a card that Stripe shows. `None`: we had it, or it is no card.
fn keep(
    payer: &Payer,
    one: &MethodSeen,
    known: &[SavedCardRow],
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<Option<SavedCardRow>, DbFault> {
    if let Some(card) = known.iter().find(|card| card.known_as == one.method) {
        if card.state != CardState::Gone {
            return Ok(None);
        }
        let mut card = card.clone();
        card.state = CardState::Usable;
        repos.saved_cards().change(&card)?;
        return Ok(Some(card));
    }
    let card = row_of(payer, one, ask)?;
    if let Some(card) = &card {
        repos.saved_cards().add(card)?;
    }
    Ok(card)
}

/// Keeps what Stripe says about the cards of someone. A card that is new to us is the one they want
/// to pay with, so what failed before is charged to it now.
fn learn(payer: &Payer, seen: &[MethodSeen], repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    // What was removed here stays removed, also when Stripe does not know yet.
    let mut known = repos.saved_cards().of(&payer.person)?;
    known.retain(|card| card.payer == *payer);
    repos.saved_cards().note_read(payer, ask.now)?;
    drop_missing(&known, seen, repos, ask)?;
    let mut newest = None;
    for one in seen.iter().rev() {
        newest = keep(payer, one, &known, (repos, ask))?.or(newest);
    }
    let Some(newest) = newest else {
        return fill_gap(payer, repos, ask);
    };
    put_in_use(&newest, repos)?;
    with_new_card(payer, repos, ask)
}

/// Plans to ask Stripe which cards someone has.
pub fn plan_to_read(
    payer: &Payer,
    at: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let effect = Effect::ReadCards {
        person: payer.person.clone(),
        merchant: payer.merchant.clone(),
    };
    // Until then, nobody knows whether there is one.
    repos.saved_cards().note_unread(payer)?;
    let once: Id<openmind_core::id::EffectRow> = ask.new_id()?;
    let lane = format!("cards:{}:{}", payer.merchant, payer.person);
    plan(effect, (format!("cards:{once}"), lane), at, (repos, ask))
}

/// How the account knows someone. Whoever is new to it is made known first. `once` is of this try
/// alone: after their cards were forgotten, the account must not give the customer of before again.
pub async fn customer(
    account: &dyn Payments,
    store: &dyn Store,
    (payer, once): (&Payer, &str),
) -> Result<Written<ProviderCustomer>, DbFault> {
    let stored = || {
        let mut stored = None;
        store.look(&mut |repos| {
            stored = repos.saved_cards().customer(payer)?;
            Ok(())
        })?;
        Ok(stored)
    };
    if let Some(known) = stored()? {
        return Ok(Written::Done(known));
    }
    let made = match account.customer(&payer.person, once).await {
        Written::Done(made) => made,
        other @ (Written::Maybe(_) | Written::Not(_)) => return Ok(other),
    };
    store.change(&mut |repos| {
        repos.saved_cards().keep_customer(payer, &made)?;
        Ok(Ending::Keep)
    })?;
    // Another request may have been first.
    Ok(Written::Done(stored()?.unwrap_or(made)))
}

type Found = (Payer, AccountRow);

fn at_studio(studio: &Id<Studio>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Found, Stop> {
    let person = ask.person()?.clone();
    let rules = repos.places().rules(studio)?;
    let merchant = rules.ok_or(ProblemCode::NotFound)?.merchant;
    let account = account_of(&merchant, repos)?;
    let account = account.filter(|account| account.state.takes_cards());
    let account = account.ok_or(ProblemCode::NoCards)?;
    Ok((Payer { person, merchant }, account))
}

fn opened(
    accounts: &dyn PaymentAccounts,
    store: &dyn Store,
    studio: &Id<Studio>,
    ask: &Ask<'_>,
) -> Result<(Payer, Rc<dyn Payments>), Stop> {
    let mut found = Err(DbFault::Unavailable.into());
    store.look(&mut |repos| {
        found = at_studio(studio, repos, ask);
        Ok(())
    })?;
    let (payer, account) = found?;
    let account = open(&account, &ask.secrets.root, accounts)?;
    Ok((payer, account.ok_or(ProblemCode::NoCards)?))
}

fn done<T>(written: Written<T>) -> Result<T, Stop> {
    match written {
        Written::Done(answer) => Ok(answer),
        Written::Maybe(_) | Written::Not(_) => Err(ProblemCode::ServiceUnavailable.into()),
    }
}

/// Opens a form at Stripe to save a card in.
pub async fn form_for(
    accounts: &dyn PaymentAccounts,
    store: &dyn Store,
    studio: &Id<Studio>,
    ask: &Ask<'_>,
) -> Result<Said, Stop> {
    let (payer, account) = opened(accounts, store, studio, ask)?;
    let once = token(ask.random());
    let customer = customer(&*account, store, (&payer, once.reveal())).await?;
    let customer = done(customer)?;
    let secret = done(account.save_method(&customer).await)?;
    store.change(&mut |repos| {
        plan_to_read(&payer, after(ask.now, LOOKS_AFTER), repos, ask)?;
        Ok(Ending::Keep)
    })?;
    Ok(Said::SaveForm(secret))
}

/// Which cards of the caller Stripe keeps.
pub async fn cards_at(
    accounts: &dyn PaymentAccounts,
    store: &dyn Store,
    studio: &Id<Studio>,
    ask: &Ask<'_>,
) -> Result<Said, Stop> {
    let (payer, account) = opened(accounts, store, studio, ask)?;
    let seen = seen(&*account, store, &payer).await?;
    Ok(Said::Cards(
        seen.map_err(|_| ProblemCode::ServiceUnavailable)?,
    ))
}

/// Someone who is not known there has no card.
async fn seen(
    account: &dyn Payments,
    store: &dyn Store,
    payer: &Payer,
) -> Result<Result<Vec<MethodSeen>, ServiceFault>, DbFault> {
    let mut known_as = None;
    store.look(&mut |repos| {
        known_as = repos.saved_cards().customer(payer)?;
        Ok(())
    })?;
    match known_as {
        Some(known_as) => Ok(account.methods(&known_as).await),
        None => Ok(Ok(Vec::new())),
    }
}

fn account_for(outside: Outside<'_>, payer: &Payer) -> Result<Option<Rc<dyn Payments>>, DbFault> {
    let mut found = None;
    outside.store.look(&mut |repos| {
        found = account_of(&payer.merchant, repos)?;
        Ok(())
    })?;
    match found {
        Some(row) => open(&row, &outside.secrets.root, outside.accounts),
        None => Ok(None),
    }
}

/// Carries out [`Effect::ReadCards`]. `None`: there is no account any more.
pub async fn read_cards(
    outside: Outside<'_>,
    payer: &Payer,
) -> Result<Option<Written<()>>, DbFault> {
    let Some(account) = account_for(outside, payer)? else {
        return Ok(None);
    };
    let seen = match seen(&*account, outside.store, payer).await? {
        Ok(seen) => seen,
        Err(fault) => return Ok(Some(outcome(Some(&fault)))),
    };
    let ask = crate::checkout::follow::own_ask(outside);
    outside.store.change(&mut |repos| {
        learn(payer, &seen, repos, &ask).map_err(crate::jobs::fault)?;
        Ok(Ending::Keep)
    })?;
    Ok(Some(Written::Done(())))
}

/// The email of [`Effect::RemindOfCard`]. `None`: there is a card by now, or no address.
pub(crate) fn letter(
    repos: &dyn Repos,
    (person, merchant): (&Id<Person>, &Id<Merchant>),
    page: &str,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let payer = Payer {
        person: person.clone(),
        merchant: merchant.clone(),
    };
    if !usable(&payer, repos)?.is_empty() || !takes_cards(&payer.merchant, repos)? {
        return Ok(None);
    }
    let mailbox = repos.people().mailbox(&payer.person)?;
    let company = repos.company().get()?;
    Ok(mailbox.zip(company).map(|(mailbox, company)| {
        let language = mailbox.language.unwrap_or(company.default_locale);
        message(mailbox.email, card_wanted(&language, &company.name, page))
    }))
}

/// Carries out [`Effect::RemoveCard`]. One that Stripe does not know is gone.
pub async fn remove(
    outside: Outside<'_>,
    id: &Id<PaymentMethod>,
) -> Result<Option<Written<()>>, DbFault> {
    let mut card = None;
    outside.store.look(&mut |repos| {
        card = repos.saved_cards().get(id)?;
        Ok(())
    })?;
    let Some(card) = card else {
        return Ok(None);
    };
    let Some(account) = account_for(outside, &card.payer)? else {
        return Ok(None);
    };
    Ok(Some(match account.remove_method(&card.known_as).await {
        Written::Not(fault) if fault.kind == FaultKind::NotFound => Written::Done(()),
        Written::Not(fault) => outcome(Some(&fault)),
        other @ (Written::Done(()) | Written::Maybe(_)) => other,
    }))
}

impl Query for GetSaveCardForm {
    type Answer = SaveCardForm;
    const FACTS: Facts = Facts {
        name: "get_save_card_form",
        path: "/api/v1/payment-methods/form",
        title: "The form to save a card in",
        description: "What a page needs to show the form of Stripe that saves a card of the caller, without paying now. The page must say that memberships are charged to it from now on, also a bill that failed before. Nothing of the answer is stored.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SaveCardForm, Stop> {
        let (_, account) = at_studio(&self.studio_id, repos, ask)?;
        let Some(Said::SaveForm(secret)) = ask.outside else {
            return Err(ProblemCode::ServiceUnavailable.into());
        };
        Ok(SaveCardForm {
            public_key: account.public.as_str().to_owned(),
            client_secret: Token(secret.clone()),
            is_try_out: repos.try_out().is_one()?,
        })
    }
}

fn all(repos: &dyn Repos, ask: &Ask<'_>) -> Result<SavedCards, Stop> {
    let cards = repos.saved_cards().of(ask.person()?)?.into_iter();
    let items = cards.filter(SavedCardRow::is_usable).map(shown).collect();
    Ok(SavedCards { items })
}

impl Command for CheckMyCards {
    type Done = SavedCards;
    const FACTS: Facts = Facts {
        name: "check_my_cards",
        path: "/api/v1/payment-methods/check",
        title: "Ask which cards were saved",
        description: "Asks Stripe which cards of the caller it keeps for the business of this studio. A new one is used for memberships from now on, and a bill that failed before is charged to it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SavedCards, Stop> {
        let (payer, _) = at_studio(&self.studio_id, repos, ask)?;
        let Some(Said::Cards(seen)) = ask.outside else {
            return Err(ProblemCode::ServiceUnavailable.into());
        };
        learn(&payer, seen, repos, ask)?;
        all(repos, ask)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyCards {}

impl Query for ListMyCards {
    type Answer = SavedCards;
    const FACTS: Facts = Facts {
        name: "list_my_cards",
        path: "/api/v1/payment-methods",
        title: "My saved cards",
        description: "The cards that the caller lets the studio keep, and which one memberships are charged to. Only the last four digits are known.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SavedCards, Stop> {
        all(repos, ask)
    }
}

/// A card of the caller. Another one is as if it were not there.
fn mine(id: &Id<PaymentMethod>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SavedCardRow, Stop> {
    let caller = ask.person()?;
    let card = repos.saved_cards().get(id)?;
    let card = card.filter(|card| card.is_usable() && card.payer.person == *caller);
    Ok(card.ok_or(ProblemCode::NotFound)?)
}

impl Command for UseMyCard {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "use_my_card",
        path: "/api/v1/payment-methods/use",
        title: "Pay memberships with this card",
        description: "From now on the memberships that the caller pays for there are charged to this card. A bill that failed with the card before is charged to it at once.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::Own;

    fn example() -> Self {
        Self {
            card_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let card = repos.saved_cards().get(&self.card_id)?;
        let card = card.filter(SavedCardRow::is_usable);
        Ok(About {
            owner: card.map(|card| card.payer.person),
            ..About::default()
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let card = mine(&self.card_id, repos, ask)?;
        if !card.is_default {
            put_in_use(&card, repos)?;
            with_new_card(&card.payer, repos, ask)?;
        }
        Ok(Done {})
    }
}

impl Command for RemoveMyCard {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_my_card",
        path: "/api/v1/payment-methods/remove",
        title: "Forget a card",
        description: "Forgets a card of the caller, here and at Stripe. If memberships were charged to it, the card that was saved last takes its place, and a bill that failed before is charged to that one at once. Without another one, their bills wait until they are paid in another way.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::Own;

    fn example() -> Self {
        Self {
            card_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let card = repos.saved_cards().get(&self.card_id)?;
        let card = card.filter(SavedCardRow::is_usable);
        Ok(About {
            owner: card.map(|card| card.payer.person),
            ..About::default()
        })
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let card = mine(&self.card_id, repos, ask)?;
        stop_using(card.clone(), CardState::Removed, repos)?;
        fill_gap(&card.payer, repos, ask)?;
        plan_to_remove(card.id, repos, ask)?;
        Ok(Done {})
    }
}
